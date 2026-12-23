from . import _layrs
from .state import Effect, Signal, is_reactive, read
from .style import as_dicts

_stack = []
handlers = {}


class Node:
    __slots__ = ("id", "_effects")

    def __init__(self, node_id, effects):
        self.id = node_id
        self._effects = effects

    def __enter__(self):
        _stack.append(self.id)
        return self

    def __exit__(self, *exc):
        _stack.pop()

    def focus(self):
        _layrs.focus(self.id)
        _layrs.flush()

    def blur(self):
        _layrs.focus(None)
        _layrs.flush()

    def remove(self):
        for effect in self._effects:
            effect.dispose()
        handlers.pop(self.id, None)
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


def _create(kind, *, node_id=None, text=None, effects=None, events=None, content=None, style=None,
            on_click=None, disabled=None, **props):
    node_id = node_id or _layrs.new_id()
    effects = effects if effects is not None else []
    base = as_dicts(style)
    current = {}

    def restyle(key, value):
        current[key] = value
        _layrs.set_style(node_id, base + [current])

    for key, value in props.items():
        current[key] = _bind(value, lambda v, k=key: restyle(k, v), effects)

    if content is not None:
        text = _as_text(_bind(content, lambda v: _layrs.set_text(node_id, _as_text(v)), effects))

    parent = _stack[-1] if _stack else None
    _layrs.create(node_id, kind, parent, base + [current], text, on_click is not None)

    if disabled is not None:
        if _bind(disabled, lambda v: _layrs.set_disabled(node_id, bool(v)), effects):
            _layrs.set_disabled(node_id, True)
    events = {k: v for k, v in {**(events or {}), "click": _handler("on_click", on_click)}.items() if v}
    if events:
        handlers[node_id] = events
    return Node(node_id, effects)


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
    if _bind(password, lambda v: _layrs.set_password(node_id, bool(v)), effects):
        _layrs.set_password(node_id, True)
    return node
