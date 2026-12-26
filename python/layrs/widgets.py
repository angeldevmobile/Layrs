from __future__ import annotations

from collections.abc import Callable
from typing import TYPE_CHECKING, Any, Literal, NamedTuple

from . import _layrs
from .state import Effect, Signal, is_reactive, read, untracked
from .style import Style, as_dicts

if TYPE_CHECKING:
    from typing_extensions import Self, Unpack

    from ._types import (BoxProps, ButtonProps, Dynamic, GlyphProps, GridProps, Handler, InputProps, PanelProps, Reactive,
                         SpinnerKind, StyleLike, TextareaProps, TextProps, Tracks)

_stack: list[int] = []
_owners: list[Node] = []
handlers: dict[int | None, dict[str, Any]] = {}
_drags: dict[int, Any] = {}
_roots: dict[int, Node] = {}


class ScrollInfo(NamedTuple):
    x: float
    y: float
    width: float
    height: float


class Node:
    __slots__ = ("id", "_effects", "_owned", "_owner")

    def __init__(self, node_id: int, effects: list[Effect]) -> None:
        self.id = node_id
        self._effects = effects
        self._owned: dict[int, Node] = {}
        self._owner = _owners[-1] if _owners else None
        if self._owner is not None:
            self._owner._owned[node_id] = self
        else:
            _roots[node_id] = self

    def _host(self) -> int:
        return self.id

    def __enter__(self) -> Self:
        _stack.append(self._host())
        _owners.append(self)
        return self

    def __exit__(self, *exc: object) -> None:
        _stack.pop()
        _owners.pop()

    def _dispose(self) -> None:
        for effect in self._effects:
            effect.dispose()
        handlers.pop(self.id, None)
        _drags.pop(self.id, None)
        _roots.pop(self.id, None)
        for child in self._owned.values():
            child._dispose()
        self._owned.clear()

    def focus(self) -> None:
        _layrs.focus(self.id)
        _layrs.flush()

    def blur(self) -> None:
        _layrs.focus(None)
        _layrs.flush()

    def remove(self) -> None:
        self._dispose()
        if self._owner is not None:
            self._owner._owned.pop(self.id, None)
        _layrs.remove(self.id)

    def __repr__(self) -> str:
        return f"<layrs node {self.id}>"


def _bind(source, apply, effects):
    if not is_reactive(source):
        return source
    initial = []

    def run():
        value = read(source)
        if initial:
            apply(value)
        else:
            initial.append(value)

    effects.append(Effect(run))
    return initial[0]


def _as_text(value):
    return "" if value is None else str(value)


def _handler(name, fn):
    if fn is not None and not callable(fn):
        raise TypeError(f"{name} must be a function")
    return fn


def _disabled(value):
    if isinstance(value, (dict, Style)):
        raise TypeError("disabled= expects True or False. To change how a disabled widget looks, use "
                        "style=ly.style(disabled={...})")
    return bool(value)


SELECTED = {"active": {"bg": "primary/15"}}


def _create(kind: Any, *, node_id=None, text=None, effects=None, events=None, content=None, style=None,
            on_click=None, on_focus=None, on_blur=None, disabled=None, focusable=None, selected=None, alt=None, live=None,
            context_menu=None, tooltip=None, drag=None, drag_group: Any = "", on_drop=None, on_files=None, index=None, cls: Any = None, **props: Any) -> Any:
    node_id = node_id or _layrs.new_id()
    effects = effects if effects is not None else []
    base = as_dicts(style)
    if selected is not None:
        base = [SELECTED] + base
    current = {}

    def restyle(key, value):
        current[key] = value
        _layrs.set_style(node_id, base + [current])

    for key, value in props.items():
        current[key] = _bind(value, lambda v, k=key: restyle(k, v), effects)

    if content is not None:
        text = _as_text(_bind(content, lambda v: _layrs.set_text(node_id, _as_text(v)), effects))

    off = _disabled(_bind(disabled, lambda v: _layrs.set_disabled(node_id, _disabled(v)), effects))
    parent = _stack[-1] if _stack else None
    _layrs.create(node_id, kind, parent, base + [current], text, on_click is not None or kind == "button", index)

    if off:
        _layrs.set_disabled(node_id, True)
    if selected is not None:
        if _bind(selected, lambda v: _layrs.set_active(node_id, bool(v)), effects):
            _layrs.set_active(node_id, True)
    if focusable is not None:
        if not _bind(focusable, lambda v: _layrs.set_focusable(node_id, bool(v)), effects):
            _layrs.set_focusable(node_id, False)
    if alt is not None:
        first = _bind(alt, lambda v: _layrs.set_alt(node_id, _alt(v)), effects)
        if _alt(first) is not None:
            _layrs.set_alt(node_id, _alt(first))
    if tooltip is not None:
        first = _bind(tooltip, lambda v: _layrs.set_tip(node_id, _alt(v)), effects)
        if _alt(first) is not None:
            _layrs.set_tip(node_id, _alt(first))
    if live is not None:
        _layrs.set_live(node_id, _live(live))
    if context_menu is not None:
        if not callable(context_menu) and not isinstance(context_menu, (list, tuple)):
            raise TypeError("context_menu= expects a list of ly.menu_item(...) or a function that returns one")
        _layrs.set_context(node_id, bool(context_menu))
        events = {**(events or {}), "context": lambda: _open_context(context_menu)}
    if drag is not None:
        _layrs.set_source(node_id, str(drag_group))
        _drags[node_id] = drag
    if _handler("on_drop", on_drop) is not None:
        _layrs.set_target(node_id, str(drag_group))
        events = {**(events or {}), "drop": lambda source: _dropped(source, on_drop)}
    if _handler("on_files", on_files) is not None:
        _layrs.accept_files(node_id)
        events = {**(events or {}), "files": on_files}
    own = {"click": _handler("on_click", on_click), "focus": _handler("on_focus", on_focus),
           "blur": _handler("on_blur", on_blur)}
    events = {k: v for k, v in {**(events or {}), **{k: v for k, v in own.items() if v}}.items() if v}
    if events:
        handlers[node_id] = events
    return (cls or Node)(node_id, effects)


