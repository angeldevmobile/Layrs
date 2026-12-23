import signal
import threading
import traceback

from . import _layrs
from .widgets import handlers

_app = {"main": None, "title": "Layrs", "size": (800, 600)}


def app(title="Layrs", size=(800, 600)):
    def register(main):
        _app.update(main=main, title=title, size=size)
        return main

    return register


def _dispatch():
    while True:
        event = _layrs.next_event(0.5)
        if event is None:
            continue
        kind, node_id, payload = event
        if kind == "closed":
            return
        handler = handlers.get(node_id, {}).get(kind)
        if handler is None:
            continue
        try:
            handler(payload) if kind == "change" else handler()
        except Exception:
            traceback.print_exc()
        _layrs.flush()


def run(main=None, *, title=None, size=None):
    main = main or _app["main"]
    if main is None:
        raise RuntimeError("define la interfaz con @ly.app(...) o pásala a ly.run(main)")
    width, height = size or _app["size"]
    main()
    _layrs.flush()

    dispatcher = threading.Thread(target=_dispatch, name="layrs-dispatch", daemon=True)
    dispatcher.start()
    previous = signal.signal(signal.SIGINT, signal.SIG_DFL)
    try:
        _layrs.run(title or _app["title"], float(width), float(height))
    finally:
        signal.signal(signal.SIGINT, previous)
        dispatcher.join(timeout=2)
