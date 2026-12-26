from __future__ import annotations

import inspect
import math
from collections.abc import Callable, Hashable, Iterable
from typing import TYPE_CHECKING, Any, Literal, TypeVar, overload

from . import _layrs
from .state import Effect, is_reactive, read, untracked
from .widgets import Node, ScrollInfo, _create, _handler, _offset

if TYPE_CHECKING:
    from typing_extensions import Unpack

    from ._types import ListProps, Reactive, StyleLike

T = TypeVar("T")

NO_KEY = object()
FIRST_GUESS = 40.0
REUSE_WINDOW = 1000


def _takes_index(fn):
    try:
        params = inspect.signature(fn).parameters.values()
    except (TypeError, ValueError):
        return False
    positional = [p for p in params if p.kind in (p.POSITIONAL_ONLY, p.POSITIONAL_OR_KEYWORD)]
    return len(positional) >= 2 or any(p.kind == p.VAR_POSITIONAL for p in params)


def _same(a, b):
    if a is b:
        return True
    try:
        return bool(a == b)
    except Exception:
        return False


def _default_key(item, index):
    try:
        hash(item)
    except TypeError:
        return NO_KEY
    return item


class ListNode(Node):
    __slots__ = ("_rows",)

    _rows: _Rows

    def scroll_to(self, y: float | Literal["start", "end"]) -> None:
        _layrs.scroll_to(self.id, None, _offset(y))
        _layrs.flush()

    def scroll_to_index(self, index: int) -> None:
        _layrs.list_scroll_to_index(self.id, max(0, int(index)))
        _layrs.flush()

    @property
    def visible(self) -> list[int]:
        return sorted(self._rows.built)


class _Rows:
    def __init__(self, area: ListNode, row: Any, key: Any, with_index: bool) -> None:
        self.area = area
        self.row = row
        self.key = key
        self.with_index = with_index
        self.items: list[Any] = []
        self.built: dict[int, tuple[Node, Any, Any]] = {}

    def key_of(self, item, index):
        return self.key(item, index)

    def build(self, i):
        item = self.items[i]
        wrapper = _create("box", direction="column")
        _layrs.list_slot(self.area.id, wrapper.id, i)
        self.built[i] = (wrapper, self.key_of(item, i), item)
        with wrapper:
            untracked(self.row, item, i) if self.with_index else untracked(self.row, item)

    def show(self, start, end, keep=None):
        end = min(end, len(self.items))
        for i in [i for i in self.built if not start <= i < end and i != keep]:
            self.built.pop(i)[0].remove()
        with self.area:
            for i in range(start, end):
                if i not in self.built:
                    self.build(i)

    def load(self, items):
        self.items = items
        first = {}
        if self.built:
            lo = max(0, min(self.built) - REUSE_WINDOW)
            hi = min(len(items), max(self.built) + 1 + REUSE_WINDOW)
            for i in range(lo, hi):
                k = self.key_of(items[i], i)
                if k is not NO_KEY:
                    first.setdefault(k, i)
        built, kept = {}, []
        for i, (node, k, item) in sorted(self.built.items()):
            j = first.get(k) if k is not NO_KEY else None
            reusable = (j is not None and j not in built and _same(items[j], item)
                        and (not self.with_index or j == i))
            if reusable:
                built[j] = (node, k, items[j])
                kept.append((node.id, j))
            else:
                node.remove()
        self.built = built
        _layrs.list_reset(self.area.id, len(items), kept)


def _key_function(key):
    if key is None:
        return _default_key
    if not callable(key):
        raise TypeError("key= must be a function that takes an item and returns its key")
    return lambda item, index: key(item)


@overload
def list_view(items: Reactive[Iterable[T] | None], row: Callable[[T], object], *, key: Callable[[T], Hashable] | None = None,
              gap: float = 0, estimate: float | None = None, overscan: float = 200, axis: Literal["y", "both"] = "y",
              on_scroll: Callable[[ScrollInfo], object] | None = None, style: StyleLike = None,
              **props: Unpack[ListProps]) -> ListNode: ...
@overload
def list_view(items: Reactive[Iterable[T] | None], row: Callable[[T, int], object], *, key: Callable[[T], Hashable] | None = None,
              gap: float = 0, estimate: float | None = None, overscan: float = 200, axis: Literal["y", "both"] = "y",
              on_scroll: Callable[[ScrollInfo], object] | None = None, style: StyleLike = None,
              **props: Unpack[ListProps]) -> ListNode: ...
def list_view(items: Any, row: Any, *, key: Callable[[Any], Hashable] | None = None,
              gap: float = 0, estimate: float | None = None, overscan: float = 200, axis: Literal["y", "both"] = "y",
              on_scroll: Callable[[ScrollInfo], object] | None = None, style: StyleLike = None,
              **props: Unpack[ListProps]) -> ListNode:
    if not callable(row):
        raise TypeError("row= must be a function that builds a row")
    if estimate is not None and estimate <= 0:
        raise ValueError("estimate must be greater than 0")
    if gap < 0 or overscan < 0:
        raise ValueError("gap and overscan cannot be negative")
    if axis not in ("y", "both"):
        raise ValueError(f"axis of ly.list must be 'y' or 'both', not {axis!r}")
    on_scroll = _handler("on_scroll", on_scroll)
    rows: Any = None

    def on_range(span):
        rows.show(*span)

    def scrolled(info):
        if on_scroll is not None:
            on_scroll(ScrollInfo(*info))

    area = _create("list", style=style, cls=ListNode,
                   events={"range": on_range, "scroll": scrolled}, **props)
    rows = _Rows(area, row, _key_function(key), _takes_index(row))
    area._rows = rows
    if axis == "both":
        _layrs.set_scroll_axes(area.id, True, True)
    _layrs.list_config(area.id, 0, float(gap), None if estimate is None else float(estimate), float(overscan))
    first = [True]

    def load(value):
        rows.load([] if value is None else list(value))
        if first[0]:
            first[0] = False
            from .app import _app
            guess = estimate or FIRST_GUESS
            rows.show(0, math.ceil(_app["size"][1] / guess) + 1)

    if is_reactive(items):
        area._effects.append(Effect(lambda: untracked(load, read(items))))
    else:
        load(items)
    return area
