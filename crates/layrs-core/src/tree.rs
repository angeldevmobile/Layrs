use std::any::Any;
use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use layrs_style::{ColorRef, Decl, Interaction, Resolved, TextAlign, Value};
use layrs_text::{Field, Selection, TextLayout};

use crate::edit::{CursorShape, Shortcut};
use crate::history::History;

pub type NodeId = u64;

pub const ROOT: NodeId = 0;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

pub fn next_id() -> NodeId {
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Box,
    Text,
    Button,
    Input,
    Scroll,
    List,
    Icon,
    Image,
    Spinner,
    Layer,
    Float,
    Tip,
    Sweep,
    Canvas,
    Dial,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Spin {
    #[default]
    Ring,
    Dots,
    Bars,
    Orbit,
    Pulse,
    Wave,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn union(&self, other: &Rect) -> Rect {
        if other.w <= 0.0 && other.h <= 0.0 {
            return *self;
        }
        let (x0, y0) = (self.x.min(other.x), self.y.min(other.y));
        let (x1, y1) = ((self.x + self.w).max(other.x + other.w), (self.y + self.h).max(other.y + other.h));
        Rect { x: x0, y: y0, w: x1 - x0, h: y1 - y0 }
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
}

pub struct Node {
    pub kind: Kind,
    pub parent: Option<NodeId>,
    pub anchor: Option<NodeId>,
    pub children: Vec<NodeId>,
    pub decl: Decl,
    pub text: Option<String>,
    pub clickable: bool,
    pub arrows: bool,
    pub focusable: bool,
    pub context: Option<bool>,
    pub state: Interaction,
    pub style: Resolved,
    pub rect: Rect,
    pub content: Rect,
    pub bounds: Rect,
    pub text_layout: Option<TextLayout>,
    pub(crate) text_sizes: TextSizes,
    pub truncated: Option<(f32, TextLayout)>,
    pub edit: Option<Box<Edit>>,
    pub scroller: Option<Scroller>,
    pub list: Option<Box<crate::vlist::VList>>,
    pub transition: Option<crate::anim::Transition>,
    pub leaving: Option<crate::anim::Leaving>,
    pub(crate) resize: Option<crate::resize::Resize>,
    pub(crate) layout_node: taffy::NodeId,
    pub access: Option<Box<Access>>,
    pub picture: Option<Picture>,
    pub(crate) picture_since: Option<Instant>,
    pub(crate) picture_size: Option<[f32; 2]>,
    pub fit: Fit,
    pub extra: Option<Box<Extra>>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Extra {
    pub drag: Option<CursorShape>,
    pub keys: Vec<Shortcut>,
    pub tip: Option<String>,
    pub follow: Option<NodeId>,
    pub place: Place,
    pub spans: Vec<RichSpan>,
    pub selectable: bool,
    pub drawing: Option<Arc<Drawing>>,
    pub size: Option<[f32; 2]>,
    pub track: bool,
    pub source: Option<String>,
    pub target: Option<String>,
    pub files: bool,
    pub spin: Spin,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RichSpan {
    pub span: layrs_text::Span,
    pub color: Option<ColorRef>,
    pub mono: bool,
    pub link: bool,
}

#[derive(Clone, Debug)]
pub struct Drawing {
    pub id: u64,
    pub ops: Vec<Op>,
}

impl PartialEq for Drawing {
    fn eq(&self, other: &Drawing) -> bool {
        self.id == other.id
    }
}

#[derive(Clone, Debug)]
pub enum Shape {
    Path { points: Vec<f32>, closed: bool, smooth: bool },
    Svg(String),
    Rect { rect: Rect, radius: [f32; 4] },
    Ellipse { at: [f32; 2], radius: [f32; 2] },
    Arc { at: [f32; 2], outer: f32, inner: f32, from: f32, to: f32 },
    Text { at: [f32; 2], anchor: [f32; 2], text: String, size: f32, weight: f32, layout: Option<Box<TextLayout>> },
}

#[derive(Clone, Debug)]
pub struct Op {
    pub shape: Shape,
    pub fill: Option<ColorRef>,
    pub stroke: Option<ColorRef>,
    pub width: f32,
    pub dashed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub above: bool,
    pub align: f32,
    pub gap: f32,
    pub match_width: bool,
}

impl Default for Place {
    fn default() -> Self {
        Place { above: false, align: 0.0, gap: 4.0, match_width: false }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Check,
    Switch,
    Radio,
    RadioGroup,
    Slider,
    Progress,
    Combo,
    Choices,
    Choice,
    Dialog,
    Table,
    Row,
    Header,
    Cell,
}

impl Role {
    pub fn parse(name: &str) -> Option<Role> {
        Some(match name {
            "checkbox" => Role::Check,
            "switch" => Role::Switch,
            "radio" => Role::Radio,
            "radiogroup" => Role::RadioGroup,
            "slider" => Role::Slider,
            "progress" => Role::Progress,
            "combobox" => Role::Combo,
            "listbox" => Role::Choices,
            "option" => Role::Choice,
            "dialog" => Role::Dialog,
            "table" => Role::Table,
            "row" => Role::Row,
            "columnheader" => Role::Header,
            "cell" => Role::Cell,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Range64 {
    pub value: f64,
    pub min: f64,
    pub max: f64,
    pub step: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Live {
    #[default]
    Off,
    Polite,
    Assertive,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Access {
    pub alt: Option<String>,
    pub live: Live,
    pub role: Option<Role>,
    pub range: Option<Range64>,
    pub expanded: Option<bool>,
    pub mixed: bool,
    pub current: Option<NodeId>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct TextSizes {
    natural: Option<(f32, f32)>,
    wrapped: Vec<(f32, f32, f32)>,
    broken: Option<(Option<f32>, TextAlign)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Fit {
    #[default]
    Contain,
    Cover,
    Fill,
}

#[derive(Clone, Debug)]
pub struct Picture {
    pub id: u64,
    pub size: [f32; 2],
    pub bytes: usize,
    pub pixels: Arc<dyn Any + Send + Sync>,
    pub timeline: Option<Arc<Timeline>>,
}

impl Picture {
    pub fn new(size: [f32; 2], bytes: usize, pixels: Arc<dyn Any + Send + Sync>, timeline: Option<Timeline>) -> Picture {
        Picture { id: next_id(), size, bytes, pixels, timeline: timeline.map(Arc::new) }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Timeline {
    pub ends: Vec<u32>,
    pub plays: Option<u32>,
}

impl Timeline {
    pub(crate) fn at(&self, elapsed: Duration) -> (usize, Option<Duration>) {
        let last = self.ends.len() - 1;
        let total = self.ends[last].max(1) as u128;
        let ms = elapsed.as_millis();
        if self.plays.is_some_and(|n| ms >= total * n as u128) {
            return (last, None);
        }
        let (round, inside) = (ms / total, ms % total);
        let frame = self.ends.partition_point(|end| *end as u128 <= inside).min(last);
        let end = round * total + self.ends[frame] as u128;
        let stops = frame == last && self.plays.is_some_and(|n| round + 1 >= n as u128);
        (frame, (!stops).then(|| Duration::from_millis(end as u64)))
    }
}

impl Node {
    pub(crate) fn natural(&self) -> Option<[f32; 2]> {
        self.picture.as_ref().map(|p| p.size).or(self.picture_size)
    }

    pub fn picture_frame(&self, now: Instant) -> usize {
        self.playing(now).map_or(0, |(frame, _)| frame)
    }

    pub(crate) fn playing(&self, now: Instant) -> Option<(usize, Option<Instant>)> {
        let since = self.picture_since?;
        let (frame, next) = self.picture.as_ref()?.timeline.as_ref()?.at(now.saturating_duration_since(since));
        Some((frame, next.map(|d| since + d)))
    }

    pub fn picture_rect(&self) -> Option<Rect> {
        let ([w, h], c) = (self.natural()?, self.content);
        let (x, y) = (c.w / w, c.h / h);
        let k = match self.fit {
            Fit::Fill => return Some(c),
            Fit::Contain => x.min(y),
            Fit::Cover => x.max(y),
        };
        Some(Rect { x: c.x + (c.w - w * k) / 2.0, y: c.y + (c.h - h * k) / 2.0, w: w * k, h: h * k })
    }

    pub fn multiline(&self) -> bool {
        self.edit.as_ref().is_some_and(|e| e.multiline())
    }

    pub(crate) fn text_size(&mut self, max: Option<f32>) -> (f32, f32) {
        let Some(layout) = self.text_layout.as_mut() else { return (0.0, 0.0) };
        let cache = &mut self.text_sizes;
        let natural = *cache.natural.get_or_insert_with(|| {
            cache.broken = None;
            layout.break_all_lines(None);
            (layout.width(), layout.height())
        });
        let Some(max) = max.filter(|m| natural.0 > *m) else { return natural };
        if let Some(&(_, w, h)) = cache.wrapped.iter().find(|e| e.0 == max) {
            return (w, h);
        }
        cache.broken = None;
        layout.break_all_lines(Some(max));
        let size = (layout.width(), layout.height());
        if cache.wrapped.len() == 4 {
            cache.wrapped.remove(0);
        }
        cache.wrapped.push((max, size.0, size.1));
        size
    }

    pub(crate) fn break_text(&mut self, max: Option<f32>, align: TextAlign) {
        let fits = max.is_none_or(|m| self.text_size(None).0 <= m);
        let target = if fits && align == TextAlign::Start { None } else { max };
        let Some(layout) = self.text_layout.as_mut() else { return };
        if self.text_sizes.broken != Some((target, align)) {
            layrs_text::break_lines(layout, target, align);
            self.text_sizes.broken = Some((target, align));
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Scroller {
    pub axes: [bool; 2],
    pub offset: [f32; 2],
    pub content: [f32; 2],
    pub viewport: Rect,
    pub pinned: [bool; 2],
    pub reported: Option<[f32; 4]>,
    pub watched: bool,
}

impl Scroller {
    pub fn max(&self, axis: usize) -> f32 {
        if !self.axes[axis] {
            return 0.0;
        }
        let view = if axis == 0 { self.viewport.w } else { self.viewport.h };
        (self.content[axis] - view).max(0.0)
    }
}

#[derive(Default)]
pub struct Edit {
    pub field: Field,
    pub selection: Selection,
    pub scroll: f32,
    pub placeholder: Option<String>,
    pub placeholder_layout: Option<TextLayout>,
    pub mask: Option<char>,
    pub preedit: Option<Preedit>,
    pub rows: Option<Rows>,
    pub(crate) reveal: bool,
    pub(crate) history: History,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rows {
    pub min: u16,
    pub max: u16,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Preedit {
    pub text: String,
    pub cursor: Option<(usize, usize)>,
    pub replaced: Range<usize>,
}

impl Preedit {
    pub fn range(&self) -> Range<usize> {
        self.replaced.start..self.replaced.start + self.text.len()
    }

    pub fn target(&self) -> Option<Range<usize>> {
        let (from, to) = self.cursor.filter(|(from, to)| from < to)?;
        Some(self.replaced.start + from..self.replaced.start + to)
    }
}

impl Edit {
    pub fn multiline(&self) -> bool {
        self.rows.is_some()
    }

    pub fn shows_caret(&self) -> bool {
        self.selection.is_collapsed() && self.preedit.as_ref().is_none_or(|p| p.cursor.is_some())
    }
}

#[derive(Clone, Debug)]
pub enum Command {
    Create {
        id: NodeId,
        parent: Option<NodeId>,
        index: Option<usize>,
        kind: Kind,
        decl: Decl,
        text: Option<String>,
        clickable: bool,
    },
    SetText { id: NodeId, text: String },
    SetDecl { id: NodeId, decl: Decl },
    SetDisabled { id: NodeId, disabled: bool },
    SetActive { id: NodeId, active: bool },
    SetArrows { id: NodeId, on: bool },
    SetFocusable { id: NodeId, focusable: bool },
    SetContext { id: NodeId, on: bool },
    SetAlt { id: NodeId, text: Option<String> },
    SetLive { id: NodeId, live: Live },
    SetRole { id: NodeId, role: Role },
    SetRange { id: NodeId, range: Option<Range64> },
    SetExpanded { id: NodeId, expanded: bool },
    SetMixed { id: NodeId, mixed: bool },
    SetCurrent { id: NodeId, node: Option<NodeId> },
    SetDrag { id: NodeId, cursor: CursorShape },
    SetKeys { id: NodeId, keys: Vec<Shortcut> },
    SetTip { id: NodeId, text: Option<String> },
    SetFollow { id: NodeId, source: NodeId },
    SetPlace { id: NodeId, place: Place },
    ListWidth { id: NodeId },
    SetSpans { id: NodeId, text: String, spans: Vec<RichSpan> },
    SetSelectable { id: NodeId, on: bool },
    SetDrawing { id: NodeId, ops: Vec<Op> },
    TrackPointer { id: NodeId },
    SetSource { id: NodeId, group: Option<String> },
    SetTarget { id: NodeId, group: Option<String> },
    AcceptFiles { id: NodeId },
    SetSpin { id: NodeId, spin: Spin },
    SetPlaceholder { id: NodeId, text: Option<String> },
    SetMask { id: NodeId, mask: Option<char> },
    SetRows { id: NodeId, min: u16, max: u16 },
    SetImage { id: NodeId, picture: Option<Picture> },
    SetImageSize { id: NodeId, size: [f32; 2] },
    SetFit { id: NodeId, fit: Fit },
    SetSystemTimings { caret_blink: Option<f32>, double_click: Option<f32> },
    Focus { id: Option<NodeId> },
    SetScrollAxes { id: NodeId, x: bool, y: bool },
    ScrollTo { id: NodeId, x: Option<f32>, y: Option<f32> },
    WatchScroll { id: NodeId },
    ListConfig { id: NodeId, count: usize, gap: f32, estimate: Option<f32>, overscan: f32 },
    ListReset { id: NodeId, count: usize, kept: Vec<(NodeId, usize)> },
    ListSlot { id: NodeId, node: NodeId, index: usize },
    ListScrollToIndex { id: NodeId, index: usize },
    Remove { id: NodeId },
    Theme(Value),
    AddWindow { id: NodeId, title: String, size: [f64; 2] },
    TitleWindow { id: NodeId, title: String },
    ShowWindow { id: NodeId, on: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Start,
    Move,
    End,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DragInfo {
    pub at: (f32, f32),
    pub start: (f32, f32),
    pub rect: Rect,
    pub parent: Rect,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Click(NodeId),
    Change(NodeId, String),
    Submit(NodeId),
    Focus(NodeId),
    Blur(NodeId),
    Dismiss(NodeId),
    Context(NodeId),
    EditMenu(NodeId),
    Scroll(NodeId, [f32; 4]),
    Drag(NodeId, Phase, DragInfo),
    Key(NodeId, String),
    Adjust(NodeId, f64),
    Link(NodeId, usize),
    Size(NodeId, [f32; 2]),
    Hover(NodeId, Option<[f32; 2]>),
    Drop(NodeId, NodeId),
    Files(NodeId, Vec<String>),
    ListRange(NodeId, usize, usize, Option<usize>),
}
