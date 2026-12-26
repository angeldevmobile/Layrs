from __future__ import annotations

import asyncio
import inspect
import os
import signal
import threading
import traceback
from collections.abc import Callable
from typing import TYPE_CHECKING, Any, TypeVar

from . import _layrs
from .state import _ui_thread
from .widgets import handlers

if TYPE_CHECKING:
    from typing_extensions import TypeVarTuple, Unpack

    from ._types import Render

    Ts = TypeVarTuple("Ts")

F = TypeVar("F", bound=Callable[[], object])

_app: dict[str, Any] = {"main": None, "title": "Layrs", "size": (800, 600), "reply_wait": 32, "render": "auto", "icon": None}
_RENDERS = ("auto", "cpu", "gpu")
_on_start: list[Callable[[], object]] = []
_loop: list[asyncio.AbstractEventLoop | None] = [None]
_early: list[tuple[Any, tuple[Any, ...]]] = []
_finished = [False]
_live: dict[str, Any] = {"run": None, "task": None}
_attach_lock = threading.Lock()


def app(title: str = "Layrs", size: tuple[float, float] = (800, 600), reply_wait: float = 32,
        render: Render = "auto", icon: str | os.PathLike[str] | None = None) -> Callable[[F], F]:
    if render not in _RENDERS:
        raise ValueError(f"render={render!r} is not valid: use 'auto', 'cpu' or 'gpu'")
    if icon is not None:
        icon = os.fspath(icon)
        if not icon.lower().endswith(".png"):
            raise ValueError(f"icon={icon!r}: use the path of a .png")
        if not os.path.isfile(icon):
            raise FileNotFoundError(f"icon={icon!r}: there is no such file")

    def register(main: F) -> F:
        _app.update(main=main, title=title, size=size, reply_wait=reply_wait, render=render, icon=icon)
        return main

    return register


def on_start(fn: F) -> F:
    if not callable(fn):
        raise TypeError("@ly.on_start decorates a function")
    _on_start.append(fn)
    return fn


def call_soon(fn: Callable[[Unpack[Ts]], object], *args: Unpack[Ts]) -> None:
    if not callable(fn):
        raise TypeError("ly.call_soon expects a function and its arguments")
    with _attach_lock:
        loop = _loop[0]
        if loop is None:
            if not _finished[0]:
                _early.append((fn, args))
            return
    try:
        loop.call_soon_threadsafe(_call_and_flush, fn, args)
    except RuntimeError:
        pass


def _call_and_flush(fn, args):
    _call(fn, *args)
    _flush_pending()


def _attach(loop):
    with _attach_lock:
        _loop[0] = loop
        _ui_thread[0] = threading.get_ident()
        early = _early[:]
        _early.clear()
    for fn, args in early:
        _call(fn, *args)


def _detach():
    with _attach_lock:
        _loop[0] = None
        _ui_thread[0] = None


WITH_PAYLOAD = {"change", "scroll", "range", "image_error", "drag_start", "drag", "drag_end", "key", "adjust",
                "link", "size", "hover", "drop", "files"}
LATEST_ONLY = {"scroll", "range", "drag", "size", "hover"}


def _flush_pending():
    if _layrs.has_pending():
        _layrs.flush()


class _Flushing:
    __slots__ = ("coro",)

    def __init__(self, coro):
        self.coro = coro

    def __await__(self):
        value, error = None, None
        while True:
            try:
                step = self.coro.throw(error) if error is not None else self.coro.send(value)
            except StopIteration as done:
                _flush_pending()
                return done.value
            except BaseException:
                _flush_pending()
                raise
            _flush_pending()
            try:
                value, error = (yield step), None
            except BaseException as e:
                value, error = None, e


async def _flushing(coro):
    return await _Flushing(coro)


def _task_factory(loop, coro, **kwargs):
    task = asyncio.Task(_flushing(coro), loop=loop, **kwargs)
    task.add_done_callback(_report)
    return task


def _report(task):
    if not task.cancelled() and task.exception() is not None:
        traceback.print_exception(task.exception())


def _call(fn, *args):
    try:
        result = fn(*args)
    except Exception:
        traceback.print_exc()
        return
    if inspect.isawaitable(result):
        asyncio.ensure_future(result)


def _batch(first):
    batch = [first]
    while (event := _layrs.next_event(0)) is not None:
        batch.append(event)
    latest = {(e[0], e[1]): i for i, e in enumerate(batch) if e[0] in LATEST_ONLY}
    return [e for i, e in enumerate(batch) if e[0] not in LATEST_ONLY or latest[(e[0], e[1])] == i]


def _handle(batch, closed):
    for kind, node_id, payload in batch:
        if kind == "closed":
            closed.set()
            break
        handler = handlers.get(node_id, {}).get(kind)
        if handler is not None:
            _call(handler, payload) if kind in WITH_PAYLOAD else _call(handler)
    _layrs.flush()


def _read_events(loop, closed):
    while True:
        first = _layrs.next_event(0.5)
        if loop.is_closed():
            return
        if first is None:
            continue
        batch = _batch(first)
        loop.call_soon_threadsafe(_handle, batch, closed)
        if any(kind == "closed" for kind, _, _ in batch):
            return


async def _serve():
    loop = asyncio.get_running_loop()
    loop.set_task_factory(_task_factory)
    _live["task"] = asyncio.current_task()
    closed = asyncio.Event()
    _attach(loop)
    for fn in _on_start:
        _call(fn)
    _layrs.flush()
    reader = threading.Thread(target=_read_events, args=(loop, closed), name="layrs-events", daemon=True)
    reader.start()
    await closed.wait()
    tasks = [t for t in asyncio.all_tasks() if t is not asyncio.current_task()]
    for task in tasks:
        task.cancel()
    if tasks:
        await asyncio.wait(tasks, timeout=1)
    _layrs.flush()


def _dispatch():
    try:
        asyncio.run(_serve())
    finally:
        _detach()
        _finished[0] = True


def run(main: Callable[[], object] | None = None, *, title: str | None = None,
        size: tuple[float, float] | None = None) -> None:
    if _live["run"] is not None:
        _live["run"](main, title, size)
        return
    main = main or _app["main"]
    if main is None:
        raise RuntimeError("define the interface with @ly.app(...) or pass it to ly.run(main)")
    _start(main, lambda: (title, size))


def _start(main, options):
    main()
    title, size = options()
    width, height = size or _app["size"]
    _layrs.flush()

    dispatcher = threading.Thread(target=_dispatch, name="layrs-dispatch", daemon=True)
    dispatcher.start()
    previous = signal.signal(signal.SIGINT, signal.SIG_DFL)
    try:
        _layrs.run(title or _app["title"], float(width), float(height), _app["reply_wait"] / 1000, _app["render"], _app["icon"])
    finally:
        signal.signal(signal.SIGINT, previous)
        dispatcher.join(timeout=2)
