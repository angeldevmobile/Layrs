use std::collections::{BTreeMap, HashMap};

use taffy::prelude::*;
use taffy::{Layout, compute_leaf_layout};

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
    pub range: Option<(usize, usize)>,
    pub viewport: Rect,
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
        self.range = None;
        self.rebuild();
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

    fn max_scroll(&self) -> f64 {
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
        let input_width = self.theme.input_width;

        let mut measured = Vec::with_capacity(rows.len());
        for &(index, row) in &rows {
            let Some(row_node) = self.node(row) else { continue };
            let layout_node = row_node.layout_node;
            let width = Dimension::length(viewport.w);
            if self.taffy.style(layout_node).expect("taffy style").size.width != width {
                let mut style = self.taffy.style(layout_node).expect("taffy style").clone();
                style.size.width = width;
                self.taffy.set_style(layout_node, style).expect("taffy style");
            }
            let nodes = &mut self.nodes;
            let available = Size { width: AvailableSpace::Definite(viewport.w), height: AvailableSpace::MaxContent };
            self.taffy
                .compute_layout_with_measure(layout_node, available, |inputs, _, nid, style| {
                    let n = nid.and_then(|nid| nodes.get_mut(*nid as usize)).and_then(Option::as_mut);
                    compute_leaf_layout(inputs, style, |_, _| 0.0, |known, avail| match n {
                        Some(n) => measure_text(n, known, avail, input_width),
                        None => Size::ZERO,
                    })
                })
                .expect("taffy layout");
            let rl = self.taffy.layout(layout_node).expect("layout");
            measured.push((index, row, rl.size.height + rl.margin.top + rl.margin.bottom, rl.margin.top));
        }

        let node = self.node_mut(id).unwrap();
        let list = node.list.as_mut().unwrap();
        list.viewport = viewport;
        for &(index, _, height, _) in &measured {
            list.measure(index, height);
        }
        list.adapt_estimate();
        let target = if list.pinned_end { f64::INFINITY } else { list.position() };
        list.set_position(target);
        let pos = list.position();
        let anchor_top = list.top(list.anchor.0);
        let placements: Vec<(NodeId, f32)> = measured
            .iter()
            .map(|&(index, row, _, margin_top)| {
                let y = viewport.y as f64 + (list.top(index) - anchor_top) - list.anchor.1 + margin_top as f64;
                (row, y as f32)
            })
            .collect();
        let range = list.wanted_range();
        let new_range = list.range != Some(range);
        list.range = Some(range);
        let total = list.total();
        let info = [0.0, pos as f32, viewport.w, viewport.h];
        if let Some(sc) = node.scroller.as_mut() {
            sc.viewport = viewport;
            sc.content = [viewport.w, (total as f32).max(viewport.h)];
            sc.offset = [0.0, pos as f32];
            if sc.reported != Some(info) {
                sc.reported = Some(info);
                self.events.push(Event::Scroll(id, info));
            }
        }
        if new_range {
            self.awaiting_reply = true;
            self.events.push(Event::ListRange(id, range.0, range.1));
        }
        for (row, y) in placements {
            self.place(row, viewport.x, y);
        }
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
}
