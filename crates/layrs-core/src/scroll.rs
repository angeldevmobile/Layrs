use taffy::Layout;

use layrs_style::ScrollbarShow;

use crate::tree::{Node, NodeId, ROOT, Rect};
use crate::Ui;

const INSET: f32 = 2.0;
const HIT_EXTRA: f32 = 8.0;
const PAGE: f32 = 0.9;

pub(crate) struct Drag {
    pub id: NodeId,
    axis: usize,
    grab: f32,
}

fn along(r: Rect, axis: usize) -> (f32, f32) {
    if axis == 0 { (r.x, r.w) } else { (r.y, r.h) }
}

pub fn scrollbar(node: &Node, axis: usize, min_thumb: f32) -> Option<(Rect, Rect)> {
    let sc = node.scroller?;
    let bar = node.style.scrollbar.size;
    if node.style.scrollbar.show == ScrollbarShow::Never {
        return None;
    }
    let max = sc.max(axis);
    if max <= 0.0 {
        return None;
    }
    let v = sc.viewport;
    let corner = if sc.max(1 - axis) > 0.0 { bar + INSET } else { 0.0 };
    let track = if axis == 1 {
        Rect { x: v.x + v.w - bar - INSET, y: v.y + INSET, w: bar, h: v.h - 2.0 * INSET - corner }
    } else {
        Rect { x: v.x + INSET, y: v.y + v.h - bar - INSET, w: v.w - 2.0 * INSET - corner, h: bar }
    };
    let (start, len) = along(track, axis);
    let view = along(v, axis).1;
    let thumb_len = (len * view / sc.content[axis]).max(min_thumb).min(len);
    let pos = start + (len - thumb_len) * sc.offset[axis] / max;
    let thumb = if axis == 1 { Rect { y: pos, h: thumb_len, ..track } } else { Rect { x: pos, w: thumb_len, ..track } };
    Some((track, thumb))
}

fn hit_area(track: Rect, axis: usize) -> Rect {
    if axis == 1 {
        let hit = track.w + INSET + HIT_EXTRA;
        Rect { x: track.x + track.w + INSET - hit, w: hit, ..track }
    } else {
        let hit = track.h + INSET + HIT_EXTRA;
        Rect { y: track.y + track.h + INSET - hit, h: hit, ..track }
    }
}

impl Ui {
    pub(crate) fn measure_scroll(&mut self, id: NodeId, l: &Layout) -> [f32; 2] {
        let Some(node) = self.node(id) else { return [0.0; 2] };
        if node.scroller.is_none() {
            return [0.0; 2];
        }
        let mut extent = [0.0f32; 2];
        for child in &node.children {
            let Some(c) = self.node(*child) else { continue };
            let cl = self.taffy.layout(c.layout_node).expect("layout");
            extent[0] = extent[0].max(cl.location.x + cl.size.width + cl.margin.right);
            extent[1] = extent[1].max(cl.location.y + cl.size.height + cl.margin.bottom);
        }
        if node.multiline() {
            extent[1] = node.content.y - node.rect.y + crate::edit::text_height(node);
        }
        let rect = node.rect;
        let followed = node.extra.as_ref().and_then(|e| self.node(e.follow?)?.scroller).map(|s| s.offset[0]);
        let viewport = Rect {
            x: rect.x + l.border.left,
            y: rect.y + l.border.top,
            w: (rect.w - l.border.left - l.border.right).max(0.0),
            h: (rect.h - l.border.top - l.border.bottom).max(0.0),
        };
        let node = self.node_mut(id).unwrap();
        let sc = node.scroller.as_mut().unwrap();
        sc.viewport = viewport;
        sc.content = [
            (extent[0] - l.border.left + l.padding.right).max(viewport.w),
            (extent[1] - l.border.top + l.padding.bottom).max(viewport.h),
        ];
        if let Some(x) = followed {
            sc.offset[0] = x;
        }
        for axis in 0..2 {
            let max = sc.max(axis);
            sc.offset[axis] = if sc.pinned[axis] { max } else { sc.offset[axis].clamp(0.0, max) };
        }
        let info = [sc.offset[0], sc.offset[1], viewport.w, viewport.h];
        let offset = sc.offset;
        if sc.reported != Some(info) {
            sc.reported = Some(info);
            self.awaiting_reply |= sc.watched;
            self.events.push(crate::Event::Scroll(id, info));
        }
        offset
    }

    fn set_offset(&mut self, id: NodeId, axis: usize, value: f32) -> bool {
        let Some(sc) = self.node_mut(id).and_then(|n| n.scroller.as_mut()) else { return false };
        let value = value.clamp(0.0, sc.max(axis));
        sc.pinned[axis] = false;
        if (value - sc.offset[axis]).abs() < 0.01 {
            return false;
        }
        sc.offset[axis] = value;
        true
    }

    pub(crate) fn shift(&mut self, id: NodeId, axis: usize, delta: f32) -> bool {
        if delta == 0.0 {
            return false;
        }
        if axis == 1 && self.node(id).is_some_and(|n| n.list.is_some()) {
            return self.list_shift(id, delta);
        }
        let Some(sc) = self.node(id).and_then(|n| n.scroller) else { return false };
        self.set_offset(id, axis, sc.offset[axis] + delta)
    }

