from __future__ import annotations

import calendar
from collections.abc import Callable
from datetime import date, datetime, timedelta
from typing import TYPE_CHECKING, Any, Literal

from . import _layrs
from .controls import _own
from .icons import icon
from .popover import popover
from .select import SILENT, _opener, handlers_of
from .state import Effect, Signal, read, untracked
from .style import Style
from .switch import dynamic
from .widgets import _create, text

if TYPE_CHECKING:
    from typing_extensions import Unpack

    from ._types import ControlProps, Reactive
    from .widgets import Node

NAMES = {
    "en": (("January", "February", "March", "April", "May", "June", "July", "August", "September", "October",
            "November", "December"), ("Mo", "Tu", "We", "Th", "Fr", "Sa", "Su")),
    "es": (("enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre",
            "noviembre", "diciembre"), ("lu", "ma", "mi", "ju", "vi", "sá", "do")),
}
DAY = Style(h=32, radius=6, center=True, transition="theme", hover={"bg": "subtle"}, active={"bg": "primary"},
            disabled={"opacity": 0.35})
ARROW = Style(w=28, h=28, radius=6, center=True, shrink=0, hover={"bg": "subtle"})
KEYS = ["Left", "Right", "Up", "Down", "Home", "End", "PageUp", "PageDown", "Shift+PageUp", "Shift+PageDown", "Enter", "Space"]


def _day(value: Any) -> date | None:
    if value is None:
        return None
    if isinstance(value, datetime):
        return value.date()
    if isinstance(value, date):
        return value
    raise TypeError(f"ly.date_picker works with datetime.date values, not {value!r}")


def _months(day: date, count: int) -> date:
    at = day.year * 12 + day.month - 1 + count
    at = min(max(at, 12), 9999 * 12 + 11)
    year, month = divmod(at, 12)
    return date(year, month + 1, min(day.day, calendar.monthrange(year, month + 1)[1]))


def _shift(day: date, days: int) -> date:
    try:
        return day + timedelta(days=days)
    except OverflowError:
        return day


def date_picker(*, value: Reactive[date | None] = None, bind: Signal[Any] | None = None,
                on_change: Callable[[date], object] | None = None, min: date | None = None, max: date | None = None,
                placeholder: Reactive[str] | None = None, format: str | None = None,
                week_start: Literal["monday", "sunday"] = "monday", **props: Unpack[ControlProps]) -> Node:
    low, high = _day(min) or date.min, _day(max) or date.max
    if low > high:
        raise ValueError(f"min must not be after max, not {low} and {high}")
    if week_start not in ("monday", "sunday"):
        raise ValueError(f"week_start must be 'monday' or 'sunday', not {week_start!r}")
    source, change = _own(value, bind, on_change)
    spanish = _layrs.spanish()
    months, weekdays = NAMES["es" if spanish else "en"]
    pattern = format or ("%d/%m/%Y" if spanish else "%Y-%m-%d")
    hint = placeholder if placeholder is not None else "Elige una fecha" if spanish else "Pick a date"
    sunday = week_start == "sunday"

    def clamp(day):
        return sorted((low, day, high))[1]

    def face():
        def shown():
            day = _day(read(source))
            return read(hint) if day is None else day.strftime(pattern)

        text(shown, grow=1, truncate=True, color=lambda: "muted" if read(source) is None else "text")

    def build(opened):
        today = date.today()
        chosen = _day(untracked(read, source))
        cursor = Signal(clamp(chosen or today))
        month = Signal(cursor.peek().replace(day=1))
        cells: dict[date, int] = {}

        def pick(day):
            opened.set(False)
            change(day)

        def go(day):
            cursor.set(clamp(day))
            month.set(cursor.peek().replace(day=1))

        def key(name):
            day = cursor.peek()
            column = (day.weekday() + sunday) % 7
            moves = {"Left": -1, "Right": 1, "Up": -7, "Down": 7, "Home": -column, "End": 6 - column}
            leaps = {"PageUp": -1, "PageDown": 1, "Shift+PageUp": -12, "Shift+PageDown": 12}
            if name in moves:
                go(_shift(day, moves[name]))
            elif name in leaps:
                go(_months(day, leaps[name]))
            else:
                pick(day)

        def arrow(glyph, count, label):
            with _create("box", style=ARROW, on_click=lambda: go(_months(cursor.peek(), count)), alt=label, focusable=False):
                icon(glyph, size=16, color="muted")

        def days():
            cells.clear()
            first = month()
            lead = (first.weekday() + sunday) % 7
            count = calendar.monthrange(first.year, first.month)[1]
            with _create("box", display="grid", cols=7, gap=2):
                for i in range(7):
                    text(weekdays[(i - sunday) % 7], size="xs", color="muted", text_align="center", py=4)
                for _ in range(lead):
                    _create("box")
                for number in range(1, count + 1):
                    cell(first.replace(day=number))

        def cell(day):
            on = day == chosen
            with _create("box", style=DAY, on_click=lambda: pick(day), focusable=False, selected=on,
                         disabled=not low <= day <= high, alt=f"{day.day} {months[day.month - 1]} {day.year}",
                         ring=lambda: "2 primary" if cursor() == day else "0 primary") as node:
                text(str(day.day), size="sm", weight="bold" if day == today else "normal",
                     color="on-primary" if on else "primary" if day == today else "text")
            _layrs.set_role(node.id, "option")
            cells[day] = node.id

        with popover(opened, on_close=lambda: opened.set(False), p=10, w=272) as panel:
            handlers_of(panel)["key"] = key
            with _create("box", direction="column", gap=6, on_click=lambda: None, style={"focus_visible": SILENT}) as holder:
                with _create("box", direction="row", align="center"):
                    arrow("chevrons-left", -12, "Año anterior" if spanish else "Previous year")
                    arrow("chevron-left", -1, "Mes anterior" if spanish else "Previous month")
                    text(lambda: f"{months[month().month - 1]} {month().year}".capitalize(), grow=1, weight="medium",
                         text_align="center", live=True)
                    arrow("chevron-right", 1, "Mes siguiente" if spanish else "Next month")
                    arrow("chevrons-right", 12, "Año siguiente" if spanish else "Next year")
                dynamic(days)
            _layrs.set_role(holder.id, "listbox")
        _layrs.set_keys(panel.id, KEYS)

        def point():
            month()
            _layrs.set_current(holder.id, cells.get(cursor()))

        panel._effects.append(Effect(point))

    return _opener("date", props, build, face, "calendar")
