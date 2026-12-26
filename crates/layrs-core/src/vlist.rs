use std::collections::{BTreeMap, HashMap};

use taffy::prelude::*;
use taffy::{Layout, compute_leaf_layout};

use crate::edit::Key;
use crate::tree::{Event, NodeId, Rect};
use crate::{Ui, measure_text};

struct Fenwick {
    tree: Vec<f64>,
}

impl Fenwick {
    fn build(values: impl Iterator<Item = f64>) -> Self {
        let mut tree: Vec<f64> = std::iter::once(0.0).chain(values).collect();
        let n = tree.len();
        for i in 1..n {
            let parent = i + (i.isolate_lowest_one());
            if parent < n {
                tree[parent] += tree[i];
            }
        }
        Fenwick { tree }
    }

    fn len(&self) -> usize {
        self.tree.len() - 1
    }

    fn add(&mut self, index: usize, delta: f64) {
        let mut i = index + 1;
        while i < self.tree.len() {
            self.tree[i] += delta;
            i += i.isolate_lowest_one();
        }
    }

    fn prefix(&self, end: usize) -> f64 {
        let mut i = end.min(self.len());
        let mut sum = 0.0;
        while i > 0 {
            sum += self.tree[i];
            i -= i.isolate_lowest_one();
        }
        sum
    }

    fn find(&self, pos: f64) -> usize {
        let n = self.len();
        if n == 0 {
            return 0;
        }
        let mut index = 0;
        let mut rest = pos;
        let mut step = 1usize << (usize::BITS - 1 - n.leading_zeros());
        while step > 0 {
            let next = index + step;
            if next <= n && self.tree[next] <= rest {
                index = next;
                rest -= self.tree[next];
            }
            step >>= 1;
        }
        index.min(n - 1)
    }
}

pub struct VList {
    pub count: usize,
    pub gap: f32,
    pub estimate: f32,
    pub overscan: f32,
    auto_estimate: bool,
    heights: Vec<f32>,
    sums: Fenwick,
    pub anchor: (usize, f64),
    pub pinned_end: bool,
    pub rows: BTreeMap<usize, NodeId>,
    pub slots: HashMap<NodeId, usize>,
    pub range: Option<(usize, usize, Option<usize>)>,
    pub viewport: Rect,
    pub last_focus: Option<usize>,
    pub content_w: f32,
}

impl Default for VList {
    fn default() -> Self {
        let mut list = VList {
            count: 0,
            gap: 0.0,
            estimate: 40.0,
            overscan: 200.0,
            auto_estimate: true,
            heights: Vec::new(),
            sums: Fenwick::build(std::iter::empty()),
            anchor: (0, 0.0),
            pinned_end: false,
            rows: BTreeMap::new(),
            slots: HashMap::new(),
            range: None,
            viewport: Rect::default(),
            last_focus: None,
            content_w: 0.0,
        };
        list.rebuild();
        list
    }
}

impl VList {
    fn pitch(&self, i: usize) -> f64 {
        let h = self.heights[i];
        (if h.is_nan() { self.estimate } else { h }) as f64 + self.gap as f64
    }

    fn rebuild(&mut self) {
        self.heights.resize(self.count, f32::NAN);
        self.sums = Fenwick::build((0..self.count).map(|i| self.pitch(i)));
    }

    pub fn configure(&mut self, count: usize, gap: f32, estimate: Option<f32>, overscan: f32) {
        self.gap = gap.max(0.0);
        self.overscan = overscan.max(0.0);
        if let Some(e) = estimate {
            self.estimate = e.max(1.0);
            self.auto_estimate = false;
        }
        self.reset(count, &[]);
    }

    pub fn reset(&mut self, count: usize, kept: &[(NodeId, usize)]) {
        let anchor_row = self.rows.get(&self.anchor.0).copied();
        let focus_row = self.last_focus.and_then(|i| self.rows.get(&i).copied());
        let old_heights = std::mem::take(&mut self.heights);
        self.count = count;
        self.heights = vec![f32::NAN; count];
        self.rows.clear();
        let old_slots = std::mem::take(&mut self.slots);
        for &(node, index) in kept {
            if index >= count {
                continue;
            }
            if let Some(&old) = old_slots.get(&node) {
                self.heights[index] = old_heights.get(old).copied().unwrap_or(f32::NAN);
            }
            self.rows.insert(index, node);
            self.slots.insert(node, index);
        }
        match anchor_row.and_then(|node| self.slots.get(&node)) {
            Some(&index) => self.anchor.0 = index,
            None => self.anchor = (self.anchor.0.min(count.saturating_sub(1)), self.anchor.1),
        }
        self.last_focus = focus_row.and_then(|node| self.slots.get(&node).copied());
        self.content_w = 0.0;
        self.range = None;
        self.rebuild();
    }

