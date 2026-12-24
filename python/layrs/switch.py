from .state import Effect, Signal, read, untracked
from .style import style as make_style
from .widgets import Node, _create

VIEW = make_style(direction="column", grow=1, min_h=0)

_open = []


def _same(a, b):
    try:
        return a is b or bool(a == b)
    except Exception:
        return False


class _Case:
    __slots__ = ("value", "build", "keep_alive", "node", "visible")

    def __init__(self, value, build, keep_alive):
        self.value = value
        self.build = build
        self.keep_alive = keep_alive
        self.node = None
        self.visible = Signal(True)


class SwitchNode(Node):
    __slots__ = ("_cases", "_value", "_keep_alive", "_view_style", "_shown")

    def __enter__(self):
        _open.append(self)
        return super().__enter__()

    def __exit__(self, *exc):
        super().__exit__(*exc)
        _open.pop()
        if exc[0] is None:
            self._effects.append(Effect(lambda: untracked(self._show, read(self._value))))

    def _find(self, value):
        return next((case for case in self._cases if _same(case.value, value)), None)

    def _show(self, value):
        case = self._find(value)
        previous = self._shown
        self._shown = case
        if previous is not None and previous is not case:
            if previous.keep_alive:
                previous.visible.set(False)
            else:
                previous.node.remove()
                previous.node = None
        if case is None:
            return
        if case.node is None:
            case.visible.set(True)
            Node.__enter__(self)
            try:
                case.node = _create("box", style=[VIEW, self._view_style], visible=case.visible)
                with case.node:
                    case.build()
            finally:
                Node.__exit__(self, None, None, None)
        elif case is not previous:
            case.visible.set(True)

    @property
    def current(self):
        case = self._shown
        return None if case is None else case.value

    def __repr__(self):
        return f"<layrs switch {self.id}>"


def switch(value, *, keep_alive=False, view_style=None, style=None, **props):
    props.setdefault("direction", "column")
    node = _create("box", style=style, cls=SwitchNode, **props)
    node._cases = []
    node._value = value
    node._keep_alive = bool(keep_alive)
    node._view_style = view_style
    node._shown = None
    return node


def case(value, view, *, keep_alive=None):
    if not _open:
        raise RuntimeError("ly.case va dentro de un bloque 'with ly.switch(...)'")
    if not callable(view):
        raise TypeError("ly.case espera un valor y una función que construya la vista")
    owner = _open[-1]
    if owner._find(value) is not None:
        raise ValueError(f"ly.switch ya tiene un ly.case para {value!r}")
    owner._cases.append(_Case(value, view, owner._keep_alive if keep_alive is None else bool(keep_alive)))


def dynamic(build, *, style=None, **props):
    if not callable(build):
        raise TypeError("ly.dynamic espera una función que construya el contenido")
    props.setdefault("direction", "column")
    node = _create("box", style=style, **props)

    def run():
        for child in list(node._owned.values()):
            child.remove()
        Node.__enter__(node)
        try:
            build()
        finally:
            Node.__exit__(node, None, None, None)

    node._effects.append(Effect(run))
    return node