def _dropped(source, on_drop):
    if source in _drags:
        return on_drop(untracked(read, _drags[source]))
    return None


def _open_context(items):
    from .menus import open_context
    open_context(items)


def _alt(value):
    return None if value is None or value == "" else str(value)


def _live(value):
    if value is True:
        return "polite"
    if value is False or value is None:
        return "off"
    if value in ("off", "polite", "assertive"):
        return value
    raise ValueError(f"live must be True, False, 'polite' or 'assertive', not {value!r}")


def box(**props: Unpack[BoxProps]) -> Node:
    return _create("box", **props)


def row(**props: Unpack[BoxProps]) -> Node:
    props.setdefault("direction", "row")
    return _create("box", **props)


def column(**props: Unpack[BoxProps]) -> Node:
    props.setdefault("direction", "column")
    return _create("box", **props)


def grid(cols: Dynamic[Tracks] = 1, **props: Unpack[GridProps]) -> Node:
    return _create("box", display="grid", cols=cols, **props)


def text(content: object = "", **props: Unpack[TextProps]) -> Node:
    selectable = props.pop("selectable", False)
    node = _create("text", content=content, **props)
    if selectable:
        _layrs.set_selectable(node.id, True)
    return node


def spinner(kind: Reactive[SpinnerKind] = "ring", *, size: Dynamic[float] = 20, stroke: Dynamic[float] = 2, **props: Unpack[GlyphProps]) -> Node:
    props.setdefault("w", size)
    props.setdefault("h", size)
    props.setdefault("color", "primary")
    props.setdefault("shrink", 0)
    node = _create("spinner", stroke=stroke, **props)
    _layrs.set_spin(node.id, _bind(kind, lambda v: _layrs.set_spin(node.id, v), node._effects))
    return node


def button(label: object = "", on_click: Handler | None = None, **props: Unpack[ButtonProps]) -> Node:
    return _create("button", content=label, on_click=on_click, **props)


def input(value: object = "", *, bind: Signal[Any] | None = None, placeholder: Reactive[str | None] = None,
          password: Reactive[bool | str] = False, on_change: Callable[[str], object] | None = None,
          on_submit: Handler | None = None, on_focus: Handler | None = None, on_blur: Handler | None = None,
          **props: Unpack[InputProps]) -> Node:
    node = _field(value, bind, placeholder, on_change, on_submit, on_focus, on_blur, props)
    mask = _mask(_bind(password, lambda v: _layrs.set_mask(node.id, _mask(v)), node._effects))
    if mask is not None:
        _layrs.set_mask(node.id, mask)
    return node


AREA = {"h": "auto", "py": 8}


def textarea(value: object = "", *, bind: Signal[Any] | None = None, placeholder: Reactive[str | None] = None,
             rows: int = 3, max_rows: int | None = None, on_change: Callable[[str], object] | None = None,
             on_submit: Handler | None = None, on_focus: Handler | None = None, on_blur: Handler | None = None,
             **props: Unpack[TextareaProps]) -> Node:
    most = rows if max_rows is None else max_rows
    if not 1 <= rows <= most <= 1000:
        raise ValueError(f"rows and max_rows must satisfy 1 <= rows <= max_rows <= 1000, not {rows!r} and {max_rows!r}")
    node = _field(value, bind, placeholder, on_change, on_submit, on_focus, on_blur,
                  {**props, "style": [AREA, props.get("style")]})
    _layrs.set_rows(node.id, rows, most)
    return node


