from __future__ import annotations

from typing import TYPE_CHECKING, Any

from . import _layrs
from .widgets import Node, _handler, handlers

if TYPE_CHECKING:
    from ._types import Handler

APP = 0
_active: list[ShortcutNode] = []


def _pressed(name: str) -> Any:
    for node in reversed(_active):
        if node.key == name:
            return node.action()
    return None


def _sync() -> None:
    handlers[APP] = {"key": _pressed}
    _layrs.set_keys(APP, [node.key for node in _active])


class ShortcutNode(Node):
    __slots__ = ("key", "action")

    key: str
    action: Any

    def _dispose(self) -> None:
        super()._dispose()
        if self in _active:
            _active.remove(self)
            _sync()

    def __repr__(self) -> str:
        return f"<layrs shortcut {self.key}>"


def shortcut(key: str, action: Handler) -> ShortcutNode:
    if _handler("action", action) is None:
        raise TypeError("ly.shortcut expects a key and a function")
    node_id = _layrs.new_id()
    _layrs.set_keys(node_id, [key])
    node = ShortcutNode(node_id, [])
    node.key = key
    node.action = action
    _active.append(node)
    _sync()
    return node
