import signal
import threading
import traceback

from . import _layrs
from .widgets import handlers

_app = {"main": None, "title": "Layrs", "size": (800, 600), "reply_wait": 32}


def app(title="Layrs", size=(800, 600), reply_wait=32):
    def register(main):
        _app.update(main=main, title=title, size=size, reply_wait=reply_wait)
        return main

    return register


WITH_PAYLOAD = {"change", "scroll", "range"}
LATEST_ONLY = {"scroll", "range"}


def _batch(first):
    batch = [first]
    while (event := _layrs.next_event(0)) is not None:
        batch.append(event)
    latest = {(e[0], e[1]): i for i, e in enumerate(batch) if e[0] in LATEST_ONLY}
    return [e for i, e in enumerate(batch) if e[0] not in LATEST_ONLY or latest[(e[0], e[1])] == i]


def _dispatch():
    while True:
        first = _layrs.next_event(0.5)
        if first is None:
            continue
        for kind, node_id, payload in _batch(first):
            if kind == "closed":
                _layrs.flush()
                return
            handler = handlers.get(node_id, {}).get(kind)
            if handler is None:
                continue
            try:
                handler(payload) if kind in WITH_PAYLOAD else handler()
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
        _layrs.run(title or _app["title"], float(width), float(height), _app["reply_wait"] / 1000)
    finally:
        signal.signal(signal.SIGINT, previous)
        dispatcher.join(timeout=2)
