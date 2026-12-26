from __future__ import annotations

import math
from collections.abc import Callable, Iterable, Mapping, Sequence
from typing import TYPE_CHECKING, Any, NamedTuple

from . import _layrs
from .canvas import Painter, canvas
from .state import Signal, read
from .style import Style
from .switch import dynamic
from .widgets import Node, _create, _handler, row, text

if TYPE_CHECKING:
    from typing_extensions import Unpack

    from ._types import ChartProps, Reactive

CHART = Style(direction="column", gap=12, h=260, min_w=0)
LEGEND = Style(direction="row", wrap=True, gap_x=16, gap_y=4, shrink=0)
MAX_SERIES = 8
SMALL = 12
LINE = 18
BAR = 24
ROUND = 4
_NARROW = set("iljtfrI1.,:;'|!()[] ")
_WIDE = set("mwMW%@")

Values = Sequence["float | None"]


class Series(NamedTuple):
    name: str
    color: str
    values: list[float | None]


def _wide(content: str, size: float = SMALL) -> float:
    return sum(0.34 if c in _NARROW else 0.92 if c in _WIDE else 0.62 for c in content) * size


def _faint(color: str, percent: int) -> str:
    return f"{color.partition('/')[0]}/{percent}"


def _number(value: Any, name: str) -> float | None:
    if value is None:
        return None
    try:
        found = float(value)
    except (TypeError, ValueError):
        raise TypeError(f"the values of a chart are numbers or None, not {value!r}{f' (in {name!r})' if name else ''}") from None
    if math.isinf(found):
        raise ValueError("a chart cannot show infinite values")
    return None if math.isnan(found) else found


def _load(labels: Any, values: Any, colors: Any) -> tuple[list[str], list[Series]]:
    names = [str(label) for label in read(labels) or ()]
    found = read(values)
    groups = dict(found) if isinstance(found, Mapping) else {"": () if found is None else found}
    chosen = dict(read(colors) or {}) if isinstance(read(colors), Mapping) else {"": read(colors)} if colors else {}
    if len([name for name in groups if name not in chosen]) > MAX_SERIES:
        raise ValueError(f"a chart shows up to {MAX_SERIES} series: group the smallest ones, or choose their colors with colors=")
    series = []
    for i, (name, group) in enumerate(groups.items()):
        numbers = [_number(v, str(name)) for v in group]
        if len(numbers) != len(names):
            raise ValueError(f"there are {len(names)} labels and {len(numbers)} values{f' in {name!r}' if name else ''}")
        series.append(Series(str(name), chosen.get(name) or f"chart-{i % MAX_SERIES + 1}", numbers))
    return names, series


def _ticks(low: float, high: float, count: int) -> list[float]:
    if low == high:
        low, high = (0.0, 1.0) if low == 0 else (min(low, 0.0), max(low, 0.0))
    raw = (high - low) / max(count, 1)
    power = 10 ** math.floor(math.log10(raw))
    step = next(m * power for m in (1, 2, 2.5, 5, 10) if m * power >= raw * 0.999)
    first, last = math.floor(low / step + 1e-9), math.ceil(high / step - 1e-9)
    return [round(i * step, 12) for i in range(first, last + 1)]


def _show(value: float) -> str:
    places = 0 if abs(value) >= 1000 or value == round(value) else 1 if abs(value) >= 100 else 2
    written = f"{value:,.{places}f}"
    if places:
        written = written.rstrip("0").rstrip(".")
    if _layrs.spanish():
        written = written.translate(str.maketrans(",.", ".,"))
    return written


def _bounds(series: list[Series], stacked: bool, zero: bool, low: float | None, high: float | None) -> tuple[float, float]:
    if stacked:
        columns = [[v for v in column if v is not None] for column in zip(*(s.values for s in series))]
        found = [sum(v for v in column if v > 0) for column in columns] + [sum(v for v in column if v < 0) for column in columns]
    else:
        found = [v for s in series for v in s.values if v is not None]
    if zero or not found:
        found = [*found, 0.0]
    return (min(found) if low is None else low), (max(found) if high is None else high)


class Scale:
    __slots__ = ("start", "end", "low", "high")

    def __init__(self, start: float, end: float, low: float, high: float) -> None:
        self.start, self.end, self.low, self.high = start, end, low, high

    def __call__(self, value: Any) -> float:
        value = min(max(value, self.low), self.high)
        return self.start + (value - self.low) / ((self.high - self.low) or 1) * (self.end - self.start)