    pub fn forget_width(&mut self) {
        self.content_w = 0.0;
    }

    pub fn slot(&mut self, node: NodeId, index: usize) {
        if index >= self.count {
            return;
        }
        if let Some(old) = self.slots.insert(node, index) {
            self.rows.remove(&old);
        }
        if let Some(previous) = self.rows.insert(index, node).filter(|p| *p != node) {
            self.slots.remove(&previous);
        }
    }

    pub fn forget(&mut self, node: NodeId) {
        if let Some(index) = self.slots.remove(&node) {
            self.rows.remove(&index);
        }
    }

    fn top(&self, i: usize) -> f64 {
        self.sums.prefix(i)
    }

    pub fn total(&self) -> f64 {
        (self.sums.prefix(self.count) - if self.count > 0 { self.gap as f64 } else { 0.0 }).max(0.0)
    }

    pub fn max_scroll(&self) -> f64 {
        (self.total() - self.viewport.h as f64).max(0.0)
    }

    pub fn position(&self) -> f64 {
        if self.count == 0 { 0.0 } else { self.top(self.anchor.0) + self.anchor.1 }
    }

    pub fn set_position(&mut self, pos: f64) -> bool {
        let before = self.position();
        let pos = if pos.is_nan() { 0.0 } else { pos.clamp(0.0, self.max_scroll()) };
        let i = self.sums.find(pos);
        self.anchor = (i, pos - self.top(i));
        (self.position() - before).abs() > 0.01
    }

    fn measure(&mut self, index: usize, height: f32) {
        let old = self.heights[index];
        if old.is_nan() || (old - height).abs() > 0.01 {
            let before = self.pitch(index);
            self.heights[index] = height;
            self.sums.add(index, self.pitch(index) - before);
        }
    }

    fn adapt_estimate(&mut self) {
        if !self.auto_estimate {
            return;
        }
        let known: Vec<f32> = self.rows.keys().map(|i| self.heights[*i]).filter(|h| !h.is_nan()).collect();
        if known.is_empty() {
            return;
        }
        self.auto_estimate = false;
        self.estimate = known.iter().sum::<f32>() / known.len() as f32;
        self.sums = Fenwick::build((0..self.count).map(|i| self.pitch(i)));
    }

    fn wanted_range(&self) -> (usize, usize) {
        if self.count == 0 {
            return (0, 0);
        }
        let pos = self.position();
        let start = self.sums.find((pos - self.overscan as f64).max(0.0));
        let end = self.sums.find(pos + self.viewport.h as f64 + self.overscan as f64) + 1;
        (start, end.min(self.count))
    }
}

