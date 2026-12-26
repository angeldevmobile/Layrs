from __future__ import annotations

import math
from collections.abc import Callable, Iterable
from decimal import Decimal
from typing import TYPE_CHECKING, Any

from . import _layrs
from .icons import icon
from .state import Effect, Signal, is_reactive, read, untracked
from .style import Style
from .widgets import Node, _create, _handler, spinner, text

if TYPE_CHECKING:
    from typing_extensions import Unpack

    from ._types import ControlProps, Direction, Dynamic, GlyphProps, RadioProps, Reactive

CONTROL = Style(direction="row", align="center", gap=8, radius=5, shrink=0, align_self="start", disabled={"opacity": 0.45})
BOX = Style(w=18, h=18, radius=5, border="1.5 muted", center=True, shrink=0, transition="theme",
            active={"bg": "primary", "border": "1.5 primary"})
DOT = Style(w=18, h=18, radius="full", border="1.5 muted", shrink=0, transition="theme", active={"border": "5.5 primary"})
RAIL = Style(w=36, h=20, radius="full", bg="muted/45", p=2, shrink=0, direction="row", align="center",
             transition="theme", active={"bg": "primary"})
KNOB = Style(w=16, h=16, radius="full", bg="#ffffff", shadow="sm", transition="theme", shrink=0, active={"translate_x": 16})
SLIDER = Style(direction="row", align="center", h=24, min_w=80, radius=6, shrink=0, disabled={"opacity": 0.45})
THUMB = Style(w=18, h=18, radius="full", bg="#ffffff", border="2 primary", shadow="sm", shrink=0)
PROGRESS = Style(h=6, radius="full", bg="subtle", clip=True, direction="row", shrink=0)
THUMB_SIZE = 18.0
PAGE = 10


def _own(value: Any, bind: Any, on_change: Any) -> tuple[Any, Callable[[Any], None]]:
    if bind is not None and not isinstance(bind, Signal):
        raise TypeError("bind= expects a ly.state(...)")
    handler = _handler("on_change", on_change)
    source = bind if bind is not None else value if is_reactive(value) else Signal(value)
    writes = source is not value

    def change(new):
        if writes:
            source.set(new)
        if handler is not None:
            handler(new)

    return source, change


def _entries(options: Any) -> list[tuple[Any, str]]:
    entries = []
    for option in options or ():
        if isinstance(option, (tuple, list)):
            if len(option) != 2:
                raise ValueError(f"each option is a value or (value, label), not {option!r}")
            entries.append((option[0], str(option[1])))
        else:
            entries.append((option, str(option)))
    return entries


def _two_state(role: str, label: object, value: Any, bind: Any, on_change: Any, props: Any, build: Any) -> Node:
    source, change = _own(value, bind, on_change)
    style = props.pop("style", None)
    node = _create("box", style=[CONTROL, style], on_click=lambda: change(not untracked(read, source)), **props)
    _layrs.set_role(node.id, role)
    with node:
        parts = build(source)
        if label is not None and label != "":
            text(label)

    def show():
        on = read(source)
        _layrs.set_active(node.id, bool(on))
        _layrs.set_mixed(node.id, on is None)
        for part in parts:
            _layrs.set_active(part, on is None or bool(on))

    node._effects.append(Effect(show))
    return node


def checkbox(label: object = "", *, value: Reactive[bool | None] = False, bind: Signal[Any] | None = None,
             on_change: Callable[[bool], object] | None = None, **props: Unpack[ControlProps]) -> Node:
    def build(source):
        def lit():
            on = read(source)
            return 1 if on is None or on else 0

        with _create("box", style=BOX) as box:
            icon(lambda: "minus" if read(source) is None else "check", size=13, stroke=3, color="on-primary",
                 opacity=lit, transition="theme")
        return (box.id,)

    return _two_state("checkbox", label, value, bind, on_change, props, build)


def toggle(label: object = "", *, value: Reactive[bool] = False, bind: Signal[Any] | None = None,
           on_change: Callable[[bool], object] | None = None, **props: Unpack[ControlProps]) -> Node:
    def build(source):
        with _create("box", style=RAIL) as rail:
            knob = _create("box", style=KNOB)
        return rail.id, knob.id

    return _two_state("switch", label, value, bind, on_change, props, build)


def radio(options: Reactive[Iterable[Any] | None], *, value: Reactive[Any] = None, bind: Signal[Any] | None = None,
          on_change: Callable[[Any], object] | None = None, direction: Dynamic[Direction] = "column",
          **props: Unpack[RadioProps]) -> Node:
    source, change = _own(value, bind, on_change)
    disabled = props.pop("disabled", False)
    props.setdefault("gap", 8)
    items: list[tuple[Any, Node]] = []

    def move(name):
        if not items:
            return
        current = untracked(read, source)
        at = next((i for i, (v, _) in enumerate(items) if v == current), None)
        step = 1 if name in ("Down", "Right") else -1
        new = (0 if step == 1 else -1) if at is None else (at + step) % len(items)
        change(items[new][0])
        items[new][1].focus()

    group = _create("box", direction=direction, events={"key": move}, **props)
    _layrs.set_role(group.id, "radiogroup")
    _layrs.set_arrows(group.id, True)
    _layrs.set_keys(group.id, ["Up", "Down", "Left", "Right"])

    def load(found):
        entries = _entries(found)
        for _, item in items:
            item.remove()
        items.clear()
        with group:
            for option, label in entries:
                chosen = lambda v=option: read(source) == v
                with _create("box", style=[CONTROL, {"active": {"bg": "transparent"}}], selected=chosen, disabled=disabled,
                             on_click=lambda v=option: change(v)) as item:
                    _create("box", style=DOT, selected=chosen, bg="transparent")
                    text(label)
                _layrs.set_role(item.id, "radio")
                items.append((option, item))

    if is_reactive(options):
        group._effects.append(Effect(lambda: untracked(load, read(options))))
    else:
        load(options)
    return group