    fn set_absolute(&mut self, id: NodeId, axis: usize, value: f32) -> bool {
        if axis == 1 && self.node(id).is_some_and(|n| n.list.is_some()) {
            return self.list_set(id, value as f64);
        }
        self.set_offset(id, axis, value)
    }

    pub(crate) fn reposition(&mut self) {
        self.place(ROOT, 0.0, 0.0);
        if let Some((x, y)) = self.pointer {
            self.update_hover(x, y);
        }
        self.paint_dirty = true;
    }

    pub fn scroll_by(&mut self, dx: f32, dy: f32) -> bool {
        let Some((x, y)) = self.pointer else { return false };
        let path = self.hit_path(x, y);
        let wants = |sc: &crate::Scroller, axis: usize, d: f32| {
            d != 0.0 && sc.max(axis) > 0.0 && if d > 0.0 { sc.offset[axis] < sc.max(axis) } else { sc.offset[axis] > 0.0 }
        };
        let target = path.iter().rev().copied().find(|id| {
            self.node(*id).and_then(|n| n.scroller).is_some_and(|sc| wants(&sc, 0, dx) || wants(&sc, 1, dy))
        });
        let Some(id) = target else { return false };
        let moved = self.shift(id, 0, dx) | self.shift(id, 1, dy);
        if moved {
            self.reposition();
        }
        moved
    }

    pub fn scroll_to(&mut self, id: NodeId, x: Option<f32>, y: Option<f32>) {
        if self.layout_dirty {
            self.layout();
        }
        let mut moved = false;
        for (axis, v) in [(0, x), (1, y)] {
            if let Some(v) = v {
                moved |= self.set_absolute(id, axis, v);
                if let Some(sc) = self.node_mut(id).filter(|n| n.list.is_none()).and_then(|n| n.scroller.as_mut()) {
                    sc.pinned[axis] = v >= sc.max(axis) && sc.axes[axis];
                }
            }
        }
        if moved {
            self.reposition();
        }
    }

    pub(crate) fn scroll_into_view(&mut self, id: NodeId) {
        let mut current = self.node(id).and_then(|n| n.parent);
        while let Some(ancestor) = current {
            let Some(node) = self.node(ancestor) else { break };
            current = node.parent;
            let Some(sc) = node.scroller else { continue };
            let first_axis = if node.list.is_some() { 1 } else { 0 };
            let target = self.node(id).unwrap().rect;
            let mut moved = false;
            for axis in first_axis..2 {
                let (t0, tl) = along(target, axis);
                let (v0, vl) = along(sc.viewport, axis);
                let delta = if t0 < v0 || tl > vl {
                    t0 - v0
                } else if t0 + tl > v0 + vl {
                    t0 + tl - v0 - vl
                } else {
                    0.0
                };
                if delta != 0.0 {
                    moved |= self.shift(ancestor, axis, delta);
                }
            }
            if moved {
                self.reposition();
            }
        }
    }

    pub(crate) fn scrollbar_pointer_down(&mut self) -> bool {
        let Some((x, y)) = self.pointer else { return false };
        for id in self.hovered.clone().into_iter().rev() {
            let Some(node) = self.node(id) else { continue };
            for axis in [1, 0] {
                let Some((track, thumb)) = scrollbar(node, axis, self.theme.scrollbar.min_thumb) else { continue };
                if !hit_area(track, axis).contains(x, y) {
                    continue;
                }
                let p = if axis == 0 { x } else { y };
                let (t0, tl) = along(thumb, axis);
                if p >= t0 && p < t0 + tl {
                    self.scroll_drag = Some(Drag { id, axis, grab: p - t0 });
                } else {
                    let sc = node.scroller.unwrap();
                    let page = along(sc.viewport, axis).1 * PAGE;
                    if self.shift(id, axis, if p < t0 { -page } else { page }) {
                        self.reposition();
                    }
                }
                self.paint_dirty = true;
                return true;
            }
        }
        false
    }

    pub(crate) fn scrollbar_drag(&mut self, x: f32, y: f32) -> bool {
        let Some(drag) = self.scroll_drag.as_ref() else { return false };
        let (id, axis, grab) = (drag.id, drag.axis, drag.grab);
        let Some(node) = self.node(id) else { return true };
        let Some((track, thumb)) = scrollbar(node, axis, self.theme.scrollbar.min_thumb) else { return true };
        let (start, len) = along(track, axis);
        let room = len - along(thumb, axis).1;
        let p = if axis == 0 { x } else { y };
        let max = node.scroller.unwrap().max(axis);
        let value = if room > 0.0 { (p - grab - start) / room * max } else { 0.0 };
        if self.set_absolute(id, axis, value) {
            self.reposition();
        }
        true
    }

    pub(crate) fn end_scrollbar_drag(&mut self) -> bool {
        let dragging = self.scroll_drag.take().is_some();
        if dragging {
            self.paint_dirty = true;
        }
        dragging
    }

    pub fn awaiting_reply(&self) -> bool {
        self.awaiting_reply
    }

    pub fn reply_received(&mut self) {
        self.awaiting_reply = false;
    }

    pub fn dragging_scrollbar(&self) -> Option<NodeId> {
        self.scroll_drag.as_ref().map(|d| d.id)
    }
}
