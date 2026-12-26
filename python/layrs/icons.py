from __future__ import annotations

import difflib
from typing import TYPE_CHECKING, Any

from . import _layrs
from .state import is_reactive, read
from .widgets import Node, _create

if TYPE_CHECKING:
    from typing_extensions import Unpack

    from ._types import Dynamic, GlyphProps, Reactive

_names: frozenset[str] | None = None


def names() -> frozenset[str]:
    global _names
    if _names is None:
        _names = frozenset(_layrs.icon_names())
    return _names


def is_icon(name: object) -> bool:
    return isinstance(name, str) and name in names()


def _check(name: object) -> str:
    name = str(name)
    if name not in names():
        close = difflib.get_close_matches(name, names(), n=3)
        hint = f"; did you mean {' or '.join(repr(c) for c in close)}?" if close else ""
        raise ValueError(f"unknown icon {name!r}{hint}")
    return name


class _Icon:
    def __call__(self, name: Reactive[str], *, size: Dynamic[float] | None = None, stroke: Dynamic[float] | None = None,
                 **props: Unpack[GlyphProps]) -> Node:
        styles: dict[str, Any] = dict(props)
        if size is not None:
            styles.setdefault("w", size)
            styles.setdefault("h", size)
        if stroke is not None:
            styles["stroke"] = stroke
        styles.setdefault("shrink", 0)
        content = (lambda: _check(read(name))) if is_reactive(name) else _check(name)
        return _create("icon", content=content, **styles)

    def names(self) -> list[str]:
        return sorted(names())

    def license(self) -> str:
        return _layrs.icon_license()


icon = _Icon()
