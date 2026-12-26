from __future__ import annotations

import asyncio
import importlib
import linecache
import os
import sys
import sysconfig
import threading
import time
import traceback
import types
import weakref
from datetime import date, datetime, timedelta
from datetime import time as dtime
from decimal import Decimal
from fractions import Fraction
from importlib import import_module
from pathlib import Path, PurePath
from typing import Any
from uuid import UUID

from . import _layrs, menus, widgets
from .dialog import dialog
from .state import Signal, _made, state
from .widgets import button, column, row, scroll, text

app = import_module("layrs.app")

HERE = Path(__file__).resolve().parent
POLL = 0.25
_SKIP = {"site-packages", "dist-packages", "node_modules", "__pycache__"}
_LIBRARY = Path(sysconfig.get_paths()["stdlib"]).resolve()


class Project:
    def __init__(self, script: Path) -> None:
        self.script = script
        self.root = script.parent
        self.watched: dict[Path, int] = {}
        self.main: Any = None
        self.options: tuple[Any, Any] = (None, None)
        self.signals: dict[Any, tuple[Any, weakref.ref[Signal[Any]]]] = {}
        self.kept: dict[Any, tuple[Any, Any]] = {}
        self.counts: dict[Any, int] = {}
        self.notice: Any = None

    def owns(self, file: object) -> bool:
        if not isinstance(file, str):
            return False
        path = Path(file).resolve()
        if path.suffix != ".py" or not path.is_relative_to(self.root) or path.is_relative_to(HERE):
            return False
        return not path.is_relative_to(_LIBRARY) and not _SKIP & set(path.relative_to(self.root).parts)

    def modules(self) -> dict[str, types.ModuleType]:
        found = {name: m for name, m in list(sys.modules.items()) if isinstance(m, types.ModuleType)}
        return {name: m for name, m in found.items() if name != "__main__" and self.owns(getattr(m, "__file__", None))}

    def watch(self, *extra: Any) -> None:
        files = [self.script, *(Path(str(m.__file__)).resolve() for m in self.modules().values())]
        files += [Path(f).resolve() for f in extra if self.owns(f)]
        for path in files:
            self.watched.setdefault(path, _stamp(path))

    def changed(self) -> list[Path]:
        return [path for path, stamp in self.watched.items() if _stamp(path) != stamp]

    def made(self, signal: Signal[Any]) -> None:
        frame: Any = sys._getframe(1)
        while frame is not None and Path(frame.f_code.co_filename).parent == HERE:
            frame = frame.f_back
        if frame is None or not self.owns(frame.f_code.co_filename):
            return
        file, line = frame.f_code.co_filename, frame.f_lineno
        place = (file, frame.f_code.co_name, linecache.getline(file, line).strip())
        nth = self.counts[place] = self.counts.get(place, -1) + 1
        key = (*place, nth)
        first = signal._value
        kept = self.kept.get(key)
        if kept is not None and _same(kept[0], first):
            signal._value = kept[1]
        self.signals[key] = (first, weakref.ref(signal))

    def remember(self) -> None:
        for key, (first, ref) in self.signals.items():
            signal = ref()
            if signal is not None and _plain(first) and _plain(signal._value):
                self.kept[key] = (first, signal._value)
        self.signals.clear()
        self.counts.clear()

    def load(self) -> None:
        self.main, self.options = None, (None, None)
        source = self.script.read_bytes()
        code = compile(source, str(self.script), "exec")
        module = types.ModuleType("__main__")
        module.__file__ = str(self.script)
        module.__dict__["__builtins__"] = __builtins__
        sys.modules["__main__"] = module

        def run(main=None, title=None, size=None):
            self.main, self.options = main, (title, size)

        app._live["run"] = run
        try:
            exec(code, module.__dict__)
        except SystemExit:
            pass
        finally:
            app._live["run"] = None
            self.watch()
        self.main = self.main or app._app["main"]
        if self.main is None:
            raise RuntimeError("the file does not define an app: use @ly.app(...) and ly.run()")

    def build(self) -> None:
        _made[0] = self.made
        try:
            self.load()
            self.main()
            self.kept.clear()
        except Exception as error:
            traceback.print_exc()
            self.watch(*_files(error))
            _clear_nodes()
            _error_screen(error)
        finally:
            _made[0] = None

    def title(self) -> str:
        return self.options[0] or app._app["title"]

    def reload(self) -> None:
        files = self.changed()
        self.watched.update({path: _stamp(path) for path in files})
        linecache.checkcache()
        for path in files:
            try:
                if path.exists():
                    compile(path.read_bytes(), str(path), "exec")
            except (SyntaxError, ValueError) as error:
                traceback.print_exception(type(error), error, None)
                self.show(error)
                _layrs.flush()
                return
        started = time.perf_counter()
        self.remember()
        _clear()
        self.notice = None
        for name in self.modules():
            del sys.modules[name]
        importlib.invalidate_caches()
        self.build()
        _layrs.title_window(0, self.title())
        for fn in app._on_start:
            app._call(fn)
        _layrs.flush()
        names = ", ".join(path.name for path in files)
        print(f"layrs: {names} reloaded in {(time.perf_counter() - started) * 1000:.0f} ms", flush=True)

    def show(self, error: BaseException) -> None:
        if self.notice is not None:
            self.notice.remove()
        shown = state(True)
        self.notice = dialog(shown, w=640)
        with self.notice:
            _describe(error)
            with row(justify="end"):
                button("Close", lambda: shown.set(False))


