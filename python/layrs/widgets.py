from . import _layrs
from .state import Effect, is_reactive, read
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


def _create(kind, *, content=None, style=None, on_click=None, disabled=None, **props):
    node_id = _layrs.new_id()
    effects = []
    base = as_dicts(style)
    current = {}

    def restyle(key, value):
        current[key] = value
        _layrs.set_style(node_id, base + [current])

    for key, value in props.items():
        current[key] = _bind(value, lambda v, k=key: restyle(k, v), effects)

    text = None
    if content is not None:
        text = _as_text(_bind(content, lambda v: _layrs.set_text(node_id, _as_text(v)), effects))

    parent = _stack[-1] if _stack else None
    _layrs.create(node_id, kind, parent, base + [current], text, on_click is not None)

    if disabled is not None:
        if _bind(disabled, lambda v: _layrs.set_disabled(node_id, bool(v)), effects):
            _layrs.set_disabled(node_id, True)
    if on_click is not None:
        if not callable(on_click):
            raise TypeError("on_click debe ser una función")
        handlers[node_id] = on_click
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
