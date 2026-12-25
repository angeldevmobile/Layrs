from . import _layrs
from .app import _app
from .icons import is_icon
from .state import Effect, is_reactive, read
from .widgets import _as_text, _bind, _handler, handlers


class MenuItem:
    __slots__ = ("label", "on_click", "key", "disabled", "checked", "items")

    def __init__(self, label, on_click=None, key=None, disabled=False, checked=None, items=None):
        self.label = label
        self.on_click = on_click
        self.key = key
        self.disabled = disabled
        self.checked = checked
        self.items = items


def menu_item(label, on_click=None, *, key=None, disabled=False, checked=None):
    if key is not None:
        _layrs.check_key(key)
    return MenuItem(label, _handler("on_click", on_click), key, disabled, checked)


def menu(label, items, *, disabled=False):
    return MenuItem(label, disabled=disabled, items=_check(items))


def _check(items):
    items = list(items)
    for item in items:
        if item is not None and item != "-" and not isinstance(item, MenuItem):
            raise TypeError(f"un menú espera ly.menu_item(...), ly.menu(...) o '-' (separador), no {item!r}")
    return items


class _Slot:
    def __init__(self, live=True):
        self.live = live
        self.ids = []
        self.effects = []
        self.root = None

    def _drop(self):
        for effect in self.effects:
            effect.dispose()
        for node_id in self.ids:
            handlers.pop(node_id, None)
        self.ids, self.effects = [], []

    def clear(self):
        if self.root is not None:
            self.root.dispose()
            self.root = None
        self._drop()

    def show(self, items, send):
        self.clear()

        def run():
            entries = _check(read(items) or [])
            self._drop()
            send([self._entry(e) for e in entries if e is not None])

        if self.live and is_reactive(items):
            self.root = Effect(run)
        else:
            run()

    def _entry(self, item):
        if item == "-":
            return None
        node_id = _layrs.new_id()
        self.ids.append(node_id)

        def value(source, field, convert):
            if not self.live:
                return convert(read(source))
            return convert(_bind(source, lambda v: _layrs.menu_update(node_id, **{field: convert(v)}), self.effects))

        label = value(item.label, "label", _as_text)
        enabled = value(item.disabled, "enabled", lambda v: not v)
        checked = None if item.checked is None else value(item.checked, "checked", bool)
        if item.on_click is not None:
            handlers[node_id] = {"click": item.on_click}
        children = None if item.items is None else [self._entry(e) for e in item.items if e is not None]
        return node_id, label, item.key, enabled, checked, children


_bar = _Slot()
_popup = _Slot(live=False)
_tray_menu = _Slot()
_tray = {"id": None, "effects": []}
_notices = []
_NOTICES_KEPT = 50


def menu_bar(items):
    if items is None:
        _bar.clear()
        _layrs.menu_bar(None)
        return
    _bar.show(items, _layrs.menu_bar)


def open_context(items):
    def send(entries):
        if entries:
            _layrs.popup_menu(entries)

    _popup.show(items, send)


def _icon(value):
    value = str(value)
    if not is_icon(value) and not value.lower().endswith(".png"):
        raise ValueError(f"icon={value!r}: usa un icono de Lucide (como en ly.icon) o la ruta de un .png")
    return value


def tray(icon, *, tooltip=None, menu=None, on_click=None, color="primary", close_to_tray=False):
    on_click = _handler("on_click", on_click) or show_window
    _tray_menu.clear()
    for effect in _tray["effects"]:
        effect.dispose()
    handlers.pop(_tray["id"], None)
    _tray.update(id=None, effects=[])
    if icon is None:
        _layrs.window("remove_tray")
        return
    effects = []
    current = {}

    def repaint(field, value):
        current[field] = value
        _layrs.tray_icon(_icon(current["icon"]), current["color"])

    current["icon"] = _bind(icon, lambda v: repaint("icon", v), effects)
    current["color"] = _bind(color, lambda v: repaint("color", v), effects)
    text = _app["title"] if tooltip is None else _bind(tooltip, lambda v: _layrs.tray_tooltip(_as_text(v)), effects)
    node_id = _layrs.new_id()
    _tray.update(id=node_id, effects=effects)
    _layrs.tray(node_id, _icon(current["icon"]), current["color"], _as_text(text), bool(close_to_tray))
    handlers[node_id] = {"click": on_click}
    if menu is not None:
        _tray_menu.show(menu, _layrs.tray_menu)


def notify(title, body="", *, on_click=None):
    on_click = _handler("on_click", on_click) or show_window
    node_id = _layrs.new_id()
    handlers[node_id] = {"click": on_click}
    _notices.append(node_id)
    if len(_notices) > _NOTICES_KEPT:
        handlers.pop(_notices.pop(0), None)
    _layrs.notify(node_id, _as_text(title), _as_text(body))


def show_window():
    _layrs.window("show")


def hide_window():
    _layrs.window("hide")


def quit():
    _layrs.window("quit")
