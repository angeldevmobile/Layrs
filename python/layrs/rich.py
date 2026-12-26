from __future__ import annotations

from typing import TYPE_CHECKING, Any

from . import _layrs
from .state import Effect, read
from .widgets import Node, _as_text, _create, _handler

if TYPE_CHECKING:
    from typing_extensions import Unpack

    from ._types import FontSize, FontWeight, Handler, Reactive, TextProps


class Span:
    __slots__ = ("content", "color", "size", "weight", "flags", "on_click")

    def __init__(self, content: Any, color: Any, size: Any, weight: Any, flags: tuple[bool, bool, bool, bool],
                 on_click: Any) -> None:
        self.content = content
        self.color = color
        self.size = size
        self.weight = weight
        self.flags = flags
        self.on_click = on_click

    def __repr__(self) -> str:
        return f"<layrs span {self.content!r}>"


def span(content: object = "", *, color: Reactive[str | None] = None, size: FontSize | None = None,
         weight: FontWeight | None = None, italic: bool = False, mono: bool = False, underline: bool | None = None,
         strike: bool = False, on_click: Handler | None = None) -> Span:
    link = _handler("on_click", on_click) is not None
    if link and color is None:
        color = "primary"
    flags = (mono, italic, link if underline is None else underline, strike)
    return Span(content, color, size, weight, flags, on_click)


def rich_text(*parts: object, **props: Unpack[TextProps]) -> Node:
    selectable = props.pop("selectable", False)
    actions: list[Any] = []

    def follow(index):
        return actions[index]() if index < len(actions) and actions[index] else None

    node = _create("text", text="", events={"link": follow}, **props)

    def show():
        texts, spans, found = [], [], []
        for part in parts:
            value = read(part)
            piece = value if isinstance(value, Span) else Span(value, None, None, None, (False, False, False, False), None)
            text = _as_text(read(piece.content))
            texts.append(text)
            spans.append((len(text), read(piece.color), piece.size, piece.weight, (*piece.flags, piece.on_click is not None)))
            found.append(piece.on_click)
        actions[:] = found
        _layrs.set_spans(node.id, "".join(texts), spans)

    node._effects.append(Effect(show))
    if selectable:
        _layrs.set_selectable(node.id, True)
    return node
