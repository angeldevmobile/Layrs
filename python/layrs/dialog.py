from .state import Signal, is_reactive
from .style import Style, fade, pop
from .widgets import Node, _create, _handler, _stack

PANEL = Style(direction="column", gap=12, p=20, bg="surface", color="text", border="1 subtle", radius=12,
              shadow="xl", w=440, max_w="100%", max_h="100%")


class DialogNode(Node):
    __slots__ = ("panel",)

    def __init__(self, layer, panel):
        if panel._owner is not None:
            panel._owner._owned.pop(panel.id, None)
        super().__init__(layer.id, layer._effects + panel._effects)
        self.panel = panel.id

    def _host(self):
        return self.panel

    def __repr__(self):
        return f"<layrs dialog {self.id}>"


def dialog(open, *, on_close=None, backdrop="black/55", style=None, **props):
    if not is_reactive(open) and not isinstance(open, bool):
        raise TypeError("open= espera un ly.state(...), una función o un bool")
    on_close = _handler("on_close", on_close)
    if on_close is None and isinstance(open, Signal):
        def on_close():
            open.set(False)
    layer = _create("layer", visible=open, bg=backdrop, align="center", justify="center", p=24, style=fade,
                    events={"dismiss": on_close})
    _stack.append(layer.id)
    try:
        panel = _create("box", style=[PANEL, pop, style], visible=open, **props)
    finally:
        _stack.pop()
    return DialogNode(layer, panel)
