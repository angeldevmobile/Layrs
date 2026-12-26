use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering};

use layrs_style::{TextAlign, TextProps};
use parley::Line;
use parley::{Affinity, BoundingBox, Cluster, Cursor, Selection as Local};

use crate::{TextEngine, TextLayout, break_lines};

const PIECE: usize = if cfg!(test) { 40 } else { 1024 };
const LONG: usize = 4 * PIECE;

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
    soft: bool,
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
            soft: false,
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

    fn row(&self) -> f32 {
        self.layout.get(0).map_or(0.0, |l| l.metrics().block_max_coord - l.metrics().block_min_coord)
    }

    fn height_at(&mut self, width: f32) -> f32 {
        if let Some((_, h)) = self.heights.iter().find(|(w, _)| *w == width) {
            return *h;
        }
        if self.broken.is_none_or(|(w, _)| w != Some(width)) {
            self.fit(Some(width), TextAlign::Start);
        }
        let h = self.height();
        if self.heights.len() == 4 {
            self.heights.remove(0);
        }
        self.heights.push((width, h));
        h
    }

    fn starts(&self) -> Vec<usize> {
        self.layout.lines().take(self.lines()).map(|l| l.text_range().start).collect()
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
    pub line: Line<'a, crate::Ink>,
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
    cut: Option<f32>,
}

fn ltr(text: &str) -> bool {
    text.is_ascii()
        || !text.chars().any(|c| {
            matches!(c as u32, 0x590..=0x8ff | 0x200f | 0x202a..=0x202e | 0x2066..=0x2069 | 0xfb1d..=0xfdff | 0xfe70..=0xfeff
                | 0x10800..=0x10fff | 0x1e800..=0x1efff)
        })
}

fn word_char(c: Option<char>) -> bool {
    c.is_some_and(char::is_alphanumeric)
}

fn cuts(text: &str, starts: &[usize]) -> Vec<usize> {
    let clean = |at: usize| {
        let before = text[..at].chars().next_back();
        if before.is_some_and(char::is_whitespace) { 2 } else { !(word_char(before) && word_char(text[at..].chars().next())) as u8 }
    };
    let (mut out, mut from) = (Vec::new(), 0);
    while text.len() - from > 2 * PIECE {
        let near = starts.partition_point(|s| *s < from + PIECE / 2);
        let far = starts.partition_point(|s| *s <= from + PIECE * 3 / 2).max(near + 1);
        let options = starts.get(near..far.min(starts.len())).unwrap_or_default().iter().copied().filter(|s| *s > from && *s < text.len());
        let Some(best) = options.max_by_key(|s| (clean(*s), std::cmp::Reverse(s.abs_diff(from + PIECE)))) else { break };
        out.push(best);
        from = best;
    }
    out
}

fn pieces(engine: &mut TextEngine, text: &str, cuts: &[usize], props: &TextProps, soft: bool) -> Vec<Paragraph> {
    let ends = cuts.iter().copied().chain([text.len()]);
    let mut from = 0;
    ends.map(|end| {
        let mut p = Paragraph::new(engine, &text[from..end], props);
        p.soft = soft || end < text.len();
        from = end;
        p
    })
    .collect()
}

