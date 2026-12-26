from collections.abc import Callable, Mapping, Sequence
from typing import TYPE_CHECKING, Any, Literal, TypeAlias, TypedDict, TypeVar, Union

if TYPE_CHECKING:
    import os

    from .menus import MenuItem
    from .style import Style

T = TypeVar("T")

Reactive: TypeAlias = Union[T, Callable[[], T]]
Responsive: TypeAlias = Union[T, Mapping[str, T]]
Dynamic: TypeAlias = Union[T, Mapping[str, T], Callable[[], Union[T, Mapping[str, T]]]]

Length: TypeAlias = float | str
Border: TypeAlias = float | str
Duration: TypeAlias = float | str
Tracks: TypeAlias = float | str | Sequence[float | str]
Radius: TypeAlias = float | Literal["full", "theme"] | Sequence[float]
Direction: TypeAlias = Literal["row", "column"]
Align: TypeAlias = Literal["start", "center", "end", "stretch", "baseline"]
Justify: TypeAlias = Literal["start", "center", "end", "between", "around", "evenly"]
TextAlign: TypeAlias = Literal["start", "left", "center", "end", "right"]
Shadow: TypeAlias = Literal["none", "sm", "md", "lg", "xl"]
Easing: TypeAlias = Literal["linear", "ease", "ease-in", "ease-out", "ease-in-out"]
FontSize: TypeAlias = float | Literal["xs", "sm", "base", "lg", "xl", "2xl", "3xl", "4xl", "5xl"]
FontWeight: TypeAlias = float | Literal["thin", "light", "normal", "medium", "semibold", "bold", "black"]
ScrollbarShow: TypeAlias = Literal["hover", "always", "never"]
Placement: TypeAlias = Literal["bottom", "bottom-center", "bottom-end", "top", "top-center", "top-end"]
SpinnerKind: TypeAlias = Literal["ring", "dots", "bars", "orbit", "pulse", "wave"]
Render: TypeAlias = Literal["auto", "cpu", "gpu"]

Handler: TypeAlias = Callable[[], object]
MenuEntry: TypeAlias = "MenuItem | Literal['-'] | None"
MenuEntries: TypeAlias = "Reactive[Sequence[MenuEntry] | None]"


class Layer(TypedDict, total=False):
    display: Responsive[Literal["flex", "grid"]]
    direction: Responsive[Direction]
    w: Responsive[Length]
    h: Responsive[Length]
    min_w: Responsive[Length]
    min_h: Responsive[Length]
    max_w: Responsive[Length]
    max_h: Responsive[Length]
    fill: Responsive[bool]
    p: Responsive[Length]
    px: Responsive[Length]
    py: Responsive[Length]
    pt: Responsive[Length]
    pr: Responsive[Length]
    pb: Responsive[Length]
    pl: Responsive[Length]
    m: Responsive[Length]
    mx: Responsive[Length]
    my: Responsive[Length]
    mt: Responsive[Length]
    mr: Responsive[Length]
    mb: Responsive[Length]
    ml: Responsive[Length]
    gap: Responsive[Length]
    gap_x: Responsive[Length]
    gap_y: Responsive[Length]
    grow: Responsive[float | bool]
    shrink: Responsive[float | bool]
    basis: Responsive[Length]
    align: Responsive[Align]
    justify: Responsive[Justify]
    align_self: Responsive[Align]
    center: Responsive[bool]
    wrap: Responsive[bool]
    cols: Responsive[Tracks]
    rows: Responsive[Tracks]
    col_span: Responsive[int]
    row_span: Responsive[int]
    hidden: Responsive[bool]
    visible: Responsive[bool]
    hide_below: str
    hide_above: str
    bg: Responsive[str]
    color: Responsive[str]
    border: Responsive[Border]
    border_t: Responsive[Border]
    border_r: Responsive[Border]
    border_b: Responsive[Border]
    border_l: Responsive[Border]
    radius: Responsive[Radius]
    shadow: Responsive[Shadow]
    opacity: Responsive[float]
    scale: Responsive[float]
    translate_x: Responsive[float]
    translate_y: Responsive[float]
    clip: Responsive[bool]
    transition: Responsive[Duration]
    easing: Responsive[Easing]
    size: Responsive[FontSize]
    weight: Responsive[FontWeight]
    mono: Responsive[bool]
    italic: Responsive[bool]
    font: Responsive[str]
    text_align: Responsive[TextAlign]
    truncate: Responsive[bool]
    line_height: Responsive[float]
    placeholder_color: Responsive[str]
    selection_color: Responsive[str]
    caret_color: Responsive[str]
    scrollbar: Responsive[ScrollbarShow]
    scrollbar_color: Responsive[str]
    scrollbar_size: Responsive[float]
    stroke: Responsive[float]
    ring: Responsive[Border]
    ring_offset: Responsive[float]