_PLAIN = {bool, int, float, complex, str, bytes, range, date, datetime, dtime, timedelta, Decimal, Fraction, UUID}


def _stamp(path: Path) -> int:
    try:
        return path.stat().st_mtime_ns
    except OSError:
        return 0


def _same(a: Any, b: Any) -> bool:
    try:
        return type(a) is type(b) and bool(a == b)
    except Exception:
        return False


def _plain(value: Any, depth: int = 0) -> bool:
    if isinstance(value, dict):
        return depth < 8 and all(_plain(k, depth + 1) and _plain(v, depth + 1) for k, v in value.items())
    if isinstance(value, (list, tuple, set, frozenset)):
        return depth < 8 and all(_plain(v, depth + 1) for v in value)
    return value is None or type(value) in _PLAIN or isinstance(value, PurePath)


def _files(error: BaseException) -> list[str]:
    files = [frame.filename for frame in traceback.extract_tb(error.__traceback__)]
    return [*files, *([error.filename] if isinstance(error, SyntaxError) and error.filename else [])]


def _describe(error: BaseException) -> None:
    lines = traceback.format_exception(type(error), error, error.__traceback__)
    text(lines[-1].strip(), size="lg", weight="bold", selectable=True)
    with scroll(max_h=360, bg="subtle/50", radius=8, p=12):
        text("".join(lines).strip(), mono=True, size="sm", selectable=True)
    text("Save the file again to reload.", color="muted", size="sm")


def _error_screen(error: BaseException) -> None:
    with column(p=24, gap=12, w="100%", h="100%"):
        _describe(error)


def _clear_nodes() -> None:
    widgets._stack.clear()
    widgets._owners.clear()
    for node in list(widgets._roots.values()):
        node.remove()


def _clear() -> None:
    main = app._live["task"]
    for task in asyncio.all_tasks():
        if task not in (main, asyncio.current_task()):
            task.cancel()
    if menus._bar.ids:
        menus.menu_bar(None)
    if menus._tray["id"] is not None:
        menus.tray(None)
    _clear_nodes()
    app._on_start.clear()
    app._app.update(main=None, title="Layrs")
    _layrs.reset_theme()


def _watch(project: Project) -> None:
    while not app._finished[0]:
        time.sleep(POLL)
        files = [path for path in project.changed() if _stamp(path)]
        if not files:
            continue
        stamps = {path: _stamp(path) for path in files}
        time.sleep(0.05)
        if any(_stamp(path) != stamp for path, stamp in stamps.items()):
            continue
        done = threading.Event()

        def reload():
            try:
                project.reload()
            except Exception:
                traceback.print_exc()
            finally:
                done.set()

        app.call_soon(reload)
        done.wait(30)


def main() -> None:
    arguments = sys.argv[1:]
    if not arguments or arguments[0] in ("-h", "--help"):
        print("Usage: python -m layrs app.py [arguments]\n\nRuns the app and reloads it each time one of its files is saved.")
        raise SystemExit(0 if arguments else 2)
    script = Path(arguments[0]).resolve()
    if not script.is_file():
        raise SystemExit(f"layrs: there is no file {arguments[0]!r}")
    sys.argv = [str(script), *arguments[1:]]
    sys.path[0] = str(script.parent)
    sys.dont_write_bytecode = True
    os.environ["LAYRS_LIVE"] = "1"
    project = Project(script)
    project.watch()
    print(f"layrs: watching {project.root}", flush=True)
    threading.Thread(target=_watch, args=(project,), name="layrs-live", daemon=True).start()
    app._start(project.build, lambda: project.options)