impl Ui {
    pub(crate) fn place_list(&mut self, id: NodeId, l: &Layout) {
        let node = self.node(id).unwrap();
        let rect = node.rect;
        let viewport = Rect {
            x: rect.x + l.border.left + l.padding.left,
            y: rect.y + l.border.top + l.padding.top,
            w: (rect.w - l.border.left - l.border.right - l.padding.left - l.padding.right).max(0.0),
            h: (rect.h - l.border.top - l.border.bottom - l.padding.top - l.padding.bottom).max(0.0),
        };
        let rows: Vec<(usize, NodeId)> = node.list.as_ref().unwrap().rows.iter().map(|(i, n)| (*i, *n)).collect();
        let focused = self.focus.node.and_then(|f| self.list_row(f)).filter(|(l, _)| *l == id).map(|(_, i)| i);

        let horizontal = node.scroller.is_some_and(|sc| sc.axes[0]);
        let mut wide = if horizontal { node.list.as_ref().unwrap().content_w.max(viewport.w) } else { viewport.w };
        let mut measured = self.measure_rows(&rows, viewport.w, horizontal.then_some(wide));
        if horizontal {
            let widest = measured.iter().map(|m| m.4).fold(wide, f32::max);
            if widest > wide + 0.5 {
                wide = widest;
                measured = self.measure_rows(&rows, viewport.w, Some(wide));
            }
        }

        let node = self.node_mut(id).unwrap();
        let ox = match node.scroller {
            Some(sc) if horizontal => sc.offset[0].clamp(0.0, (wide - viewport.w).max(0.0)),
            _ => 0.0,
        };
        let list = node.list.as_mut().unwrap();
        list.viewport = viewport;
        if horizontal {
            list.content_w = wide;
        }
        for &(index, _, height, _, _) in &measured {
            list.measure(index, height);
        }
        list.adapt_estimate();
        let target = if list.pinned_end { f64::INFINITY } else { list.position() };
        list.set_position(target);
        let pos = list.position();
        let anchor_top = list.top(list.anchor.0);
        let placements: Vec<(NodeId, f32)> = measured
            .iter()
            .map(|&(index, row, _, margin_top, _)| {
                let y = viewport.y as f64 + (list.top(index) - anchor_top) - list.anchor.1 + margin_top as f64;
                (row, y as f32)
            })
            .collect();
        let (start, end) = list.wanted_range();
        let range = (start, end, focused.filter(|i| *i < start || *i >= end));
        let new_range = list.range != Some(range);
        list.range = Some(range);
        let total = list.total();
        let info = [ox, pos as f32, viewport.w, viewport.h];
        if let Some(sc) = node.scroller.as_mut() {
            sc.viewport = viewport;
            sc.content = [if horizontal { wide } else { viewport.w }, (total as f32).max(viewport.h)];
            sc.offset = [ox, pos as f32];
            if sc.reported != Some(info) {
                sc.reported = Some(info);
                self.events.push(Event::Scroll(id, info));
            }
        }
        if new_range {
            self.awaiting_reply = true;
            self.events.push(Event::ListRange(id, range.0, range.1, range.2));
        }
        for (row, y) in placements {
            self.place(row, viewport.x - ox, y);
        }
    }

    fn measure_rows(&mut self, rows: &[(usize, NodeId)], view_w: f32, wide: Option<f32>) -> Vec<(usize, NodeId, f32, f32, f32)> {
        let input_width = self.theme.input_width;
        let mut measured = Vec::with_capacity(rows.len());
        for &(index, row) in rows {
            let Some(row_node) = self.node(row) else { continue };
            let layout_node = row_node.layout_node;
            let (width, min_width, available) = match wide {
                Some(w) => (Dimension::auto(), LengthPercentageAuto::length(w), AvailableSpace::MaxContent),
                None => (Dimension::length(view_w), LengthPercentageAuto::auto(), AvailableSpace::Definite(view_w)),
            };
            let current = self.taffy.style(layout_node).expect("taffy style");
            if current.size.width != width || current.min_size.width != min_width {
                let mut style = current.clone();
                style.size.width = width;
                style.min_size.width = min_width;
                self.taffy.set_style(layout_node, style).expect("taffy style");
            }
            let (nodes, engine) = (&mut self.nodes, &mut self.text);
            let available = Size { width: available, height: AvailableSpace::MaxContent };
            self.taffy
                .compute_layout_with_measure(layout_node, available, |inputs, _, nid, style| {
                    let n = nid.and_then(|nid| nodes.get_mut(*nid as usize)).and_then(Option::as_deref_mut);
                    compute_leaf_layout(inputs, style, |_, _| 0.0, |known, avail| match n {
                        Some(n) => measure_text(n, engine, known, avail, input_width),
                        None => Size::ZERO,
                    })
                })
                .expect("taffy layout");
            let rl = self.taffy.layout(layout_node).expect("layout");
            measured.push((index, row, rl.size.height + rl.margin.top + rl.margin.bottom, rl.margin.top, rl.size.width));
        }
        measured
    }

    pub(crate) fn list_mut(&mut self, id: NodeId) -> Option<&mut VList> {
        self.node_mut(id)?.list.as_deref_mut()
    }

    pub(crate) fn list_shift(&mut self, id: NodeId, delta: f32) -> bool {
        let Some(list) = self.list_mut(id) else { return false };
        list.pinned_end = false;
        let pos = list.position() + delta as f64;
        list.set_position(pos)
    }