class StyleProps(Layer, total=False):
    hover: Layer
    pressed: Layer
    focus: Layer
    focus_visible: Layer
    active: Layer
    drop: Layer
    enter: Layer
    exit: Layer
    disabled: Layer


StyleLike: TypeAlias = "Style | StyleProps | Sequence[StyleLike] | None"


ImageSource: TypeAlias = "str | os.PathLike[str] | bytes | bytearray | memoryview | None"


class _Common(TypedDict, total=False):
    w: Dynamic[Length]
    h: Dynamic[Length]
    min_w: Dynamic[Length]
    min_h: Dynamic[Length]
    max_w: Dynamic[Length]
    max_h: Dynamic[Length]
    fill: Dynamic[bool]
    p: Dynamic[Length]
    px: Dynamic[Length]
    py: Dynamic[Length]
    pt: Dynamic[Length]
    pr: Dynamic[Length]
    pb: Dynamic[Length]
    pl: Dynamic[Length]
    m: Dynamic[Length]
    mx: Dynamic[Length]
    my: Dynamic[Length]
    mt: Dynamic[Length]
    mr: Dynamic[Length]
    mb: Dynamic[Length]
    ml: Dynamic[Length]
    gap_x: Dynamic[Length]
    gap_y: Dynamic[Length]
    grow: Dynamic[float | bool]
    shrink: Dynamic[float | bool]
    basis: Dynamic[Length]
    align: Dynamic[Align]
    justify: Dynamic[Justify]
    align_self: Dynamic[Align]
    center: Dynamic[bool]
    wrap: Dynamic[bool]
    col_span: Dynamic[int]
    row_span: Dynamic[int]
    hidden: Dynamic[bool]
    hide_below: Reactive[str]
    hide_above: Reactive[str]
    bg: Dynamic[str]
    color: Dynamic[str]
    border: Dynamic[Border]
    border_t: Dynamic[Border]
    border_r: Dynamic[Border]
    border_b: Dynamic[Border]
    border_l: Dynamic[Border]
    radius: Dynamic[Radius]
    shadow: Dynamic[Shadow]
    opacity: Dynamic[float]
    scale: Dynamic[float]
    translate_x: Dynamic[float]
    translate_y: Dynamic[float]
    clip: Dynamic[bool]
    transition: Dynamic[Duration]
    easing: Dynamic[Easing]
    weight: Dynamic[FontWeight]
    mono: Dynamic[bool]
    italic: Dynamic[bool]
    font: Dynamic[str]
    text_align: Dynamic[TextAlign]
    truncate: Dynamic[bool]
    line_height: Dynamic[float]
    placeholder_color: Dynamic[str]
    selection_color: Dynamic[str]
    caret_color: Dynamic[str]
    scrollbar: Dynamic[ScrollbarShow]
    scrollbar_color: Dynamic[str]
    scrollbar_size: Dynamic[float]
    ring: Dynamic[Border]
    ring_offset: Dynamic[float]
    hover: Reactive[Layer]
    pressed: Reactive[Layer]
    focus: Reactive[Layer]
    focus_visible: Reactive[Layer]
    active: Reactive[Layer]
    drop: Reactive[Layer]
    enter: Reactive[Layer]
    exit: Reactive[Layer]
    disabled: Reactive[bool]
    focusable: Reactive[bool]
    selected: Reactive[bool]
    alt: Reactive[str | None]
    live: bool | Literal["off", "polite", "assertive"]
    context_menu: Sequence[MenuEntry] | Callable[[], Sequence[MenuEntry] | None]
    tooltip: Reactive[str | None]
    drag: object
    drag_group: str
    on_drop: Callable[[Any], object] | None
    on_files: Callable[[list[str]], object] | None


