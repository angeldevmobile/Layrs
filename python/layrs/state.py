import threading

_local = threading.local()
_ui_thread = [None]

WRONG_THREAD = ("el estado se cambió desde otro hilo mientras la app está abierta. Los cambios van en el hilo "
                "de la interfaz: usa ly.call_soon(estado.set, valor), o en código async "
                "'resultado = await asyncio.to_thread(...)' y asigna el resultado después")


def _current():
    stack = getattr(_local, "stack", None)
    return stack[-1] if stack else None


class Signal:
    __slots__ = ("_value", "_subscribers")

    def __init__(self, value=None):
        self._value = value
        self._subscribers = set()

    def __call__(self):
        effect = _current()
        if effect is not None:
            self._subscribers.add(effect)
            effect.deps.add(self)
        return self._value

    get = __call__

    def peek(self):
        return self._value

    def set(self, value):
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

    def update(self, fn):
        self.set(fn(self._value))

    def __repr__(self):
        return f"state({self._value!r})"


class Effect:
    __slots__ = ("fn", "deps", "__weakref__")

    def __init__(self, fn):
        self.fn = fn
        self.deps = set()
        self.run()

    def run(self):
        self.dispose()
        stack = _local.__dict__.setdefault("stack", [])
        stack.append(self)
        try:
            self.fn()
        finally:
            stack.pop()

    def dispose(self):
        for dep in self.deps:
            dep._subscribers.discard(self)
        self.deps.clear()


class Store:
    def __init__(self, fields):
        object.__setattr__(self, "_signals", {k: Signal(v) for k, v in fields.items()})

    def __getattr__(self, name):
        try:
            return self._signals[name]
        except KeyError:
            raise AttributeError(f"el estado no tiene el campo '{name}'") from None

    def __setattr__(self, name, value):
        signals = self._signals
        if name in signals:
            signals[name].set(value)
        else:
            signals[name] = Signal(value)


def state(value=None, **fields):
    if fields:
        if value is not None:
            raise TypeError("usa ly.state(valor) o ly.state(campo=valor, ...), no ambos")
        return Store(fields)
    return Signal(value)


def effect(fn):
    return Effect(fn)


def read(value):
    if isinstance(value, Signal):
        return value()
    if callable(value) and not isinstance(value, type):
        return value()
    return value


def is_reactive(value):
    return isinstance(value, Signal) or (callable(value) and not isinstance(value, type))


def untracked(fn, *args):
    stack = _local.__dict__.setdefault("stack", [])
    stack.append(None)
    try:
        return fn(*args)
    finally:
        stack.pop()