def _field(value, bind, placeholder, on_change, on_submit, on_focus, on_blur, props) -> Node:
    if bind is not None and not isinstance(bind, Signal):
        raise TypeError("bind= expects a ly.state(...)")
    on_change = _handler("on_change", on_change)
    node_id = _layrs.new_id()
    effects: list[Effect] = []
    synced: list[str | None] = [None]

    def show(v):
        text = _as_text(v)
        if text != synced[0]:
            synced[0] = text
            _layrs.set_text(node_id, text)

    def changed(text):
        synced[0] = text
        if bind is not None:
            bind.set(text)
        if on_change is not None:
            on_change(text)

    synced[0] = _as_text(_bind(bind if bind is not None else value, show, effects))
    events = {
        "change": changed,
        "submit": _handler("on_submit", on_submit),
        "focus": _handler("on_focus", on_focus),
        "blur": _handler("on_blur", on_blur),
    }
    node = _create("input", node_id=node_id, text=synced[0], effects=effects, events=events, **props)
    hint = _bind(placeholder, lambda v: _layrs.set_placeholder(node_id, None if v is None else str(v)), effects)
    if hint is not None:
        _layrs.set_placeholder(node_id, str(hint))
    return node


def _mask(value):
    if value is None or value is False:
        return None
    if value is True:
        return "•"
    if isinstance(value, str) and len(value) == 1:
        return value
    raise ValueError(f"password= expects True, False or a single mask character, not {value!r}")


_CONTENT_KEYS = {"direction", "gap", "gap_x", "gap_y", "p", "px", "py", "pt", "pr", "pb", "pl",
                 "align", "justify", "wrap", "center", "display", "cols", "rows"}
_AXES = {"y": (False, True), "x": (True, False), "both": (True, True)}


def _split(props):
    inner = {k: v for k, v in props.items() if k in _CONTENT_KEYS}
    outer = {k: v for k, v in props.items() if k not in _CONTENT_KEYS}
    return outer, inner


def _offset(value):
    if value == "start":
        return 0.0
    if value == "end":
        return float("inf")
    return None if value is None else float(value)


class ScrollNode(Node):
    __slots__ = ("content",)

    def __init__(self, outer: Node, inner: Node) -> None:
        if inner._owner is not None:
            inner._owner._owned.pop(inner.id, None)
        super().__init__(outer.id, outer._effects + inner._effects)
        self.content = inner.id

    def _host(self) -> int:
        return self.content

    def scroll_to(self, x: float | Literal["start", "end"] | None = None,
                  y: float | Literal["start", "end"] | None = None) -> None:
        _layrs.scroll_to(self.id, _offset(x), _offset(y))
        _layrs.flush()

    def __repr__(self) -> str:
        return f"<layrs scroll {self.id}>"


def scroll(axis: Literal["y", "x", "both"] = "y", *, style: StyleLike = None,
           on_scroll: Callable[[ScrollInfo], object] | None = None, **props: Unpack[PanelProps]) -> ScrollNode:
    return _scroll(ScrollNode, axis, style, on_scroll, props)


def _scroll(cls, axis, style, on_scroll, props):
    on_scroll = _handler("on_scroll", on_scroll)
    if axis not in _AXES:
        raise ValueError(f"axis must be 'y', 'x' or 'both', not {axis!r}")
    outer_styles, inner_styles = [], []
    for d in as_dicts(style):
        o, i = _split(d)
        outer_styles.append(o)
        inner_styles.append(i)
    outer_props, inner_props = _split(props)
    outer_props.setdefault("direction", "row" if axis == "x" else "column")
    inner_props.setdefault("direction", "row" if axis == "x" else "column")
    inner_props["shrink"] = 0
    if axis == "both":
        inner_props.setdefault("align_self", "start")
        inner_props.setdefault("min_w", "100%")
    events = {"scroll": (lambda info: on_scroll(ScrollInfo(*info))) if on_scroll else None}
    outer = _create("scroll", style=outer_styles, events=events, **outer_props)
    x, y = _AXES[axis]
    _layrs.set_scroll_axes(outer.id, x, y)
    _stack.append(outer.id)
    try:
        inner = _create("box", style=inner_styles, **inner_props)
    finally:
        _stack.pop()
    return cls(outer, inner)
