use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering};

use layrs_style::{TextAlign, TextProps};
use parley::Line;
use parley::{Affinity, BoundingBox, Cursor, Selection as Local};

use crate::{TextEngine, TextLayout, break_lines};

static VERSION: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Caret {
    index: usize,
    affinity: Affinity,
}

impl Caret {
    pub fn index(&self) -> usize {
        self.index
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Selection {
    anchor: Caret,
    focus: Caret,
    base: Option<(Caret, Caret, Unit)>,
    h_pos: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Unit {
    Word,
    Line,
}

impl From<Caret> for Selection {
    fn from(at: Caret) -> Self {
        Selection::new(at, at)
    }
}

impl Selection {
    pub fn new(anchor: Caret, focus: Caret) -> Self {
        Selection { anchor, focus, base: None, h_pos: None }
    }

    pub fn anchor(&self) -> Caret {
        self.anchor
    }

    pub fn focus(&self) -> Caret {
        self.focus
    }

    pub fn is_collapsed(&self) -> bool {
        self.anchor.index == self.focus.index
    }

    pub fn collapse(&self) -> Self {
        self.focus.into()
    }

    pub fn text_range(&self) -> Range<usize> {
        self.anchor.index.min(self.focus.index)..self.anchor.index.max(self.focus.index)
    }

    pub fn to(&self, focus: Caret, extend: bool) -> Self {
        if extend { Selection::new(self.anchor, focus) } else { focus.into() }
    }
}

struct Paragraph {
    start: usize,
    len: usize,
    top: f32,
    line: usize,
    ends: bool,
    layout: TextLayout,
    broken: Option<(Option<f32>, TextAlign)>,
    heights: Vec<(f32, f32)>,
}

impl Paragraph {
    fn new(engine: &mut TextEngine, text: &str, props: &TextProps) -> Self {
        Paragraph {
            start: 0,
            len: text.len(),
            top: 0.0,
            line: 0,
            ends: text.ends_with('\n'),
            layout: engine.build_field(text, props),
            broken: None,
            heights: Vec::new(),
        }
    }

    fn fit(&mut self, width: Option<f32>, align: TextAlign) {
        if self.broken != Some((width, align)) {
            break_lines(&mut self.layout, width, align);
            self.broken = Some((width, align));
        }
    }

    fn lines(&self) -> usize {
        self.layout.len() - self.ends as usize
    }

    fn height(&self) -> f32 {
        if self.ends {
            self.layout.get(self.lines()).map_or(0.0, |l| l.metrics().block_min_coord)
        } else {
            self.layout.height()
        }
    }

    fn local(&self, at: Caret) -> Cursor {
        let index = at.index.saturating_sub(self.start).min(self.len);
        Cursor::from_byte_index(&self.layout, index, at.affinity)
    }

    fn end(&self) -> Cursor {
        Cursor::from_byte_index(&self.layout, usize::MAX, Affinity::Upstream)
    }
}

pub struct FieldLine<'a> {
    pub line: Line<'a, ()>,
    pub top: f32,
    pub range: Range<usize>,
}

#[derive(Default)]
pub struct Field {
    text: String,
    props: Option<TextProps>,
    paragraphs: Vec<Paragraph>,
    width: f32,
    height: f32,
    version: u64,
}

fn split(text: &str) -> impl Iterator<Item = &str> {
    let tail = text.is_empty() || text.ends_with('\n');
    text.split_inclusive('\n').chain(tail.then_some(""))
}

fn shifted(b: BoundingBox, dy: f32) -> BoundingBox {
    BoundingBox::new(b.x0, b.y0 + dy as f64, b.x1, b.y1 + dy as f64)
}

impl Field {
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn width(&self) -> f32 {
        self.width
    }

    pub fn height(&self) -> f32 {
        self.height
    }

    pub fn line_count(&self) -> usize {
        self.paragraphs.last().map_or(0, |p| p.line + p.lines())
    }

    pub fn update(&mut self, engine: &mut TextEngine, text: String, props: &TextProps, width: Option<f32>, align: TextAlign) {
        let reuse = self.props.as_ref() == Some(props) && !self.paragraphs.is_empty();
        let (mut first, mut last) = (0, self.paragraphs.len());
        if reuse {
            if text == self.text {
                self.fit(width, align);
                return;
            }
            let (old, new) = (self.text.as_bytes(), text.as_bytes());
            let head = common(old.iter().zip(new));
            let tail = common(old[head..].iter().rev().zip(new[head..].iter().rev()));
            first = self.at(head);
            last = self.at(old.len() - tail) + 1;
        }
        let from = self.paragraphs.get(first).map_or(0, |p| p.start);
        let after = self.paragraphs.get(last).map_or(self.text.len(), |p| p.start);
        let to = text.len() - (self.text.len() - after);
        let piece = &text[from..to];
        let whole = last == self.paragraphs.len();
        let fresh = split(piece).filter(|p| whole || !p.is_empty()).map(|p| Paragraph::new(engine, p, props));
        self.paragraphs.splice(first..last, fresh);
        self.text = text;
        self.props = Some(props.clone());
        self.version = VERSION.fetch_add(1, Ordering::Relaxed);
        self.fit(width, align);
    }

    pub fn fit(&mut self, width: Option<f32>, align: TextAlign) {
        let (mut start, mut top, mut line, mut widest) = (0, 0.0, 0, 0.0f32);
        for p in &mut self.paragraphs {
            p.fit(width, align);
            (p.start, p.top, p.line) = (start, top, line);
            start += p.len;
            top += p.height();
            line += p.lines();
            widest = widest.max(p.layout.width());
        }
        (self.width, self.height) = (widest, top);
    }

    pub fn height_at(&mut self, width: f32) -> f32 {
        let mut total = 0.0;
        for p in &mut self.paragraphs {
            total += match p.heights.iter().find(|(w, _)| *w == width) {
                Some((_, h)) => *h,
                None => {
                    if p.broken.is_none_or(|(w, _)| w != Some(width)) {
                        break_lines(&mut p.layout, Some(width), TextAlign::Start);
                        p.broken = Some((Some(width), TextAlign::Start));
                    }
                    let h = p.height();
                    if p.heights.len() == 4 {
                        p.heights.remove(0);
                    }
                    p.heights.push((width, h));
                    h
                }
            };
        }
        total
    }

    fn at(&self, index: usize) -> usize {
        self.paragraphs.partition_point(|p| p.start <= index).saturating_sub(1)
    }

    fn at_y(&self, y: f32) -> usize {
        self.paragraphs.partition_point(|p| p.top <= y).saturating_sub(1)
    }

    fn global(&self, p: usize, c: Cursor) -> Caret {
        let at = &self.paragraphs[p];
        if c.index() >= at.len && p + 1 < self.paragraphs.len() {
            return Caret { index: at.start + at.len, affinity: Affinity::Downstream };
        }
        Caret { index: at.start + c.index(), affinity: c.affinity() }
    }

    pub fn caret(&self, index: usize) -> Caret {
        self.caret_with(index, Affinity::Downstream)
    }

    fn caret_with(&self, index: usize, affinity: Affinity) -> Caret {
        if self.paragraphs.is_empty() {
            return Caret::default();
        }
        let p = self.at(index);
        self.global(p, self.paragraphs[p].local(Caret { index, affinity }))
    }

    pub fn all(&self) -> Selection {
        Selection::new(self.caret(0), self.caret(usize::MAX))
    }

    pub fn select(&self, range: Range<usize>) -> Selection {
        Selection::new(self.caret(range.start), self.caret_with(range.end, Affinity::Upstream))
    }

    pub fn refresh(&self, s: Selection) -> Selection {
        let at = |c: Caret| self.caret_with(c.index, c.affinity);
        Selection { anchor: at(s.anchor), focus: at(s.focus), base: s.base.map(|(a, b, u)| (at(a), at(b), u)), h_pos: s.h_pos }
    }

    fn locate(&self, y: f32) -> (usize, f32) {
        let p = self.at_y(y);
        let at = &self.paragraphs[p];
        (p, (y - at.top).min(at.height() - 0.01).max(0.0))
    }

    pub fn caret_at(&self, x: f32, y: f32) -> Caret {
        if self.paragraphs.is_empty() {
            return Caret::default();
        }
        let (p, y) = self.locate(y);
        self.global(p, Cursor::from_point(&self.paragraphs[p].layout, x, y))
    }

    pub fn word_at(&self, x: f32, y: f32) -> Selection {
        if self.paragraphs.is_empty() {
            return Selection::default();
        }
        let (p, y) = self.locate(y);
        let s = Local::word_from_point(&self.paragraphs[p].layout, x, y);
        let (anchor, focus) = (self.global(p, s.anchor()), self.global(p, s.focus()));
        Selection { base: (anchor != focus).then_some((anchor, focus, Unit::Word)), ..Selection::new(anchor, focus) }
    }

    pub fn paragraph_at(&self, y: f32) -> Selection {
        if self.paragraphs.is_empty() {
            return Selection::default();
        }
        let p = &self.paragraphs[self.locate(y).0];
        let end = p.start + p.len - p.ends as usize;
        let affinity = if p.ends { Affinity::Downstream } else { Affinity::Upstream };
        let (anchor, focus) = (self.caret(p.start), self.caret_with(end, affinity));
        Selection { base: Some((anchor, focus, Unit::Line)), ..Selection::new(anchor, focus) }
    }

    fn line_at(&self, x: f32, y: f32) -> Selection {
        let start = self.line_start(self.caret_at(x, y).into(), false);
        self.line_end(start, true)
    }

    pub fn extend_to(&self, s: Selection, x: f32, y: f32) -> Selection {
        let Some((start, end, unit)) = s.base else {
            return Selection::new(s.anchor, self.caret_at(x, y));
        };
        let target = if unit == Unit::Word { self.word_at(x, y) } else { self.line_at(x, y) };
        let ends = [target.anchor, target.focus, start, end];
        let min = ends.into_iter().min_by_key(|c| c.index).unwrap();
        let max = ends.into_iter().max_by_key(|c| c.index).unwrap();
        let (anchor, focus) = if target.anchor.index >= start.index { (min, max) } else { (max, min) };
        Selection { anchor, focus, base: s.base, h_pos: None }
    }

    pub fn shift_click(&self, s: Selection, x: f32, y: f32) -> Selection {
        let focus = self.caret_at(x, y);
        let anchor = match s.base {
            Some((start, end, _)) if focus.index < start.index => end,
            Some((start, ..)) => start,
            None => s.anchor,
        };
        Selection { anchor, focus, base: s.base, h_pos: None }
    }

    pub fn step(&self, s: Selection, right: bool, word: bool, extend: bool) -> Selection {
        if self.paragraphs.is_empty() {
            return s;
        }
        let i = self.at(s.focus.index);
        let p = &self.paragraphs[i];
        let c = p.local(s.focus);
        let next = match (right, word) {
            (true, false) => c.next_visual(&p.layout),
            (true, true) => c.next_visual_word(&p.layout),
            (false, false) => c.previous_visual(&p.layout),
            (false, true) => c.previous_visual_word(&p.layout),
        };
        let spaces = word && !right && i > 0 && next.index() == 0 && self.text[p.start..].starts_with([' ', '\u{a0}']);
        if next != c && !spaces {
            return s.to(self.global(i, next), extend);
        }
        let to = if right != p.layout.is_rtl() {
            if i + 1 == self.paragraphs.len() { s.focus } else { self.caret(p.start + p.len) }
        } else if i == 0 {
            s.focus
        } else {
            self.caret(p.start - 1)
        };
        s.to(to, extend)
    }

    fn blank(&self, index: usize) -> bool {
        self.text[index..].chars().next().is_some_and(char::is_whitespace)
    }

    pub fn previous_word(&self, at: Caret) -> usize {
        if self.paragraphs.is_empty() {
            return 0;
        }
        let mut i = self.at(at.index);
        let mut c = self.paragraphs[i].local(at);
        if let [Some(last), None] = c.logical_clusters(&self.paragraphs[i].layout)
            && last.is_word_boundary()
            && !self.blank(self.paragraphs[i].start + last.text_range().start)
        {
            return self.paragraphs[i].start + last.text_range().start;
        }
        loop {
            let p = &self.paragraphs[i];
            let to = c.previous_logical_word(&p.layout).index();
            if i == 0 || to < c.index() && !self.blank(p.start + to) {
                return p.start + to;
            }
            i -= 1;
            c = self.paragraphs[i].end();
        }
    }

    pub fn next_word(&self, at: Caret) -> usize {
        if self.paragraphs.is_empty() {
            return 0;
        }
        let mut i = self.at(at.index);
        let mut c = self.paragraphs[i].local(at);
        loop {
            let p = &self.paragraphs[i];
            let to = c.next_logical_word(&p.layout).index();
            if to < p.len || i + 1 == self.paragraphs.len() {
                return p.start + to;
            }
            i += 1;
            let p = &self.paragraphs[i];
            if p.len == 0 || !self.blank(p.start) {
                return p.start;
            }
            c = p.local(self.caret(p.start));
        }
    }

    pub fn erase_back(&self, at: Caret, word: bool) -> Option<Range<usize>> {
        if word {
            return Some(self.previous_word(at)..at.index);
        }
        let i = self.at(at.index);
        let p = self.paragraphs.get(i)?;
        let cluster = p.local(at).logical_clusters(&p.layout)[0].clone();
        let start = match cluster {
            Some(c) if c.is_emoji() => p.start + c.text_range().start,
            _ => self.text.get(..at.index)?.char_indices().next_back()?.0,
        };
        Some(start..at.index)
    }

    pub fn erase_forward(&self, at: Caret, word: bool) -> Option<Range<usize>> {
        if word {
            return Some(at.index..self.next_word(at));
        }
        let p = self.paragraphs.get(self.at(at.index))?;
        let cluster = p.local(at).logical_clusters(&p.layout)[1].clone()?;
        Some(at.index..p.start + cluster.text_range().end)
    }

    fn line_of(&self, at: Caret) -> (usize, usize) {
        let i = self.at(at.index);
        let p = &self.paragraphs[i];
        let b = p.local(at).geometry(&p.layout, 0.0);
        let y = ((b.y0 + b.y1) / 2.0) as f32;
        let line = p.layout.lines().position(|l| y < l.metrics().block_max_coord).unwrap_or(usize::MAX);
        (i, line.min(p.lines().saturating_sub(1)))
    }

    pub fn move_lines(&self, s: Selection, delta: isize, extend: bool) -> Selection {
        if delta == 0 || self.paragraphs.is_empty() {
            return s;
        }
        let (i, line) = self.line_of(s.focus);
        let line = self.paragraphs[i].line + line;
        let last = self.line_count().saturating_sub(1);
        if delta < 0 && line.checked_add_signed(delta).is_none() {
            return s.to(self.caret(0), extend);
        }
        let to = line.saturating_add_signed(delta);
        if to > last {
            return s.to(self.caret(usize::MAX), extend);
        }
        let x = s.h_pos.unwrap_or_else(|| self.caret_box(s.focus, 0.0).x0 as f32);
        let p = self.paragraphs.partition_point(|p| p.line <= to) - 1;
        let at = &self.paragraphs[p];
        let Some(line) = at.layout.get(to - at.line) else { return s };
        let y = (line.metrics().block_min_coord + line.metrics().block_max_coord) / 2.0;
        let focus = self.global(p, Cursor::from_point(&at.layout, x, y));
        Selection { h_pos: Some(x), ..s.to(focus, extend) }
    }

    pub fn line_start(&self, s: Selection, extend: bool) -> Selection {
        self.line_edge(s, extend, false)
    }

    pub fn line_end(&self, s: Selection, extend: bool) -> Selection {
        self.line_edge(s, extend, true)
    }

    fn line_edge(&self, s: Selection, extend: bool, end: bool) -> Selection {
        if self.paragraphs.is_empty() {
            return s;
        }
        let i = self.at(s.focus.index);
        let p = &self.paragraphs[i];
        let local = Local::from(p.local(s.focus));
        let moved = if end { local.line_end(&p.layout, false) } else { local.line_start(&p.layout, false) };
        s.to(self.global(i, moved.focus()), extend)
    }

    pub fn caret_box(&self, at: Caret, width: f32) -> BoundingBox {
        let Some(p) = self.paragraphs.get(self.at(at.index)) else { return BoundingBox::default() };
        shifted(p.local(at).geometry(&p.layout, width), p.top)
    }

    fn within(&self, view: Option<(f32, f32)>) -> &[Paragraph] {
        let Some((top, bottom)) = view else { return &self.paragraphs };
        let from = self.at_y(top);
        let to = self.paragraphs.partition_point(|p| p.top <= bottom).max(from);
        &self.paragraphs[from..to]
    }

    pub fn boxes(&self, range: Range<usize>, view: Option<(f32, f32)>, mut f: impl FnMut(BoundingBox, f32)) {
        for p in self.within(view) {
            if p.start >= range.end || p.start + p.len <= range.start {
                continue;
            }
            let start = p.local(Caret { index: range.start.max(p.start), affinity: Affinity::Downstream });
            let end = p.local(Caret { index: range.end, affinity: Affinity::Upstream });
            Local::new(start, end).geometry_with(&p.layout, |b, i| {
                if i < p.lines() {
                    f(shifted(b, p.top), p.top + p.layout.get(i).map_or(0.0, |l| l.metrics().baseline));
                }
            });
        }
    }

    pub fn lines(&self, view: Option<(f32, f32)>) -> impl Iterator<Item = FieldLine<'_>> {
        self.within(view).iter().flat_map(move |p| {
            p.layout.lines().take(p.lines()).filter_map(move |line| {
                let (m, r) = (line.metrics(), line.text_range());
                let hidden = view.is_some_and(|(a, b)| p.top + m.block_max_coord < a || p.top + m.block_min_coord > b);
                (!hidden).then_some(FieldLine { top: p.top, range: p.start + r.start..p.start + r.end, line })
            })
        })
    }
}

fn common<'a>(pairs: impl Iterator<Item = (&'a u8, &'a u8)>) -> usize {
    pairs.take_while(|(a, b)| a == b).count()
}
