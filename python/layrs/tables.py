from __future__ import annotations

from collections.abc import Callable, Hashable, Iterable, Mapping, Sequence
from typing import TYPE_CHECKING, Any, Literal

from . import _layrs
from .icons import icon
from .lists import ListNode, list_view
from .state import Signal, read
from .style import Style
from .widgets import Node, _create, _handler, _scroll, ScrollNode, text

if TYPE_CHECKING:
    from typing_extensions import Unpack

    from ._types import Reactive, TableProps

FRAME = Style(direction="column", bg="surface", border="1 subtle", radius="theme", clip=True, min_h=0)
HEAD = Style(direction="row", align="center", gap=4, pl=12, h=36, min_w=0)
LINE = Style(direction="row", align="center", border_b="1 subtle/60", hover={"bg": "subtle/50"}, active={"bg": "primary/12"})
_JUSTIFY = {"start": "start", "center": "center", "end": "end"}


class TableColumn:
    __slots__ = ("key", "title", "width", "min_width", "align", "cell", "sort", "resizable")

    def __init__(self, key: Any, title: str, width: float | None, min_width: float, align: Any, cell: Any, sort: Any,
                 resizable: bool) -> None:
        self.key = key
        self.title = title
        self.width = width
        self.min_width = min_width
        self.align = align
        self.cell = cell
        self.sort = sort
        self.resizable = resizable

    def value(self, row: Any) -> Any:
        if callable(self.key):
            return self.key(row)
        if isinstance(self.key, int) or isinstance(row, Mapping):
            return row[self.key]
        return getattr(row, self.key)

    def __repr__(self) -> str:
        return f"<layrs table column {self.title!r}>"


def table_column(key: str | int | Callable[[Any], Any], title: str | None = None, *, width: float | None = None,
                 min_width: float = 60, align: Literal["start", "center", "end"] = "start",
                 cell: Callable[[Any], object] | None = None, sort: bool | Callable[[Any], Any] = True,
                 resizable: bool = True) -> TableColumn:
    if not callable(key) and not isinstance(key, (str, int)):
        raise TypeError(f"a column key is a name, a position or a function, not {key!r}")
    if align not in _JUSTIFY:
        raise ValueError(f"align must be 'start', 'center' or 'end', not {align!r}")
    if width is not None and width <= 0 or min_width <= 0:
        raise ValueError("width and min_width must be greater than 0")
    name = title if title is not None else str(key).replace("_", " ").capitalize() if isinstance(key, str) else ""
    return TableColumn(key, name, width, min_width, align, _handler("cell", cell), sort, resizable)


def _column(item: Any) -> TableColumn:
    if isinstance(item, TableColumn):
        return item
    if isinstance(item, (tuple, list)):
        if len(item) != 2:
            raise ValueError(f"each column is a key, (key, title) or ly.table_column(...), not {item!r}")
        return table_column(item[0], item[1])
    return table_column(item)


def _order(rows: list[Any], column: TableColumn, descending: bool) -> list[Any]:
    pick = column.sort if callable(column.sort) else column.value
    keyed: list[tuple[Any, Any]] = [(pick(row), row) for row in rows]
    empty = [row for value, row in keyed if value is None]
    full = [(value.casefold() if isinstance(value, str) else value, row) for value, row in keyed if value is not None]
    try:
        full.sort(key=lambda pair: pair[0], reverse=descending)
    except TypeError:
        full.sort(key=lambda pair: str(pair[0]), reverse=descending)
    return [row for _, row in full] + empty


class TableNode(Node):
    __slots__ = ("rows", "sort", "_widths")

    rows: ListNode
    sort: Signal[Any]
    _widths: list[Signal[float | None]]

    def scroll_to_index(self, index: int) -> None:
        self.rows.scroll_to_index(index)

    @property
    def widths(self) -> list[float | None]:
        return [width.peek() for width in self._widths]


