from __future__ import annotations

from typing import TYPE_CHECKING, Any

from .state import Signal, is_reactive
from .style import Style, fade, pop
from .widgets import Node, _create, _handler, _stack

if TYPE_CHECKING:
    from typing_extensions import Unpack

    from ._types import DialogProps, Dynamic, Handler, Reactive, StyleLike

PANEL = Style(direction="column", gap=12, p=20, bg="surface", color="text", border="1 subtle", radius=12,
              shadow="xl", w=440, max_w="100%", max_h="100%")


class DialogNode(Node):
    __slots__ = ("panel",)

    def __init__(self, layer: Node, panel: Node) -> None:
        if panel._owner is not None:
            panel._owner._owned.pop(panel.id, None)
        super().__init__(layer.id, layer._effects + panel._effects)
        self.panel = panel.id

    def _host(self) -> int:
        return self.panel

    def __repr__(self) -> str:
        return f"<layrs dialog {self.id}>"


def dialog(open: Reactive[bool], *, on_close: Handler | None = None, backdrop: Dynamic[str] = "black/55",
           style: StyleLike = None, **props: Unpack[DialogProps]) -> DialogNode:
    if not is_reactive(open) and not isinstance(open, bool):
        raise TypeError("open= expects a ly.state(...), a function or a bool")
    close = _handler("on_close", on_close)
    if close is None and isinstance(open, Signal):
        signal = open
        close = lambda: signal.set(False)
    layer = _create("layer", visible=open, bg=backdrop, align="center", justify="center", p=24, style=fade,
                    events={"dismiss": close})
    _stack.append(layer.id)
    try:
        panel = _create("box", style=[PANEL, pop, style], visible=open, **props)
    finally:
        _stack.pop()
    return DialogNode(layer, panel)