def _axis(low: float, high: float, room: float, each: float, fixed: tuple[Any, Any]) -> tuple[list[float], float, float]:
    ticks = _ticks(low, high, max(2, min(6, int(room / each))))
    start, end = ticks[0] if fixed[0] is None else low, ticks[-1] if fixed[1] is None else high
    return [t for t in ticks if start <= t <= end], start, end


def _names(p: Painter, names: list[str], place: Callable[[int], float], step: float, left: float) -> None:
    widest = max((_wide(name) for name in names), default=0) + 12
    every = max(1, math.ceil(widest / step)) if step > 0 else 1
    for i in range(0, len(names), every):
        half = _wide(names[i]) / 2
        x = min(max(place(i), min(left, half)), max(p.width - half, 0))
        p.text(x, p.height, names[i], color="muted", size=SMALL, anchor="center", baseline="bottom")


def _tooltip(p: Painter, x: float, y: float, title: str, lines: list[tuple[str, str, str]]) -> None:
    key = 16
    width = max([_wide(title, 13)] + [key + _wide(name, 13) + 16 + _wide(value, 13) for _, name, value in lines]) + 20
    height = 16 + LINE * (len(lines) + bool(title))
    left = x + 12 if x + 12 + width <= p.width else x - 12 - width
    left = min(max(left, 0), max(p.width - width, 0))
    top = min(max(y, 0), max(p.height - height, 0))
    p.rect(left + 0.5, top + 0.5, width - 1, height - 1, fill="surface", stroke="muted/40", radius=8)
    at = top + 8 + LINE / 2
    if title:
        p.text(left + 10, at, title, color="muted", size=SMALL, baseline="middle")
        at += LINE
    for color, name, value in lines:
        p.rect(left + 10, at - 4, 8, 8, fill=color, radius=2)
        if name:
            p.text(left + 10 + key, at, name, color="muted", size=13, baseline="middle")
        p.text(left + width - 10, at, value, size=13, weight="semibold", anchor="end", baseline="middle")
        at += LINE


def _describe(data: tuple[list[str], list[Series]], show: Callable[[float], str]) -> str:
    names, series = data
    parts = []
    for s in series:
        points = [f"{name} {show(v)}" for name, v in zip(names, s.values) if v is not None]
        rest = f", +{len(points) - 60}" if len(points) > 60 else ""
        parts.append((f"{s.name}: " if s.name else "") + ", ".join(points[:60]) + rest)
    return "; ".join(parts)


def _legend(load: Callable[[], tuple[list[str], list[Series]]], line: bool) -> None:
    def build():
        series = load()[1]
        if len(series) < 2:
            return
        with row(style=LEGEND):
            for s in series:
                with row(gap=6, align="center"):
                    _create("box", bg=s.color, shrink=0, w=14 if line else 10, h=3 if line else 10, radius=2)
                    text(s.name, size=13, color="muted")

    dynamic(build, shrink=0, visible=lambda: len(load()[1]) > 1)


def _chart(load: Any, draw: Any, find: Any, format: Any, legend: bool, line: bool, props: Any) -> Node:
    show = _handler("format", format) or _show
    alt = props.pop("alt", None)
    load()
    hover: Signal[Any] = Signal(None)
    node = _create("box", style=[CHART, props.pop("style", None)], **props)
    with node:
        if legend:
            _legend(load, line)
        canvas(lambda p: draw(p, hover(), lambda v: str(show(v))), h="auto", grow=1, basis=0, min_h=0,
               on_move=lambda at: hover.set(None if at is None else find(at)),
               alt=alt if alt is not None else lambda: _describe(load(), lambda v: str(show(v))))
    return node


