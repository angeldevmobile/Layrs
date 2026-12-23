import difflib

from . import _layrs
from .state import is_reactive, read
from .widgets import _create

_names = None


def names():
    global _names
    if _names is None:
        _names = frozenset(_layrs.icon_names())
    return _names


def is_icon(name):
    return isinstance(name, str) and name in names()


def _check(name):
    name = str(name)
    if name not in names():
        close = difflib.get_close_matches(name, names(), n=3)
        hint = f"; ¿quisiste decir {', '.join(repr(c) for c in close)}?" if close else ""
        raise ValueError(f"icono desconocido {name!r}{hint}")
    return name


def icon(name, *, size=None, stroke=None, **props):
    if size is not None:
        props.setdefault("w", size)
        props.setdefault("h", size)
    if stroke is not None:
        props["stroke"] = stroke
    props.setdefault("shrink", 0)
    content = (lambda: _check(read(name))) if is_reactive(name) else _check(name)
    return _create("icon", content=content, **props)


icon.names = lambda: sorted(names())
icon.license = _layrs.icon_license
