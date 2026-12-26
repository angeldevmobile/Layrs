from __future__ import annotations

import threading
from collections.abc import Callable
from typing import TYPE_CHECKING, Any, Generic, TypeVar, overload

if TYPE_CHECKING:
    from typing_extensions import TypeVarTuple, Unpack

    Ts = TypeVarTuple("Ts")

T = TypeVar("T")

_local = threading.local()
_ui_thread: list[int | None] = [None]
_made: list[Callable[[Any], None] | None] = [None]

WRONG_THREAD = ("the state was changed from another thread while the app is open. Changes belong in the interface "
                "thread: use ly.call_soon(state.set, value), or in async code "
                "'result = await asyncio.to_thread(...)' and assign the result afterwards")


def _current():
    stack = getattr(_local, "stack", None)
    return stack[-1] if stack else None


class Signal(Generic[T]):
    __slots__ = ("_value", "_subscribers", "__weakref__")

    def __init__(self, value: T) -> None:
        self._value = value
        self._subscribers: set[Effect] = set()
        if _made[0] is not None:
            _made[0](self)

    def __call__(self) -> T:
        effect = _current()
        if effect is not None:
            self._subscribers.add(effect)
            effect.deps.add(self)
        return self._value

    get = __call__

    def peek(self) -> T:
        return self._value

    def set(self, value: T) -> None:
        owner = _ui_thread[0]
        if owner is not None and threading.get_ident() != owner:
            raise RuntimeError(WRONG_THREAD)
        try:
            if value is self._value or value == self._value:
                return
        except Exception:
            pass
        self._value = value
        for effect in list(self._subscribers):
            effect.run()

    def update(self, fn: Callable[[T], T]) -> None:
        self.set(fn(self._value))

    def __repr__(self) -> str:
        return f"state({self._value!r})"


class Effect:
    __slots__ = ("fn", "deps", "__weakref__")

    def __init__(self, fn: Callable[[], object]) -> None:
        self.fn = fn
        self.deps: set[Signal[Any]] = set()
        self.run()

    def run(self) -> None:
        self.dispose()
        stack = _local.__dict__.setdefault("stack", [])
        stack.append(self)
        try:
            self.fn()
        finally:
            stack.pop()

    def dispose(self) -> None:
        for dep in self.deps:
            dep._subscribers.discard(self)
        self.deps.clear()


class Store:
    _signals: dict[str, Signal[Any]]

    def __init__(self, fields: dict[str, Any]) -> None:
        object.__setattr__(self, "_signals", {k: Signal(v) for k, v in fields.items()})

    def __getattr__(self, name: str) -> Signal[Any]:
        try:
            return self._signals[name]
        except KeyError:
            raise AttributeError(f"the state has no field '{name}'") from None

    def __setattr__(self, name: str, value: Any) -> None:
        signals = self._signals
        if name in signals:
            signals[name].set(value)
        else:
            signals[name] = Signal(value)


@overload
def state(value: None = None) -> Signal[Any]: ...  # pyright: ignore[reportOverlappingOverload]
@overload
def state(value: T) -> Signal[T]: ...
@overload
def state(value: None = None, **fields: Any) -> Store: ...
def state(value: Any = None, **fields: Any) -> Signal[Any] | Store:
    if fields:
        if value is not None:
            raise TypeError("use ly.state(value) or ly.state(field=value, ...), not both")
        return Store(fields)
    return Signal(value)


def effect(fn: Callable[[], object]) -> Effect:
    return Effect(fn)


def read(value: Any) -> Any:
    if isinstance(value, Signal):
        return value()
    if callable(value) and not isinstance(value, type):
        return value()
    return value


def is_reactive(value: object) -> bool:
    return isinstance(value, Signal) or (callable(value) and not isinstance(value, type))


def untracked(fn: Callable[[Unpack[Ts]], T], *args: Unpack[Ts]) -> T:
    stack = _local.__dict__.setdefault("stack", [])
    stack.append(None)
    try:
        return fn(*args)
    finally:
        stack.pop()