def line_chart(labels: Reactive[Iterable[object] | None], values: Reactive[Mapping[str, Values] | Values | None], *,
               area: bool = False, smooth: bool = False, markers: bool = False, min: float | None = None,
               max: float | None = None, format: Callable[[float], str] | None = None,
               colors: Reactive[Mapping[str, str] | str | None] = None, axes: bool = True, legend: bool = True,
               **props: Unpack[ChartProps]) -> Node:
    places: list[float] = []

    def load():
        return _load(labels, values, colors)

    def draw(p, hover, show):
        names, series = load()
        places.clear()
        low, high = _bounds(series, False, area, min, max)
        foot = 24 if axes else 4
        top, bottom = 8.0, p.height - foot
        ticks, low, high = _axis(low, high, bottom - top, 44, (min, max))
        left = 6.0
        if axes:
            left += _widest(show(t) for t in ticks) + 6
        right = p.width - (builtin_max(6, _wide(names[-1]) / 2) if axes and names else 6)
        if not names or bottom <= top or right <= left:
            return
        up = Scale(bottom, top, low, high)
        step = (right - left) / (len(names) - 1) if len(names) > 1 else 0.0
        at = [left + step * i if step else (left + right) / 2 for i in range(len(names))]
        places[:] = at
        if axes:
            for t in ticks:
                y = round(up(t)) + 0.5
                p.line([(left, y), (right, y)], color="muted/35" if t == 0 else "subtle", width=1)
                p.text(left - 10, y, show(t), color="muted", size=SMALL, anchor="end", baseline="middle")
            _names(p, names, lambda i: at[i], step or right - left, left)
        for s in series:
            for run in _runs(s.values):
                points = [(at[i], up(s.values[i])) for i in run]
                if area and len(points) > 1:
                    base = up(builtin_max(low, builtin_min(0.0, high)))
                    if smooth:
                        points = _dense(points)
                    p.polygon([*points, (points[-1][0], base), (points[0][0], base)], fill=_faint(s.color, 10))
                if len(points) > 1:
                    p.line(points, color=s.color, width=2, smooth=smooth)
                if markers or len(points) == 1:
                    for i in run:
                        p.circle(at[i], up(s.values[i]), 4, fill=s.color, stroke="surface", width=2)
        if hover is not None and hover < len(names):
            x = round(at[hover]) + 0.5
            p.line([(x, top), (x, bottom)], color="muted/60", width=1)
            shown = [s for s in series if s.values[hover] is not None]
            for s in shown:
                p.circle(at[hover], up(s.values[hover]), 5, fill=s.color, stroke="surface", width=2)
            if shown:
                _tooltip(p, at[hover], top, names[hover], [(s.color, s.name, show(s.values[hover])) for s in shown])

    def find(at):
        return builtin_min(range(len(places)), key=lambda i: abs(places[i] - at.x)) if places else None

    return _chart(load, draw, find, format, legend, True, props)


builtin_min, builtin_max = min, max


def _widest(texts: Iterable[str]) -> float:
    return max((_wide(t) for t in texts), default=0.0)


def _runs(values: list[float | None]) -> list[list[int]]:
    runs: list[list[int]] = [[]]
    for i, value in enumerate(values):
        if value is None:
            runs.append([])
        else:
            runs[-1].append(i)
    return [run for run in runs if run]


def _dense(points: list[tuple[float, float]]) -> list[tuple[float, float]]:
    if len(points) < 3:
        return points
    slopes = [(b[1] - a[1]) / ((b[0] - a[0]) or 1) for a, b in zip(points, points[1:])]
    bends = [slopes[0]] + [0.0 if a * b <= 0 else 2 * a * b / (a + b) for a, b in zip(slopes, slopes[1:])] + [slopes[-1]]
    dense = []
    for i, (a, b) in enumerate(zip(points, points[1:])):
        width = b[0] - a[0]
        for n in range(12):
            t = n / 12
            s = 1 - t
            dense.append((a[0] + width * t, a[1] * s * s * (1 + 2 * t) + b[1] * t * t * (3 - 2 * t)
                          + width * (bends[i] * t * s * s - bends[i + 1] * t * t * s)))
    return [*dense, points[-1]]


