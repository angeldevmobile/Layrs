from __future__ import annotations

import unicodedata
from collections.abc import Callable, Iterable
from typing import TYPE_CHECKING, Any

from . import _layrs
from .controls import _entries, _own
from .icons import icon
from .lists import list_view
from .popover import popover
from .state import Effect, Signal, is_reactive, read, untracked
from .style import Style
from .widgets import Node, _create, input, text

if TYPE_CHECKING:
    from typing_extensions import Unpack

    from ._types import ControlProps, Reactive

FIELD = Style(direction="row", align="center", gap=8, bg="surface", border="1 subtle", radius="theme", px=10, h=36,
              shrink=0, transition="theme", hover={"border": "1 muted"}, disabled={"opacity": 0.5})
OPTION = Style(direction="row", align="center", gap=8, px=8, radius=6, hover={"bg": "subtle"})
ROW = 32
ROWS = 8
SEARCH_FROM = 8
SILENT = {"opacity": 1}


def _plain(value: str) -> str:
    split = unicodedata.normalize("NFD", value.casefold())
    return "".join(c for c in split if not unicodedata.combining(c))


def _opener(kind: str, props: Any, build: Callable[[Signal[bool]], None], face: Callable[[], None], glyph: str) -> Node:
    opened = Signal(False)
    held: list[Node] = []
    style = props.pop("style", None)
    node = _create("box", style=[FIELD, style], on_click=lambda: opened.set(not opened.peek()),
                   events={"key": lambda name: opened.set(True)}, **props)
    _layrs.set_role(node.id, "combobox")
    _layrs.set_keys(node.id, ["Down", "Up"])
    with node:
        face()
        icon(glyph, size=16, color="muted")

    def show():
        on = opened()
        _layrs.set_expanded(node.id, on)
        while held:
            held.pop().remove()
        if on:
            Node.__enter__(node)
            try:
                untracked(build, opened)
                held.append(list(node._owned.values())[-1])
            finally:
                Node.__exit__(node)

    node._effects.append(Effect(show))
    return node


def select(options: Reactive[Iterable[Any] | None], *, value: Reactive[Any] = None, bind: Signal[Any] | None = None,
           placeholder: Reactive[str] = "", search: bool | None = None, search_placeholder: str | None = None,
           on_change: Callable[[Any], object] | None = None, **props: Unpack[ControlProps]) -> Node:
    source, change = _own(value, bind, on_change)
    entries: Signal[list[tuple[Any, str]]] = Signal([])
    if not is_reactive(options):
        entries.set(_entries(options))

    def chosen():
        current = read(source)
        return next((label for option, label in entries() if option == current), None)

    def face():
        text(lambda: chosen() or read(placeholder), grow=1, truncate=True,
             color=lambda: "muted" if chosen() is None else "text")

    def build(opened):
        found = entries.peek()
        searching = len(found) >= SEARCH_FROM if search is None else search
        query = Signal("")
        shown: Signal[list[tuple[Any, str]]] = Signal(found)
        current = untracked(read, source)
        cursor = Signal(next((i for i, (option, _) in enumerate(found) if option == current), 0))
        rows: dict[int, int] = {}
        top = [0.0]

        def pick(option):
            opened.set(False)
            change(option)

        def scroll():
            y = cursor.peek() * ROW
            if y < top[0]:
                area.scroll_to(y)
            elif y + ROW > top[0] + ROWS * ROW:
                area.scroll_to(y + ROW - ROWS * ROW)

        def point():
            _layrs.set_current(holder.id, rows.get(cursor()))

        def key(name):
            last = len(shown.peek()) - 1
            if last < 0:
                return
            if name in ("Enter", "Space"):
                pick(shown.peek()[min(cursor.peek(), last)][0])
                return
            at = cursor.peek()
            to = {"Down": at + 1 if at < last else 0, "Up": at - 1 if at > 0 else last, "PageDown": min(at + ROWS, last),
                  "PageUp": max(at - ROWS, 0), "Home": 0, "End": last}[name]
            cursor.set(to)
            scroll()

        def option_row(entry, index):
            option, label = entry
            on = option == current
            with _create("box", style=OPTION, h=ROW, on_click=lambda: pick(option), focusable=False,
                         bg=lambda: "subtle" if cursor() == index else "transparent") as line:
                text(label, grow=1, truncate=True)
                if on:
                    icon("check", size=15, color="primary")
            _layrs.set_role(line.id, "option")
            _layrs.set_active(line.id, on)
            rows[index] = line.id
            if cursor.peek() == index:
                _layrs.set_current(holder.id, line.id)

        def seek(typed):
            wanted = _plain(typed)
            shown.set([e for e in entries.peek() if wanted in _plain(e[1])])
            cursor.set(0)
            area.scroll_to("start")

        spanish = _layrs.spanish()
        with popover(opened, match_width=True, on_close=lambda: opened.set(False), p=4, gap=4, max_w=480) as panel:
            handlers_of(panel)["key"] = key
            if searching:
                hint = search_placeholder or ("Buscar" if spanish else "Search")
                holder = input(bind=query, placeholder=hint, on_change=seek, h=32, shrink=0)
                body = _create("box", direction="column")
            else:
                holder = body = _create("box", direction="column", on_click=lambda: None, style={"focus_visible": SILENT})
            with body:
                area = list_view(shown, row=option_row, estimate=ROW, key=lambda e: e[1],
                                 h=lambda: min(len(shown()), ROWS) * ROW, on_scroll=lambda info: top.__setitem__(0, info.y))
                text("Sin resultados" if spanish else "No results", color="muted", size="sm", p=8,
                     visible=lambda: not shown())
            _layrs.set_role(area.id, "listbox")
        own = ["Up", "Down", "PageUp", "PageDown", "Enter"]
        _layrs.set_keys(panel.id, own if searching else own + ["Home", "End", "Space"])
        panel._effects.append(Effect(point))
        scroll()

    node = _opener("select", props, build, face, "chevron-down")
    if is_reactive(options):
        node._effects.append(Effect(lambda: entries.set(_entries(read(options)))))
    return node


def handlers_of(node: Node) -> dict[str, Any]:
    from .widgets import handlers
    return handlers.setdefault(node.id, {})