fn slice(engine: &mut TextEngine, mut whole: Paragraph, text: &str, props: &TextProps, width: Option<f32>, align: TextAlign) -> Vec<Paragraph> {
    if width.is_some() && align == TextAlign::Start && text.len() > LONG && ltr(text) {
        whole.fit(width, align);
        let cuts = cuts(text, &whole.starts());
        if !cuts.is_empty() {
            return pieces(engine, text, &cuts, props, false);
        }
    }
    vec![whole]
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

    #[cfg(test)]
    pub fn pieces(&self) -> usize {
        self.paragraphs.iter().filter(|p| p.soft).count()
    }

    pub fn line_count(&self) -> usize {
        self.paragraphs.last().map_or(0, |p| p.line + p.lines())
    }

    pub fn update(&mut self, engine: &mut TextEngine, text: String, props: &TextProps, width: Option<f32>, align: TextAlign) {
        if self.props.as_ref() != Some(props) || self.paragraphs.is_empty() {
            self.paragraphs = split(&text).map(|p| Paragraph::new(engine, p, props)).collect();
            self.props = Some(props.clone());
        } else if text == self.text {
            self.fit(engine, width, align);
            return;
        } else {
            self.edit(engine, &text, width, align);
        }
        self.text = text;
        self.version = VERSION.fetch_add(1, Ordering::Relaxed);
        self.fit(engine, width, align);
    }

    fn touched(&self, head: usize, tail: usize) -> Range<usize> {
        let mut first = self.at(head);
        if self.continues(first) && self.paragraphs[first].layout.get(0).is_none_or(|l| head <= self.paragraphs[first].start + l.text_range().end) {
            first -= 1;
        }
        first..self.at(self.text.len() - tail) + 1
    }

    fn edit(&mut self, engine: &mut TextEngine, text: &str, width: Option<f32>, align: TextAlign) {
        if self.cut != width {
            self.join(engine);
        }
        let (old, new) = (self.text.as_bytes(), text.as_bytes());
        let head = common(old.iter().zip(new));
        let tail = common(old[head..].iter().rev().zip(new[head..].iter().rev()));
        let moved = |at: usize| text.len() - (self.text.len() - at);
        let mut range = self.touched(head, tail);
        let after = self.paragraphs.get(range.end).map_or(self.text.len(), |p| p.start);
        let left_to_right = ltr(&text[self.paragraphs[range.start].start..moved(after)]);
        if !left_to_right {
            self.join(engine);
            range = self.touched(head, tail);
        } else if let Some(width) = width {
            for i in range.clone().rev() {
                self.divide(engine, i, width, align);
            }
            self.place();
            range = self.touched(head, tail);
        }
        let props = self.props.clone().unwrap();
        let shape = |engine: &mut TextEngine, text: &str| {
            let whole = Paragraph::new(engine, text, &props);
            slice(engine, whole, text, &props, width, align)
        };
        let Range { start: first, end: mut last } = range;
        let moved = |at: usize| text.len() - (self.text.len() - at);
        let mut at = self.paragraphs[first].start;
        let mut to = moved(self.paragraphs.get(last).map_or(self.text.len(), |p| p.start));
        let mut fresh = Vec::new();
        while let Some(end) = text[at..to].find('\n') {
            fresh.extend(shape(engine, &text[at..at + end + 1]));
            at += end + 1;
        }
        if !self.paragraphs[last - 1].soft {
            if at < to || last == self.paragraphs.len() {
                fresh.extend(shape(engine, &text[at..to]));
            }
        } else {
            while at < to {
                let next = &self.paragraphs[last];
                let end = to + next.len;
                let mut whole = Paragraph::new(engine, &text[at..end], &props);
                whole.fit(width, align);
                let starts = whole.starts();
                if starts.binary_search(&(to - at)).is_ok() {
                    let cuts = cuts(&text[at..to], &starts);
                    fresh.extend(pieces(engine, &text[at..to], &cuts, &props, true));
                    break;
                }
                last += 1;
                to = end;
                if !next.soft {
                    fresh.extend(slice(engine, whole, &text[at..to], &props, width, align));
                    break;
                }
                if let Some(cut) = cuts(&text[at..to], &starts).last().copied() {
                    let cuts = cuts(&text[at..at + cut], &starts);
                    fresh.extend(pieces(engine, &text[at..at + cut], &cuts, &props, true));
                    at += cut;
                }
            }
        }
        self.paragraphs.splice(first..last, fresh);
        self.cut = width;
    }

    fn divide(&mut self, engine: &mut TextEngine, i: usize, width: f32, align: TextAlign) {
        let p = &self.paragraphs[i];
        if p.len <= LONG || p.soft || self.continues(i) {
            return;
        }
        let whole = self.paragraphs.remove(i);
        let text = &self.text[whole.start..whole.start + whole.len];
        let made = slice(engine, whole, text, self.props.as_ref().unwrap(), Some(width), align);
        self.paragraphs.splice(i..i, made);
        self.cut = Some(width);
    }

    fn join(&mut self, engine: &mut TextEngine) {
        let mut i = 0;
        while i < self.paragraphs.len() {
            if self.paragraphs[i].soft {
                let end = i + self.paragraphs[i..].iter().take_while(|p| p.soft).count();
                let (from, last) = (self.paragraphs[i].start, &self.paragraphs[end]);
                let text = &self.text[from..last.start + last.len];
                let mut whole = Paragraph::new(engine, text, self.props.as_ref().unwrap());
                whole.start = from;
                self.paragraphs.splice(i..=end, [whole]);
            }
            i += 1;
        }
    }

    fn continues(&self, i: usize) -> bool {
        i > 0 && self.paragraphs[i - 1].soft
    }

    fn splits_word(&self, i: usize) -> bool {
        let at = self.paragraphs.get(i).map_or(0, |p| p.start);
        self.continues(i) && word_char(self.text[..at].chars().next_back()) && word_char(self.text[at..].chars().next())
    }

    fn place(&mut self) {
        let mut start = 0;
        for p in &mut self.paragraphs {
            p.start = start;
            start += p.len;
        }
    }

    pub fn fit(&mut self, engine: &mut TextEngine, width: Option<f32>, align: TextAlign) {
        if self.cut != width {
            self.join(engine);
            self.cut = width;
        }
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

    pub fn height_at(&mut self, engine: &mut TextEngine, width: f32, enough: f32) -> f32 {
        if self.cut != Some(width) && self.paragraphs.iter().any(|p| p.soft) {
            let least: f32 = self.paragraphs.iter_mut().map(|p| p.height_at(width) - if p.soft { p.row() } else { 0.0 }).sum();
            if least >= enough {
                return least;
            }
            self.join(engine);
        }
        self.paragraphs.iter_mut().map(|p| p.height_at(width)).sum()
    }

    fn at(&self, index: usize) -> usize {
        self.paragraphs.partition_point(|p| p.start <= index).saturating_sub(1)
    }

    fn find(&self, at: Caret) -> usize {
        let i = self.at(at.index);
        let before = at.affinity == Affinity::Upstream && self.continues(i) && self.paragraphs[i].start == at.index;
        i - before as usize
    }

    fn at_y(&self, y: f32) -> usize {
        self.paragraphs.partition_point(|p| p.top <= y).saturating_sub(1)
    }

    fn global(&self, p: usize, c: Cursor) -> Caret {
        let at = &self.paragraphs[p];
        if c.index() >= at.len && p + 1 < self.paragraphs.len() {
            let affinity = if at.soft { c.affinity() } else { Affinity::Downstream };
            return Caret { index: at.start + at.len, affinity };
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
        let at = Caret { index, affinity };
        let p = self.find(at);
        self.global(p, self.paragraphs[p].local(at))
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
        let (mut anchor, mut focus) = (self.global(p, s.anchor()), self.global(p, s.focus()));
        if anchor.index == self.paragraphs[p].start && self.splits_word(p) {
            anchor = self.caret(self.previous_word(anchor));
        }
        let mut next = p + 1;
        while self.splits_word(next) && focus.index == self.paragraphs[next].start {
            let at = &self.paragraphs[next];
            let end = Cluster::from_byte_index(&at.layout, 0).and_then(|c| c.next_logical_word()).map_or(at.len, |c| c.text_range().start);
            focus = self.caret_with(at.start + end, Affinity::Upstream);
            next += 1;
        }
        Selection { base: (anchor != focus).then_some((anchor, focus, Unit::Word)), ..Selection::new(anchor, focus) }
    }

    pub fn paragraph_at(&self, y: f32) -> Selection {
        if self.paragraphs.is_empty() {
            return Selection::default();
        }
        let mut first = self.locate(y).0;
        let last = first + self.paragraphs[first..].iter().take_while(|p| p.soft).count();
        while self.continues(first) {
            first -= 1;
        }
        let p = &self.paragraphs[last];
        let end = p.start + p.len - p.ends as usize;
        let affinity = if p.ends { Affinity::Downstream } else { Affinity::Upstream };
        let (anchor, focus) = (self.caret(self.paragraphs[first].start), self.caret_with(end, affinity));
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
        let i = self.find(s.focus);
        let p = &self.paragraphs[i];
        if word && (p.soft || self.continues(i)) {
            return s.to(self.word_step(s.focus, right), extend);
        }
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
        } else if self.continues(i) {
            Caret { index: p.start, affinity: Affinity::Upstream }
        } else {
            self.caret(p.start - 1)
        };
        s.to(to, extend)
    }

    fn word_step(&self, mut at: Caret, right: bool) -> Caret {
        let cluster = |index: usize| {
            let i = self.at(index);
            let p = &self.paragraphs[i];
            let inside = index == p.start && self.splits_word(i);
            Cluster::from_byte_index(&p.layout, index - p.start).map(|c| (c.is_word_boundary() && !inside, c.is_space_or_nbsp()))
        };
        loop {
            let next = self.step(at.into(), right, false, false).focus;
            if next == at {
                return at;
            }
            at = next;
            let (Some((_, space)), Some((word, blank))) = (at.index.checked_sub(1).and_then(cluster), cluster(at.index)) else {
                return at;
            };
            if word && !if right { space } else { blank } {
                return at;
            }
        }
    }

    fn blank(&self, index: usize) -> bool {
        self.text[index..].chars().next().is_some_and(char::is_whitespace)
    }

    pub fn previous_word(&self, at: Caret) -> usize {
        if self.paragraphs.is_empty() {
            return 0;
        }
        let mut i = self.find(at);
        let mut c = self.paragraphs[i].local(at);
        loop {
            let p = &self.paragraphs[i];
            if let [Some(last), None] = c.logical_clusters(&p.layout)
                && last.is_word_boundary()
                && (last.text_range().start > 0 || !self.splits_word(i))
                && !self.blank(p.start + last.text_range().start)
            {
                return p.start + last.text_range().start;
            }
            let to = c.previous_logical_word(&p.layout).index();
            if i == 0 || to < c.index() && !self.blank(p.start + to) && (to > 0 || !self.splits_word(i)) {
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
            if p.len == 0 || !self.blank(p.start) && !self.splits_word(i) {
                return p.start;
            }
            c = p.local(self.caret(p.start));
        }
    }

    pub fn erase_back(&self, at: Caret, word: bool) -> Option<Range<usize>> {
        if word {
            return Some(self.previous_word(at)..at.index);
        }
        let p = self.paragraphs.get(self.at(at.index.checked_sub(1)?))?;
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
        let i = self.find(at);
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
        let i = self.find(s.focus);
        let p = &self.paragraphs[i];
        let local = Local::from(p.local(s.focus));
        let moved = if end { local.line_end(&p.layout, false) } else { local.line_start(&p.layout, false) };
        s.to(self.global(i, moved.focus()), extend)
    }

    pub fn caret_box(&self, at: Caret, width: f32) -> BoundingBox {
        let Some(p) = self.paragraphs.get(self.find(at)) else { return BoundingBox::default() };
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