def bar_chart(labels: Reactive[Iterable[object] | None], values: Reactive[Mapping[str, Values] | Values | None], *,
              stacked: bool = False, horizontal: bool = False, min: float | None = None, max: float | None = None,
              format: Callable[[float], str] | None = None, colors: Reactive[Mapping[str, str] | str | None] = None,
              axes: bool = True, legend: bool = True, **props: Unpack[ChartProps]) -> Node:
    bands: list[float] = []

    def load():
        return _load(labels, values, colors)

    def draw(p, hover, show):
        names, series = load()
        bands.clear()
        low, high = _bounds(series, stacked, True, min, max)
        foot = 24 if axes else 0
        top, bottom, right = 8.0 if not horizontal else 0.0, p.height - foot, p.width - 6
        room = p.width * 0.8 if horizontal else bottom - top
        ticks, low, high = _axis(low, high, room, 80 if horizontal else 44, (min, max))
        left = 0.0
        if axes:
            left = _widest(names if horizontal else (show(t) for t in ticks)) + 12
            left = builtin_min(left, p.width * 0.4)
        if horizontal:
            right -= _wide(show(ticks[-1])) / 2 if axes and ticks else 0
        if not names or bottom <= top or right <= left:
            return
        along = Scale(left, right, low, high) if horizontal else Scale(bottom, top, low, high)
        start, end = (top, bottom) if horizontal else (left, right)
        band = (end - start) / len(names)
        bands[:] = [start, band, len(names)]

        def block(a, b, u, v, **how):
            if horizontal:
                p.rect(builtin_min(u, v), a, abs(v - u), b - a, **how)
            else:
                p.rect(a, builtin_min(u, v), b - a, abs(v - u), **how)

        if hover is not None and hover < len(names):
            a = start + band * hover
            block(a, a + band, along.start, along.end, fill="subtle/60", radius=4)
        if axes:
            for t in ticks:
                at = round(along(t)) + 0.5
                line = [(at, top), (at, bottom)] if horizontal else [(left, at), (right, at)]
                p.line(line, color="muted/50" if t == 0 else "subtle", width=1)
                if horizontal:
                    p.text(at, p.height, show(t), color="muted", size=SMALL, anchor="center", baseline="bottom")
                else:
                    p.text(left - 10, at, show(t), color="muted", size=SMALL, anchor="end", baseline="middle")
            if horizontal:
                every = builtin_max(1, math.ceil(16 / band))
                for i in range(0, len(names), every):
                    y = start + band * (i + 0.5)
                    p.text(left - 10, y, names[i], color="muted", size=SMALL, anchor="end", baseline="middle")
            else:
                _names(p, names, lambda i: start + band * (i + 0.5), band, left)
        lanes = 1 if stacked else len(series)
        gap = 2.0 if band * 0.7 / lanes > 5 else 0.0
        thick = builtin_max(builtin_min(BAR, band * 0.7 / lanes - gap), 1.0)
        zero = builtin_min(builtin_max(0.0, low), high)
        for i in range(len(names)):
            group = start + band * (i + 0.5) - (thick * lanes + gap * (lanes - 1)) / 2
            sums = {True: zero, False: zero}
            last = {v > 0: s for s in series if (v := s.values[i])}
            for lane, s in enumerate(series):
                value = s.values[i]
                if not value:
                    continue
                up = value > 0
                base = sums[up] if stacked else zero
                sums[up] = base + value
                a = group + (0 if stacked else lane * (thick + gap))
                u, v = along(base), along(base + value)
                tip = not stacked or last.get(up) is s
                if stacked and not tip:
                    v -= math.copysign(builtin_min(2.0, abs(v - u) / 2), v - u)
                r = builtin_min(ROUND, thick / 2, abs(v - u)) if tip else 0
                corners = ((0, r, r, 0) if up else (r, 0, 0, r)) if horizontal else ((r, r, 0, 0) if up else (0, 0, r, r))
                block(a, a + thick, u, v, fill=s.color, radius=corners)
        if hover is not None and hover < len(names):
            shown = [(s.color, s.name, show(s.values[hover])) for s in series if s.values[hover] is not None]
            if shown and horizontal:
                total = [abs(s.values[hover]) for s in series if s.values[hover] is not None]
                far = along(sum(total) if stacked else builtin_max(total))
                _tooltip(p, far, start + band * hover, names[hover], shown)
            elif shown:
                _tooltip(p, start + band * (hover + 0.5) + thick * lanes / 2, top, names[hover], shown)

    def find(at):
        if not bands:
            return None
        index = int(((at.y if horizontal else at.x) - bands[0]) // bands[1])
        return index if 0 <= index < bands[2] else None

    return _chart(load, draw, find, format, legend, False, props)


def pie_chart(labels: Reactive[Iterable[object] | None], values: Reactive[Values | None], *, hole: float = 0.62,
              format: Callable[[float], str] | None = None, colors: Reactive[Mapping[str, str] | None] = None,
              legend: bool = True, **props: Unpack[ChartProps]) -> Node:
    if not 0 <= hole < 1:
        raise ValueError(f"hole must be between 0 and 1, not {hole!r}")
    show = _handler("format", format) or _show
    alt = props.pop("alt", None)
    hover: Signal[int | None] = Signal(None)
    layout: list[Any] = []

    def load() -> list[Series]:
        names = [str(label) for label in read(labels) or ()]
        numbers = [_number(v, "") or 0.0 for v in read(values) or ()]
        if len(names) != len(numbers):
            raise ValueError(f"there are {len(names)} labels and {len(numbers)} values")
        if any(n < 0 for n in numbers):
            raise ValueError("a pie chart cannot show negative values: use ly.bar_chart")
        chosen = read(colors) or {}
        if len(names) > MAX_SERIES and any(name not in chosen for name in names):
            rest = sum(numbers[MAX_SERIES - 1:])
            names, numbers = names[:MAX_SERIES - 1], numbers[:MAX_SERIES - 1]
            series = [Series(n, chosen.get(n) or f"chart-{i + 1}", [v]) for i, (n, v) in enumerate(zip(names, numbers))]
            return [*series, Series("Otros" if _layrs.spanish() else "Other", "muted", [rest])]
        return [Series(n, chosen.get(n) or f"chart-{i + 1}", [v]) for i, (n, v) in enumerate(zip(names, numbers))]

    def share(value, total):
        part = value / total * 100 if total else 0
        return f"{_show(round(part, 1))} %" if _layrs.spanish() else f"{_show(round(part, 1))}%"

    def draw(p):
        series, chosen = load(), hover()
        total = sum(s.values[0] or 0 for s in series)
        x, y, radius = p.width / 2, p.height / 2, min(p.width, p.height) / 2 - 2
        layout[:] = []
        if radius <= 0:
            return
        inner = radius * hole
        if not total:
            p.arc(x, y, radius, 0, 360, inner=inner, fill="subtle")
            return
        at, edges = 0.0, []
        parts = [s for s in series if s.values[0]]
        for i, s in enumerate(series):
            size = (s.values[0] or 0) / total * 360
            if size:
                faded = chosen is not None and chosen != i
                p.arc(x, y, radius, at, at + size, inner=inner, fill=_faint(s.color, 45) if faded else s.color)
                edges.append((at, at + size, i))
            at += size
        if len(parts) > 1:
            for start, _, _ in edges:
                turn = math.radians(start - 90)
                far = radius + 1
                p.line([(x + inner * math.cos(turn), y + inner * math.sin(turn)), (x + far * math.cos(turn), y + far * math.sin(turn))],
                       color="surface", width=2)
        layout[:] = [x, y, inner, radius, edges]
        focus = series[chosen] if chosen is not None and chosen < len(series) else None
        if inner >= 36:
            value = str(show(total if focus is None else focus.values[0] or 0))
            size = min(24.0, inner * 1.6 / max(_wide(value, 1), 0.1))
            p.text(x, y - 8, value, size=size, weight="semibold", anchor="center", baseline="middle")
            name = "Total" if focus is None else share(focus.values[0], total)
            p.text(x, y + 14, name, size=SMALL, color="muted", anchor="center", baseline="middle")
        elif focus is not None:
            _tooltip(p, x, y, "", [(focus.color, focus.name, str(show(focus.values[0] or 0)))])

    def find(at):
        if at is None or not layout:
            return None
        x, y, inner, radius, edges = layout
        if not inner <= math.hypot(at.x - x, at.y - y) <= radius:
            return None
        angle = (math.degrees(math.atan2(at.y - y, at.x - x)) + 90) % 360
        return next((i for start, end, i in edges if start <= angle < end), None)

    def entries():
        series = load()
        total = sum(s.values[0] or 0 for s in series)
        for s in series:
            with row(gap=8, align="center"):
                _create("box", bg=s.color, shrink=0, w=10, h=10, radius=2)
                text(s.name, size=13, color="muted", grow=1, truncate=True)
                text(share(s.values[0] or 0, total), size=13, weight="medium", shrink=0)

    def describe():
        return ", ".join(f"{s.name} {show(s.values[0] or 0)}" for s in load())

    load()
    outer: Any = {"style": [CHART, {"direction": "row", "align": "center", "gap": 24}, props.pop("style", None)], **props}
    node = _create("box", **outer)
    with node:
        canvas(draw, h="100%", grow=1, basis=0, on_move=lambda at: hover.set(find(at)), alt=alt if alt is not None else describe)
        if legend:
            dynamic(entries, gap=6, grow=1, basis=0, min_w=0, max_w=240)
    return node
