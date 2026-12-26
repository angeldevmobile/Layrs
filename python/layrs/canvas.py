from __future__ import annotations

from collections.abc import Callable, Iterable
from typing import TYPE_CHECKING, Any, Literal, NamedTuple

from . import _layrs
from .state import Effect, Signal
from .style import Style
from .widgets import Node, _create, _handler

if TYPE_CHECKING:
    from typing_extensions import Unpack

    from ._types import CanvasProps

CANVAS = Style(h=200, min_w=0)
_ANCHORS = {"start": 0.0, "center": 0.5, "end": 1.0}
_BASELINES = {"top": 0.0, "middle": 0.5, "bottom": 1.0}
_WEIGHTS = {"thin": 100, "light": 300, "normal": 400, "medium": 500, "semibold": 600, "bold": 700, "black": 900}


class Point(NamedTuple):
    x: float
    y: float


def _pick(options, name, value):
    if value not in options:
        raise ValueError(f"{name} must be one of {', '.join(map(repr, options))}, not {value!r}")
    return options[value]


class Painter:
    __slots__ = ("width", "height", "_ops")

    def __init__(self, width: float, height: float) -> None:
        self.width = width
        self.height = height
        self._ops: list[tuple[Any, ...]] = []

    def _add(self, kind, nums, fill, stroke, width, dashed, text="", weight=400.0):
        self._ops.append((kind, nums, fill, stroke, float(width), bool(dashed), text, float(weight)))

    def line(self, points: Iterable[tuple[float, float]], *, color: str = "text", width: float = 2, dashed: bool = False,
             smooth: bool = False) -> None:
        flat = [float(n) for x, y in points for n in (x, y)]
        self._add("smooth" if smooth else "line", flat, None, color, width, dashed)

    def polygon(self, points: Iterable[tuple[float, float]], *, fill: str | None = "text", stroke: str | None = None,
                width: float = 1, dashed: bool = False) -> None:
        self._add("polygon", [float(n) for x, y in points for n in (x, y)], fill, stroke, width, dashed)

    def rect(self, x: float, y: float, w: float, h: float, *, fill: str | None = "text", stroke: str | None = None,
             width: float = 1, dashed: bool = False, radius: float | tuple[float, float, float, float] = 0) -> None:
        corners = [float(r) for r in radius] if isinstance(radius, (tuple, list)) else [float(radius)] * 4
        self._add("rect", [float(x), float(y), float(w), float(h), *corners], fill, stroke, width, dashed)

    def circle(self, x: float, y: float, radius: float, *, fill: str | None = "text", stroke: str | None = None,
               width: float = 1, dashed: bool = False) -> None:
        self.ellipse(x, y, radius, radius, fill=fill, stroke=stroke, width=width, dashed=dashed)

    def ellipse(self, x: float, y: float, rx: float, ry: float, *, fill: str | None = "text", stroke: str | None = None,
                width: float = 1, dashed: bool = False) -> None:
        self._add("ellipse", [float(x), float(y), float(rx), float(ry)], fill, stroke, width, dashed)

    def arc(self, x: float, y: float, radius: float, start: float, end: float, *, inner: float = 0,
            fill: str | None = "text", stroke: str | None = None, width: float = 1) -> None:
        self._add("arc", [float(x), float(y), float(radius), float(inner), float(start), float(end)], fill, stroke, width, False)

    def path(self, d: str, *, fill: str | None = None, stroke: str | None = "text", width: float = 2,
             dashed: bool = False) -> None:
        self._add("path", [], fill, stroke, width, dashed, str(d))

    def text(self, x: float, y: float, content: object, *, color: str = "text", size: float = 14,
             weight: float | str = "normal", anchor: Literal["start", "center", "end"] = "start",
             baseline: Literal["top", "middle", "bottom"] = "top") -> None:
        nums = [float(x), float(y), _pick(_ANCHORS, "anchor", anchor), _pick(_BASELINES, "baseline", baseline), float(size)]
        heavy = _pick(_WEIGHTS, "weight", weight) if isinstance(weight, str) else weight
        self._add("text", nums, color, None, 0, False, str(content), heavy)


def canvas(draw: Callable[[Painter], object], *, on_press: Callable[[Point], object] | None = None,
           on_drag: Callable[[Point], object] | None = None, on_release: Callable[[Point], object] | None = None,
           on_move: Callable[[Point | None], object] | None = None, **props: Unpack[CanvasProps]) -> Node:
    if not callable(draw):
        raise TypeError("ly.canvas expects a function that draws: ly.canvas(lambda p: p.circle(50, 50, 20))")
    size = Signal((0.0, 0.0))

    def local(name, fn):
        return (lambda info: fn(Point(info[0] - info[4], info[1] - info[5]))) if _handler(name, fn) else None

    grabs = {"drag_start": local("on_press", on_press), "drag": local("on_drag", on_drag),
             "drag_end": local("on_release", on_release)}
    move = _handler("on_move", on_move)
    events = {"size": size.set, **grabs, "hover": (lambda at: move(at and Point(*at))) if move else None}
    rest: Any = {**props, "style": [CANVAS, props.get("style")]}
    node = _create("canvas", events=events, **rest)
    if any(grabs.values()):
        _layrs.set_drag(node.id, "default")
    if move:
        _layrs.track_pointer(node.id)

    def paint():
        width, height = size()
        if width > 0 and height > 0:
            painter = Painter(width, height)
            draw(painter)
            _layrs.set_drawing(node.id, painter._ops)

    node._effects.append(Effect(paint))
    return node
