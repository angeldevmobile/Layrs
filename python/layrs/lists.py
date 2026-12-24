import inspect
import math

from . import _layrs
from .state import Effect, is_reactive, read, untracked
from .widgets import Node, ScrollInfo, _create, _handler, _offset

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

    def scroll_to(self, y):
        _layrs.scroll_to(self.id, None, _offset(y))
        _layrs.flush()

    def scroll_to_index(self, index):
        _layrs.list_scroll_to_index(self.id, max(0, int(index)))
        _layrs.flush()

    @property
    def visible(self):
        return sorted(self._rows.built)


class _Rows:
    def __init__(self, area, row, key, with_index):
        self.area = area
        self.row = row
        self.key = key
        self.with_index = with_index
        self.items = []
        self.built = {}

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
        raise TypeError("key= debe ser una función que reciba un elemento y devuelva su clave")
    return lambda item, index: key(item)


def list_view(items, row, *, key=None, gap=0, estimate=None, overscan=200, axis="y", on_scroll=None, style=None,
              **props):
    if not callable(row):
        raise TypeError("row= debe ser una función que construya una fila")
    if estimate is not None and estimate <= 0:
        raise ValueError("estimate debe ser mayor que 0")
    if gap < 0 or overscan < 0:
        raise ValueError("gap y overscan no pueden ser negativos")
    if axis not in ("y", "both"):
        raise ValueError(f"axis de ly.list debe ser 'y' o 'both', no {axis!r}")
    on_scroll = _handler("on_scroll", on_scroll)
    rows = None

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