    pub(crate) fn list_set(&mut self, id: NodeId, pos: f64) -> bool {
        let Some(list) = self.list_mut(id) else { return false };
        let moved = list.set_position(pos);
        list.pinned_end = pos.is_infinite() || pos >= list.max_scroll() && list.max_scroll() > 0.0;
        moved
    }

    pub(crate) fn list_scroll_to_index(&mut self, id: NodeId, index: usize) {
        if self.layout_dirty {
            self.layout();
        }
        let Some(list) = self.list_mut(id) else { return };
        list.pinned_end = false;
        let pos = list.top(index.min(list.count.saturating_sub(1)));
        list.set_position(pos);
        self.layout_dirty = true;
    }

    fn list_row(&self, id: NodeId) -> Option<(NodeId, usize)> {
        let mut at = id;
        loop {
            let parent = self.node(at)?.parent?;
            if let Some(index) = self.node(parent)?.list.as_ref().and_then(|l| l.slots.get(&at)) {
                return Some((parent, *index));
            }
            at = parent;
        }
    }

    fn row_focus(&self, list: NodeId, index: usize) -> Option<Option<NodeId>> {
        let row = *self.node(list)?.list.as_ref()?.rows.get(&index)?;
        Some(self.group_members(row).first().copied())
    }

    pub(crate) fn remember_list_row(&mut self, id: NodeId) {
        if let Some((list, index)) = self.list_row(id)
            && let Some(l) = self.list_mut(list)
        {
            l.last_focus = Some(index);
        }
    }

    pub(crate) fn list_entry(&self, id: NodeId) -> Option<NodeId> {
        let node = self.node(id)?;
        let list = node.list.as_ref()?;
        if let Some(f) = self.focus.node.filter(|f| self.list_row(*f).is_some_and(|(l, _)| l == id)) {
            return Some(f);
        }
        if let Some(Some(f)) = list.last_focus.and_then(|i| self.row_focus(id, i)) {
            return Some(f);
        }
        let view = list.viewport;
        list.rows
            .iter()
            .filter(|(_, row)| self.node(**row).is_some_and(|r| r.rect.y + r.rect.h > view.y && r.rect.y < view.y + view.h))
            .find_map(|(i, _)| self.row_focus(id, *i).flatten())
    }

    pub(crate) fn move_in_list(&mut self, id: NodeId, key: Key) -> bool {
        let Some((list_id, index)) = self.list_row(id) else { return false };
        let list = self.node(list_id).unwrap().list.as_ref().unwrap();
        let last = list.count.saturating_sub(1);
        let page = |dir: f64| {
            let y = list.top(index) + dir * list.viewport.h.max(1.0) as f64;
            list.sums.find(y.clamp(0.0, list.total())).min(last)
        };
        let target = match key {
            Key::Up => index.saturating_sub(1),
            Key::Down => (index + 1).min(last),
            Key::Home => 0,
            Key::End => last,
            Key::PageUp => page(-1.0).min(index.saturating_sub(1)),
            Key::PageDown => page(1.0).max(index + 1).min(last),
            _ => return false,
        };
        if target != index {
            self.list_target = Some(Target { list: list_id, index: target, forward: target > index });
            self.reach_list_target();
        }
        true
    }

    pub(crate) fn reach_list_target(&mut self) {
        let Some(Target { list, mut index, forward }) = self.list_target else { return };
        let Some(count) = self.node(list).and_then(|n| n.list.as_ref()).map(|l| l.count) else {
            self.list_target = None;
            return;
        };
        loop {
            match self.row_focus(list, index) {
                Some(Some(row)) => {
                    self.list_target = None;
                    self.focus(Some(row));
                    return;
                }
                Some(None) if forward && index + 1 < count => index += 1,
                Some(None) if !forward && index > 0 => index -= 1,
                Some(None) => {
                    self.list_target = None;
                    return;
                }
                None => break,
            }
        }
        self.list_target = Some(Target { list, index, forward });
        let l = self.list_mut(list).unwrap();
        let (top, bottom) = (l.top(index), l.top(index) + l.pitch(index));
        let pos = l.position();
        let view = l.viewport.h as f64;
        let wanted = if top < pos { top } else if bottom > pos + view { bottom - view } else { pos };
        l.pinned_end = false;
        if l.set_position(wanted) {
            self.layout_dirty = true;
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Target {
    list: NodeId,
    index: usize,
    forward: bool,
}
