from __future__ import annotations

from typing import TYPE_CHECKING, Any

from . import _layrs
from .state import Signal, is_reactive
from .style import Style
from .widgets import Node, _create, _handler, _stack

if TYPE_CHECKING:
    from typing_extensions import Unpack

    from ._types import Handler, Placement, PopoverProps, Reactive, StyleLike

PANEL = Style(direction="column", bg="surface", color="text", border="1 subtle", radius=10, shadow="lg", p=6,
              enter={"opacity": 0}, transition=90)
_ALIGN = {"": 0.0, "center": 0.5, "end": 1.0}


def popover(open: Reactive[bool], *, anchor: Node | None = None, placement: Placement = "bottom",
            offset: float = 4, match_width: bool = False, on_close: Handler | None = None, style: StyleLike = None,
            **props: Unpack[PopoverProps]) -> Node:
    if not is_reactive(open) and not isinstance(open, bool):
        raise TypeError("open= expects a ly.state(...), a function or a bool")
    side, _, align = placement.partition("-")
    if side not in ("bottom", "top") or align not in _ALIGN:
        raise ValueError(f"placement must be 'bottom' or 'top', alone or with '-center' or '-end', not {placement!r}")
    target = anchor.id if anchor is not None else _stack[-1] if _stack else None
    if target is None:
        raise RuntimeError("ly.popover needs a widget to open next to: pass anchor= or put it inside one")
    close: Any = _handler("on_close", on_close)
    if close is None and isinstance(open, Signal):
        signal = open
        close = lambda: signal.set(False)
    _stack.append(target)
    try:
        node = _create("float", visible=open, style=[PANEL, style], events={"dismiss": close}, **props)
    finally:
        _stack.pop()
    _layrs.set_place(node.id, side == "top", _ALIGN[align], float(offset), bool(match_width))
    _layrs.set_role(node.id, "dialog")
    return node