def table(rows: Reactive[Iterable[Any] | None], columns: Sequence[Any], *, key: Callable[[Any], Hashable] | None = None,
          bind: Signal[Any] | None = None, on_click: Callable[[Any], object] | None = None,
          sort: Signal[Any] | tuple[Any, bool] | None = None, row_height: float = 36,
          **props: Unpack[TableProps]) -> TableNode:
    if bind is not None and not isinstance(bind, Signal):
        raise TypeError("bind= expects a ly.state(...)")
    click = _handler("on_click", on_click)
    parts = [_column(item) for item in columns]
    if not parts:
        raise ValueError("ly.table needs at least one column")
    order: Signal[Any] = sort if isinstance(sort, Signal) else Signal(sort)
    widths: list[Signal[float | None]] = [Signal(part.width) for part in parts]
    identity = key or (lambda row: row)

    def ordered():
        found = list(read(rows) or ())
        chosen = order()
        if chosen is None:
            return found
        name, descending = chosen
        column = next((part for part in parts if part.key == name), None)
        if column is None:
            raise ValueError(f"sort= names a column that is not in the table: {name!r}")
        return _order(found, column, bool(descending))

    def sizes(index):
        width, least = widths[index], parts[index].min_width
        return {"w": lambda: "auto" if width() is None else width(), "min_w": least, "basis": lambda: 0 if width() is None else "auto",
                "grow": lambda: 1 if width() is None else 0, "shrink": 0}

    def press(part):
        now = order.peek()
        if now is None or now[0] != part.key:
            order.set((part.key, False))
        else:
            order.set(None if now[1] else (part.key, True))

    def drag(index):
        start = [0.0]

        def begin(info):
            start[0] = info[10]

        def follow(info):
            new = max(parts[index].min_width, round(start[0] + info[0] - info[2]))
            if new != widths[index].peek():
                widths[index].set(new)
                _layrs.list_forget_width(area.id)

        return {"drag_start": begin, "drag": follow}

    def heading(index, part):
        sorts = part.sort is not False

        def glyph():
            now = order()
            return "arrow-down" if now is not None and now[0] == part.key and now[1] else "arrow-up"

        def lit():
            now = order()
            return now is not None and now[0] == part.key

        hover = {"hover": {"bg": "subtle"}} if sorts else {}
        with _create("box", style=[HEAD, hover], justify=_JUSTIFY[part.align], pr=0 if part.resizable else 12,
                     on_click=(lambda: press(part)) if sorts else None, **sizes(index)) as cell:
            text(part.title, size="sm", weight="medium", color="muted", truncate=True, grow=1 if part.align == "start" else 0)
            if sorts:
                icon(glyph, size=13, color="primary", visible=lit)
            if part.resizable:
                with _create("box", w=9, h="100%", shrink=0, center=True, on_click=lambda: None, focusable=False,
                             events=drag(index)) as handle:
                    _create("box", w=1, h=16, bg="subtle")
                _layrs.set_drag(handle.id, "columns")
        _layrs.set_role(cell.id, "columnheader")

    def line(row):
        def choose():
            if bind is not None:
                bind.set(identity(row))
            if click is not None:
                click(row)

        acts = bind is not None or click is not None
        selected = {"selected": lambda: read(bind) == identity(row)} if bind is not None else {}
        with _create("box", style=LINE, h=row_height, on_click=choose if acts else None, **selected) as node:
            for index, part in enumerate(parts):
                with _create("box", direction="row", align="center", justify=_JUSTIFY[part.align], px=12, h="100%", clip=True,
                             **sizes(index)) as cell:
                    if part.cell is not None:
                        part.cell(row)
                    else:
                        value = part.value(row)
                        text("" if value is None else str(value), truncate=True)
                _layrs.set_role(cell.id, "cell")
        _layrs.set_role(node.id, "row")

    rest: Any = {**props, "style": [FRAME, props.get("style")]}
    frame = _create("box", cls=TableNode, **rest)
    _layrs.set_role(frame.id, "table")
    with frame:
        with _scroll(ScrollNode, "x", None, None, {"scrollbar": "never", "shrink": 0, "border_b": "1 subtle", "min_w": 0}) as head:
            _layrs.set_arrows(head.content, True)
            _layrs.set_style(head.content, [{"direction": "row", "shrink": 0, "min_w": "100%"}])
            _layrs.set_role(head.content, "row")
            for index, part in enumerate(parts):
                heading(index, part)
        area = list_view(ordered, row=line, key=key, estimate=row_height, axis="both", grow=1, min_h=0)
        _layrs.set_follow(head.id, area.id)
    frame.rows = area
    frame.sort = order
    frame._widths = widths
    return frame
