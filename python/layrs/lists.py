import inspect

from . import _layrs
from .state import Effect, is_reactive, read, untracked
from .widgets import ScrollNode, _create, _handler, _scroll

INITIAL_VIEWPORT = 1200.0


def _takes_index(fn):
    try:
        params = inspect.signature(fn).parameters.values()
    except (TypeError, ValueError):
        return False
    positional = [p for p in params if p.kind in (p.POSITIONAL_ONLY, p.POSITIONAL_OR_KEYWORD)]
    return len(positional) >= 2 or any(p.kind == p.VAR_POSITIONAL for p in params)


class ListNode(ScrollNode):
    __slots__ = ("row_height", "_list")

    def scroll_to_index(self, index):
        self.scroll_to(y=max(0, index) * self.row_height)

    @property
    def visible(self):
        return sorted(self._list.rendered)


class _Window:
    def __init__(self, area, row, row_height, overscan, with_index):
        self.area = area
        self.row = row
        self.row_height = row_height
        self.overscan = overscan
        self.with_index = with_index
        self.items = []
        self.rendered = {}
        self.view = (0.0, INITIAL_VIEWPORT)
        self.spacers = []
        self.heights = [None, None]

    def set_spacer(self, which, height):
        if self.heights[which] != height:
            self.heights[which] = height
            _layrs.set_style(self.spacers[which].id, [{"h": height, "shrink": 0}])

    def clear(self):
        for node in self.rendered.values():
            node.remove()
        self.rendered.clear()

    def refresh(self):
        rh, n = self.row_height, len(self.items)
        y, h = self.view
        start = min(n, max(0, int(y // rh) - self.overscan))
        end = max(start, min(n, int((y + h) // rh) + 1 + self.overscan))
        for i in [i for i in self.rendered if not start <= i < end]:
            self.rendered.pop(i).remove()
        self.set_spacer(0, start * rh)
        self.set_spacer(1, (n - end) * rh)
        with self.area:
            for i in range(start, end):
                if i in self.rendered:
                    continue
                at = 1 + sum(1 for j in self.rendered if j < i)
                wrapper = _create("box", index=at, h=rh, shrink=0, direction="column")
                self.rendered[i] = wrapper
                with wrapper:
                    item = self.items[i]
                    untracked(self.row, item, i) if self.with_index else untracked(self.row, item)


def list_view(items, row, *, row_height=40, overscan=4, on_scroll=None, style=None, **props):
    if not callable(row):
        raise TypeError("row= debe ser una función que construya una fila")
    if row_height <= 0:
        raise ValueError("row_height debe ser mayor que 0")
    if "gap" in props or "gap_y" in props:
        raise ValueError("ly.list no admite gap: las filas miden row_height exacto, deja el espacio dentro de cada fila")
    on_scroll = _handler("on_scroll", on_scroll)
    window = None

    def moved(info):
        window.view = (info.y, info.height)
        window.refresh()
        if on_scroll is not None:
            on_scroll(info)

    area = _scroll(ListNode, "y", style, moved, props)
    area.row_height = row_height
    _layrs.watch_scroll(area.id)
    window = _Window(area, row, row_height, overscan, _takes_index(row))
    area._list = window
    with area:
        top = _create("box", h=0, shrink=0)
        bottom = _create("box", h=0, shrink=0)
    window.spacers = [top, bottom]

    def load(value):
        window.items = [] if value is None else list(value)
        window.clear()
        window.refresh()

    if is_reactive(items):
        area._effects.append(Effect(lambda: untracked(load, read(items))))
    else:
        load(items)
    return area
