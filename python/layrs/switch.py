from __future__ import annotations

from typing import TYPE_CHECKING, Any

from .state import Effect, Signal, read, untracked
from .style import style as make_style
from .widgets import Node, _create

if TYPE_CHECKING:
    from typing_extensions import Self, Unpack

    from ._types import Handler, PanelProps, Reactive, StyleLike

VIEW = make_style(direction="column", grow=1, min_h=0)

_open: list[SwitchNode] = []


def _same(a, b):
    try:
        return a is b or bool(a == b)
    except Exception:
        return False


class _Case:
    __slots__ = ("value", "build", "keep_alive", "node", "visible")

    def __init__(self, value: Any, build: Handler, keep_alive: bool) -> None:
        self.value = value
        self.build = build
        self.keep_alive = keep_alive
        self.node: Node | None = None
        self.visible = Signal(True)


class SwitchNode(Node):
    __slots__ = ("_cases", "_value", "_keep_alive", "_view_style", "_shown")

    _cases: list[_Case]
    _value: Any
    _keep_alive: bool
    _view_style: StyleLike
    _shown: _Case | None

    def __enter__(self) -> Self:
        _open.append(self)
        return super().__enter__()

    def __exit__(self, *exc: object) -> None:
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
            if previous.keep_alive or previous.node is None:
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
                node = case.node = _create("box", style=[VIEW, self._view_style], visible=case.visible)
                with node:
                    case.build()
            finally:
                Node.__exit__(self, None, None, None)
        elif case is not previous:
            case.visible.set(True)

    @property
    def current(self) -> Any:
        case = self._shown
        return None if case is None else case.value

    def __repr__(self) -> str:
        return f"<layrs switch {self.id}>"


def switch(value: Reactive[Any], *, keep_alive: bool = False, view_style: StyleLike = None, style: StyleLike = None,
           **props: Unpack[PanelProps]) -> SwitchNode:
    props.setdefault("direction", "column")
    node = _create("box", style=style, cls=SwitchNode, **props)
    node._cases = []
    node._value = value
    node._keep_alive = bool(keep_alive)
    node._view_style = view_style
    node._shown = None
    return node


def case(value: Any, view: Handler, *, keep_alive: bool | None = None) -> None:
    if not _open:
        raise RuntimeError("ly.case goes inside a 'with ly.switch(...)' block")
    if not callable(view):
        raise TypeError("ly.case expects a value and a function that builds the view")
    owner = _open[-1]
    if owner._find(value) is not None:
        raise ValueError(f"ly.switch already has a ly.case for {value!r}")
    owner._cases.append(_Case(value, view, owner._keep_alive if keep_alive is None else bool(keep_alive)))


def dynamic(build: Handler, *, style: StyleLike = None, **props: Unpack[PanelProps]) -> Node:
    if not callable(build):
        raise TypeError("ly.dynamic expects a function that builds the content")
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
