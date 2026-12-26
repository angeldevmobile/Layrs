from __future__ import annotations

from collections.abc import Callable, Iterable
from typing import TYPE_CHECKING, Any

from . import _layrs
from .state import Effect, Signal, is_reactive, read, untracked
from .style import style as make_style
from .icons import icon as make_icon
from .icons import is_icon
from .widgets import Node, _create, _handler

if TYPE_CHECKING:
    from typing_extensions import Unpack

    from ._types import Direction, Dynamic, NavProps, Reactive, StyleLike

ITEM = make_style(direction="row", align="center", gap=8, px=12, h=36, radius="theme", shrink=0, transition="theme",
                  hover={"bg": "subtle"}, active={"bg": "primary/12"})
LABEL = make_style(color="muted", weight="medium", truncate=True, transition="theme",
                   hover={"color": "text"}, active={"color": "primary"})
ICON = make_style(color="muted", shrink=0, transition="theme", hover={"color": "text"}, active={"color": "primary"})


def _entry(item):
    if isinstance(item, dict):
        if "value" not in item:
            raise ValueError(f"each ly.nav item needs a 'value': {item!r}")
        value = item["value"]
        return value, item.get("icon"), item.get("label", str(value))
    if isinstance(item, (tuple, list)):
        if len(item) == 2:
            return item[0], None, item[1]
        if len(item) == 3:
            return tuple(item)
        raise ValueError(f"each ly.nav item is (value, label) or (value, icon, label), not {item!r}")
    return item, None, str(item)


class _Nav:
    def __init__(self, container: Node, current: Signal[Any], styles: Any, labels_from: str | None, on_change: Any) -> None:
        self.container = container
        self.current = current
        self.item_style, self.label_style, self.icon_style = styles
        self.labels_from = labels_from
        self.on_change = on_change
        self.items: list[Any] = []
        self.lit: Any = None

    def select(self, value):
        self.current.set(value)
        if self.on_change is not None:
            self.on_change(value)

    def build(self, entries):
        for item, _ in self.items:
            item.remove()
        self.items = []
        self.lit = None
        with self.container:
            for value, icon, label in entries:
                item = _create("box", style=[ITEM, self.item_style], on_click=lambda v=value: self.select(v))
                parts = [item]
                with item:
                    if callable(icon):
                        made = untracked(icon)
                        if made is not None:
                            parts.append(made)
                    elif is_icon(icon):
                        parts.append(make_icon(icon, style=[ICON, self.icon_style]))
                    elif icon is not None:
                        parts.append(_create("text", content=str(icon), style=[ICON, self.icon_style]))
                    extra = {"hide_below": self.labels_from} if self.labels_from else {}
                    parts.append(_create("text", content=label, style=[LABEL, self.label_style], **extra))
                self.items.append((item, (value, [p.id for p in parts])))
        self.light(untracked(self.current))

    def light(self, value):
        for _, (item_value, ids) in self.items:
            on = item_value == value
            for node_id in ids:
                _layrs.set_active(node_id, on)
        self.lit = value


def nav(items: Reactive[Iterable[Any] | None], *, bind: Signal[Any] | None = None,
        direction: Dynamic[Direction] = "column", item_style: StyleLike = None, label_style: StyleLike = None,
        icon_style: StyleLike = None, labels_from: str | None = None, on_change: Callable[[Any], object] | None = None,
        arrows: bool = True, style: StyleLike = None, **props: Unpack[NavProps]) -> Node:
    if bind is not None and not isinstance(bind, Signal):
        raise TypeError("bind= expects a ly.state(...)")
    on_change = _handler("on_change", on_change)
    props.setdefault("gap", 2)
    container = _create("box", direction=direction, style=style, **props)
    if arrows:
        _layrs.set_arrows(container.id, True)
    current = bind if bind is not None else Signal(None)
    nav_state = _Nav(container, current, (item_style, label_style, icon_style), labels_from, on_change)

    def load(value):
        entries = [_entry(item) for item in (value or [])]
        if current.peek() is None and entries:
            current.set(entries[0][0])
        nav_state.build(entries)

    if is_reactive(items):
        container._effects.append(Effect(lambda: untracked(load, read(items))))
    else:
        load(items)

    def follow():
        value = current()
        if value != nav_state.lit:
            untracked(nav_state.light, value)

    container._effects.append(Effect(follow))
    return container