def _snap(value: float, low: float, high: float, step: float | None) -> float:
    if step:
        value = low + round((value - low) / step) * step
        if isinstance(low, int) and isinstance(step, int):
            return min(max(int(value), low), high)
        places = [Decimal(str(n)).as_tuple().exponent for n in (low, step)]
        value = round(value, max(0, -min(p for p in places if isinstance(p, int))))
    return min(max(value, low), high)


def slider(*, value: Reactive[float] = 0, bind: Signal[Any] | None = None, min: float = 0, max: float = 100,
           step: float | None = 1, on_change: Callable[[float], object] | None = None,
           on_commit: Callable[[float], object] | None = None, **props: Unpack[ControlProps]) -> Node:
    low, high = min, max
    if not low < high:
        raise ValueError(f"min must be less than max, not {low!r} and {high!r}")
    if step is not None and step <= 0:
        raise ValueError("step must be greater than 0, or None for any value")
    source, change = _own(value, bind, on_change)
    commit = _handler("on_commit", on_commit)
    jump: float = step or (high - low) / 100

    def current():
        found = read(source)
        return low if found is None else sorted((low, found, high))[1]

    def put(new):
        new = _snap(new, low, high, step)
        if new != untracked(read, source):
            change(new)

    def done():
        if commit is not None:
            commit(untracked(current))

    offset = [0.0]

    def follow(info):
        x, left, width = info[0], info[4], info[6]
        room = width - THUMB_SIZE
        if room > 0:
            put(low + (x - offset[0] - left - THUMB_SIZE / 2) / room * (high - low))

    def grab(info):
        x, left, width = info[0], info[4], info[6]
        center = left + THUMB_SIZE / 2 + (untracked(current) - low) / (high - low) * (width - THUMB_SIZE)
        offset[0] = x - center if abs(x - center) <= THUMB_SIZE / 2 else 0.0
        if not offset[0]:
            follow(info)

    def key(name):
        steps = {"Left": -1, "Down": -1, "Right": 1, "Up": 1, "PageDown": -PAGE, "PageUp": PAGE}
        put({"Home": low, "End": high}[name] if name not in steps else untracked(current) + steps[name] * jump)
        done()

    def adjust(new):
        put(new)
        done()

    rest: Any = {**props, "style": [SLIDER, props.get("style")]}
    node = _create("box", on_click=lambda: None, **rest,
                   events={"drag_start": grab, "drag": follow, "drag_end": lambda info: done(), "key": key, "adjust": adjust})
    _layrs.set_role(node.id, "slider")
    _layrs.set_drag(node.id, "pointer")
    _layrs.set_keys(node.id, ["Left", "Right", "Up", "Down", "PageUp", "PageDown", "Home", "End"])

    def part():
        return (current() - low) / (high - low)

    with node:
        _create("box", h=4, radius=2, bg="primary", basis=0, grow=lambda: part() * 1000)
        _create("box", style=THUMB)
        _create("box", h=4, radius=2, bg="subtle", basis=0, grow=lambda: (1 - part()) * 1000)
    node._effects.append(Effect(lambda: _layrs.set_range(node.id, float(current()), float(low), float(high), float(jump))))
    return node


def progress(value: Reactive[float | None] = None, *, max: float = 100, **props: Unpack[ControlProps]) -> Node:
    if max <= 0:
        raise ValueError("max must be greater than 0")

    def part():
        found = read(value)
        return None if found is None or math.isnan(found) else sorted((0.0, found / max, 1.0))[1]

    color = props.pop("color", "primary")
    rest: Any = {**props, "style": [PROGRESS, props.get("style")]}
    node = _create("box", **rest)
    _layrs.set_role(node.id, "progress")
    with node:
        _create("box", h="100%", radius="full", bg=color, transition="theme", easing="ease-out",
                visible=lambda: part() is not None,
                w=lambda: f"{(part() or 0) * 100:.3f}%")
        _create("sweep", h="100%", w="100%", color=color, visible=lambda: part() is None)

    def announce():
        found = part()
        _layrs.set_range(node.id, None if found is None else found * max, 0.0, float(max))

    node._effects.append(Effect(announce))
    return node


def progress_ring(value: Reactive[float | None] = None, *, max: float = 100, size: float = 64, stroke: float = 6,
                  label: bool | Callable[[float], object] = True, **props: Unpack[GlyphProps]) -> Node:
    if max <= 0 or size <= 0 or stroke <= 0:
        raise ValueError("max, size and stroke must be greater than 0")

    def part():
        found = read(value)
        return None if found is None or math.isnan(found) else sorted((0.0, found / max, 1.0))[1]

    def shown():
        found = part()
        if found is None:
            return ""
        return label(found * max) if callable(label) else f"{found * 100:.0f}%"

    color: Any = props.pop("color", "primary")
    rest: Any = {"transition": 200, "easing": "ease-out", "shrink": 0, **props, "w": size, "h": size, "center": True}
    node = _create("dial", radius=stroke, stroke=lambda: (part() or 0) * 100,
                   color=lambda: "transparent" if part() is None else read(color), **rest)
    _layrs.set_role(node.id, "progress")
    with node:
        spinner(size=size, stroke=stroke, color=color, visible=lambda: part() is None)
        if label:
            text(shown, size=builtin_max(size * 0.22, 9), weight="semibold", visible=lambda: part() is not None)

    def announce():
        found = part()
        _layrs.set_range(node.id, None if found is None else found * max, 0.0, float(max))

    node._effects.append(Effect(announce))
    return node


builtin_max = max
