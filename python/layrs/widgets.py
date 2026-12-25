from typing import NamedTuple

from . import _layrs
from .state import Effect, Signal, is_reactive, read
from .style import as_dicts

_stack = []
_owners = []
handlers = {}


class ScrollInfo(NamedTuple):
    x: float
    y: float
    width: float
    height: float


class Node:
    __slots__ = ("id", "_effects", "_owned", "_owner")

    def __init__(self, node_id, effects):
        self.id = node_id
        self._effects = effects
        self._owned = {}
        self._owner = _owners[-1] if _owners else None
        if self._owner is not None:
            self._owner._owned[node_id] = self

    def _host(self):
        return self.id

    def __enter__(self):
        _stack.append(self._host())
        _owners.append(self)
        return self

    def __exit__(self, *exc):
        _stack.pop()
        _owners.pop()

    def _dispose(self):
        for effect in self._effects:
            effect.dispose()
        handlers.pop(self.id, None)
        for child in self._owned.values():
            child._dispose()
        self._owned.clear()

    def focus(self):
        _layrs.focus(self.id)
        _layrs.flush()

    def blur(self):
        _layrs.focus(None)
        _layrs.flush()

    def remove(self):
        self._dispose()
        if self._owner is not None:
            self._owner._owned.pop(self.id, None)
        _layrs.remove(self.id)

    def __repr__(self):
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
        raise TypeError(f"{name} debe ser una función")
    return fn


SELECTED = {"active": {"bg": "primary/15"}}


def _create(kind, *, node_id=None, text=None, effects=None, events=None, content=None, style=None,
            on_click=None, on_focus=None, on_blur=None, disabled=None, focusable=None, selected=None, alt=None, live=None,
            context_menu=None, index=None, cls=None, **props):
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

    parent = _stack[-1] if _stack else None
    _layrs.create(node_id, kind, parent, base + [current], text, on_click is not None or kind == "button", index)

    if disabled is not None:
        if _bind(disabled, lambda v: _layrs.set_disabled(node_id, bool(v)), effects):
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
    if live is not None:
        _layrs.set_live(node_id, _live(live))
    if context_menu is not None:
        if not callable(context_menu) and not isinstance(context_menu, (list, tuple)):
            raise TypeError("context_menu= espera una lista de ly.menu_item(...) o una función que la devuelva")
        _layrs.set_context(node_id, bool(context_menu))
        events = {**(events or {}), "context": lambda: _open_context(context_menu)}
    own = {"click": _handler("on_click", on_click), "focus": _handler("on_focus", on_focus),
           "blur": _handler("on_blur", on_blur)}
    events = {k: v for k, v in {**(events or {}), **{k: v for k, v in own.items() if v}}.items() if v}
    if events:
        handlers[node_id] = events
    return (cls or Node)(node_id, effects)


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
    raise ValueError(f"live debe ser True, False, 'polite' o 'assertive', no {value!r}")


def box(**props):
    return _create("box", **props)


def row(**props):
    props.setdefault("direction", "row")
    return _create("box", **props)


def column(**props):
    props.setdefault("direction", "column")
    return _create("box", **props)


def grid(cols=1, **props):
    return _create("box", display="grid", cols=cols, **props)


def text(content="", **props):
    return _create("text", content=content, **props)


def spinner(*, size=20, stroke=2, **props):
    props.setdefault("w", size)
    props.setdefault("h", size)
    props.setdefault("color", "primary")
    props.setdefault("shrink", 0)
    return _create("spinner", stroke=stroke, **props)


def button(label="", on_click=None, **props):
    return _create("button", content=label, on_click=on_click, **props)


def input(value="", *, bind=None, placeholder=None, password=False, on_change=None, on_submit=None,
          on_focus=None, on_blur=None, **props):
    if bind is not None and not isinstance(bind, Signal):
        raise TypeError("bind= espera un ly.state(...)")
    on_change = _handler("on_change", on_change)
    node_id = _layrs.new_id()
    effects = []
    synced = [None]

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
    mask = _mask(_bind(password, lambda v: _layrs.set_mask(node_id, _mask(v)), effects))
    if mask is not None:
        _layrs.set_mask(node_id, mask)
    return node


def _mask(value):
    if value is None or value is False:
        return None
    if value is True:
        return "•"
    if isinstance(value, str) and len(value) == 1:
        return value
    raise ValueError(f"password= espera True, False o un solo carácter de máscara, no {value!r}")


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

    def __init__(self, outer, inner):
        if inner._owner is not None:
            inner._owner._owned.pop(inner.id, None)
        super().__init__(outer.id, outer._effects + inner._effects)
        self.content = inner.id

    def _host(self):
        return self.content

    def scroll_to(self, x=None, y=None):
        _layrs.scroll_to(self.id, _offset(x), _offset(y))
        _layrs.flush()

    def __repr__(self):
        return f"<layrs scroll {self.id}>"


def scroll(axis="y", *, style=None, on_scroll=None, **props):
    return _scroll(ScrollNode, axis, style, on_scroll, props)


def _scroll(cls, axis, style, on_scroll, props):
    on_scroll = _handler("on_scroll", on_scroll)
    if axis not in _AXES:
        raise ValueError(f"axis debe ser 'y', 'x' o 'both', no {axis!r}")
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