class _Style(TypedDict, total=False):
    style: StyleLike


class _Click(TypedDict, total=False):
    on_click: Handler | None


class _Focus(TypedDict, total=False):
    on_focus: Handler | None
    on_blur: Handler | None


class _Direction(TypedDict, total=False):
    direction: Dynamic[Direction]


class _Gap(TypedDict, total=False):
    gap: Dynamic[Length]


class _Cols(TypedDict, total=False):
    cols: Dynamic[Tracks]


class _Size(TypedDict, total=False):
    size: Dynamic[FontSize]
    stroke: Dynamic[float]


class _Rows(TypedDict, total=False):
    rows: Dynamic[Tracks]


class _Visible(TypedDict, total=False):
    visible: Dynamic[bool]


class _Display(TypedDict, total=False):
    display: Dynamic[Literal["flex", "grid"]]


class _Flow(_Direction, _Gap, _Cols, _Display, total=False):
    pass


class _Events(_Click, _Focus, total=False):
    pass


class BoxProps(_Common, _Rows, _Visible, _Style, _Events, _Flow, _Size, total=False):
    pass


class TextProps(BoxProps, total=False):
    selectable: bool


class GridProps(_Common, _Rows, _Visible, _Style, _Events, _Direction, _Gap, _Size, total=False):
    pass


class GlyphProps(_Common, _Rows, _Visible, _Style, _Events, _Flow, total=False):
    pass


class ButtonProps(_Common, _Rows, _Visible, _Style, _Focus, _Flow, _Size, total=False):
    pass


class InputProps(_Common, _Rows, _Visible, _Style, _Click, _Flow, _Size, total=False):
    pass


class DialogProps(_Common, _Rows, _Events, _Flow, _Size, total=False):
    pass


class ImageProps(_Common, _Rows, _Visible, _Style, _Events, _Flow, _Size, total=False):
    pass


class TextareaProps(_Common, _Visible, _Style, _Click, _Direction, _Gap, _Cols, _Display, _Size, total=False):
    pass


class WindowProps(_Common, _Rows, _Events, _Flow, total=False):
    pass


class PanelProps(DialogProps, _Visible, total=False):
    pass


class ListProps(_Common, _Rows, _Visible, _Events, _Direction, _Cols, _Display, _Size, total=False):
    pass


class NavProps(_Common, _Rows, _Visible, _Events, _Gap, _Cols, _Display, _Size, total=False):
    pass


class ControlProps(_Common, _Visible, _Style, _Focus, _Flow, _Size, _Rows, total=False):
    pass


class RadioProps(_Common, _Visible, _Style, _Gap, _Cols, _Display, _Size, _Rows, total=False):
    pass


class TableProps(_Common, _Visible, _Style, total=False):
    pass


class CanvasProps(_Common, _Rows, _Visible, _Style, _Events, _Flow, total=False):
    pass


class ChartProps(_Common, _Visible, _Style, total=False):
    pass


class PopoverProps(_Common, _Rows, _Flow, _Size, _Events, total=False):
    pass


class Scrollbar(TypedDict, total=False):
    show: ScrollbarShow
    color: str
    size: float
    min_thumb: float


class ThemeOptions(TypedDict, total=False):
    colors: Mapping[str, str]
    dark: Mapping[str, str]
    mode: Literal["light", "dark", "system"]
    radius: float
    font: str
    mono_font: str
    rem: float
    breakpoints: Mapping[str, float]
    transition: Duration
    easing: Easing
    focus_ring: Border
    focus_ring_offset: float
    scrollbar: Scrollbar
    scroll_step: float
    input_width: float
    caret_blink: float
    double_click: float
    placeholder_color: str
    selection_color: str
