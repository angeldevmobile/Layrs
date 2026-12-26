from __future__ import annotations

from typing import TYPE_CHECKING, Any

from . import _layrs
from .state import Effect, Signal, is_reactive, read
from .style import Style
from .widgets import Node, _as_text, _create, _handler, _stack, handlers

if TYPE_CHECKING:
    from typing_extensions import Unpack

    from ._types import Handler, Reactive, StyleLike, WindowProps

CONTENT = Style(direction="column", w="100%", h="100%", bg="background")


class WindowNode(Node):
    __slots__ = ("content",)

    content: int

    def _host(self) -> int:
        return self.content

    def __repr__(self) -> str:
        return f"<layrs window {self.id}>"


def window(open: Reactive[bool], *, title: Reactive[str] = "", size: tuple[float, float] = (640, 480),
           on_close: Handler | None = None, style: StyleLike = None, **props: Unpack[WindowProps]) -> WindowNode:
    if not is_reactive(open) and not isinstance(open, bool):
        raise TypeError("open= expects a ly.state(...), a function or a bool")
    width, height = size
    if width <= 0 or height <= 0:
        raise ValueError(f"size must be greater than 0, not {size!r}")
    close: Any = _handler("on_close", on_close)
    if close is None and isinstance(open, Signal):
        signal = open
        close = lambda: signal.set(False)
    node_id = _layrs.new_id()
    effects: list[Effect] = []
    node = WindowNode(node_id, effects)
    _layrs.add_window(node_id, "", float(width), float(height))
    if close is not None:
        handlers[node_id] = {"dismiss": close}
    _stack.append(node_id)
    try:
        content = _create("box", effects=effects, style=[CONTENT, style], **props)
    finally:
        _stack.pop()
    node.content = content.id
    if content._owner is not None:
        content._owner._owned.pop(content.id, None)
    effects.append(Effect(lambda: _layrs.title_window(node_id, _as_text(read(title)))))
    effects.append(Effect(lambda: _layrs.show_window(node_id, bool(read(open)))))
    return node
