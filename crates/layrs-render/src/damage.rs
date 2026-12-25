use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::time::Instant;

use layrs_core::style::{Color, Edge};
use layrs_core::{Kind, Node, NodeId, ROOT, Rect, Ui, Visual};
use vello::kurbo::{Affine, Rect as KRect};

use crate::{clips, ink_bounds, intersect, node_transform, outside, scrollbar_alpha};

const MAX_RECTS: usize = 6;
const NEAR: f64 = 16.0;
const SCROLLBAR: NodeId = 1 << 62;
const CARET: NodeId = 1 << 61;

#[derive(Default)]
pub(crate) struct Damage {
    prev: HashMap<NodeId, (KRect, u64)>,
}

struct Walk<'a> {
    ui: &'a Ui,
    now: Instant,
    caret: bool,
    window: KRect,
    out: HashMap<NodeId, (KRect, u64)>,
}

impl Damage {
    pub(crate) fn update(&mut self, ui: &Ui, scale: f64, now: Instant) -> Vec<KRect> {
        let view = ui.node(ROOT).map(|n| n.rect).unwrap_or_default();
        let window = Affine::scale(scale).transform_rect_bbox(krect(view));
        let mut walk =
            Walk { ui, now, caret: ui.caret_visible(now), window, out: HashMap::with_capacity(self.prev.len()) };
        walk.node(ROOT, Affine::scale(scale), view, 1.0, 0);
        let next = walk.out;
        let mut changed = Vec::new();
        for (id, (rect, sig)) in &next {
            match self.prev.get(id) {
                Some((_, old)) if old == sig => {}
                Some((before, _)) => changed.extend([*before, *rect]),
                None => changed.push(*rect),
            }
        }
        changed.extend(self.prev.iter().filter(|(id, _)| !next.contains_key(id)).map(|(_, (r, _))| *r));
        self.prev = next;
        merge(changed, window)
    }
}

impl Walk<'_> {
    fn node(&mut self, id: NodeId, parent: Affine, view: Rect, opacity: f32, index: usize) {
        let Some(node) = self.ui.node(id) else { return };
        if !node.painted() || node.rect.w <= 0.0 && node.rect.h <= 0.0 || outside(node, view) {
            return;
        }
        let v = node.visual(self.now);
        let t = node_transform(node, &v, parent);
        let mut h = DefaultHasher::new();
        index.hash(&mut h);
        std::mem::discriminant(&node.kind).hash(&mut h);
        t.as_coeffs().map(f64::to_bits).hash(&mut h);
        for r in [node.rect, node.content, view] {
            rect_bits(r).hash(&mut h);
        }
        opacity.to_bits().hash(&mut h);
        visual_bits(&v, &mut h);
        self.content(id, node, &mut h);
        let bounds = t.transform_rect_bbox(krect(ink_bounds(node))).inflate(3.0, 3.0).intersect(self.window);
        self.out.insert(id, (bounds, h.finish()));
        let child_view = if clips(node) { intersect(view, node.rect) } else { view };
        for (i, child) in node.children.iter().enumerate() {
            self.node(*child, t, child_view, opacity * v.opacity, i);
        }
        if node.scroller.is_some() {
            self.scrollbars(id, node, t);
        }
        self.caret(id, node, t);
    }

    fn caret(&mut self, id: NodeId, node: &Node, t: Affine) {
        let (Some(edit), Some(layout)) = (&node.edit, &node.text_layout) else { return };
        if !self.caret || self.ui.focused() != Some(id) || !edit.selection.is_collapsed() {
            return;
        }
        let b = edit.selection.focus().geometry(layout, 1.5);
        let (y0, y1) = if b.y1 - b.y0 >= 1.0 { (b.y0, b.y1) } else { (0.0, layrs_core::line_height(node) as f64) };
        let (ox, oy) = layrs_core::text_offset(node);
        let x = b.x0.round() + ox as f64;
        let caret = KRect::new(x, y0 + oy as f64, x + 1.5, y1 + oy as f64);
        let mut h = DefaultHasher::new();
        t.as_coeffs().map(f64::to_bits).hash(&mut h);
        [caret.x0, caret.y0, caret.y1].map(f64::to_bits).hash(&mut h);
        color_bits(node.style.caret).hash(&mut h);
        let bounds = t.transform_rect_bbox(caret).inflate(2.0, 2.0).intersect(self.window);
        self.out.insert(id | CARET, (bounds, h.finish()));
    }

    fn content(&self, id: NodeId, node: &Node, h: &mut DefaultHasher) {
        node.text.hash(h);
        node.truncated.as_ref().map(|(w, _)| w.to_bits()).hash(h);
        node.text_layout.as_ref().map(|l| (l.width().to_bits(), l.height().to_bits())).hash(h);
        if let Some(edit) = &node.edit {
            let focused = self.ui.focused() == Some(id);
            focused.hash(h);
            (edit.selection.anchor().index(), edit.selection.focus().index()).hash(h);
            let (x, y) = layrs_core::text_offset(node);
            (x.to_bits(), y.to_bits()).hash(h);
        }
        if node.kind == Kind::Spinner {
            self.now.hash(h);
        }
    }

    fn scrollbars(&mut self, id: NodeId, node: &Node, t: Affine) {
        let Some(alpha) = scrollbar_alpha(self.ui, id, node) else { return };
        let mut h = DefaultHasher::new();
        alpha.to_bits().hash(&mut h);
        t.as_coeffs().map(f64::to_bits).hash(&mut h);
        let mut bounds: Option<KRect> = None;
        for axis in 0..2 {
            if let Some((_, thumb)) = layrs_core::scrollbar(node, axis, self.ui.theme().scrollbar.min_thumb) {
                rect_bits(thumb).hash(&mut h);
                let r = t.transform_rect_bbox(krect(thumb)).inflate(2.0, 2.0);
                bounds = Some(bounds.map_or(r, |b| b.union(r)));
            }
        }
        if let Some(b) = bounds {
            self.out.insert(id | SCROLLBAR, (b.intersect(self.window), h.finish()));
        }
    }
}

fn krect(r: Rect) -> KRect {
    KRect::new(r.x as f64, r.y as f64, (r.x + r.w) as f64, (r.y + r.h) as f64)
}

fn rect_bits(r: Rect) -> [u32; 4] {
    [r.x, r.y, r.w, r.h].map(f32::to_bits)
}

fn color_bits(c: Color) -> [u32; 4] {
    [c.r, c.g, c.b, c.a].map(f32::to_bits)
}

fn edge_bits(e: &Edge, h: &mut DefaultHasher) {
    (e.width.to_bits(), color_bits(e.color), e.dashed).hash(h);
}

fn visual_bits(v: &Visual, h: &mut DefaultHasher) {
    (color_bits(v.bg), color_bits(v.color)).hash(h);
    for e in &v.borders {
        edge_bits(e, h);
    }
    edge_bits(&v.ring, h);
    let floats = [v.opacity, v.scale, v.translate[0], v.translate[1], v.stroke, v.ring_offset];
    (v.radius.map(f32::to_bits), v.shadow.map(f32::to_bits), floats.map(f32::to_bits)).hash(h);
}

fn merge(rects: Vec<KRect>, window: KRect) -> Vec<KRect> {
    let mut rects: Vec<KRect> = rects
        .into_iter()
        .map(|r| r.intersect(window).expand())
        .filter(|r| r.width() > 0.0 && r.height() > 0.0)
        .collect();
    if rects.len() > 64 {
        return vec![rects.iter().fold(rects[0], |a, b| a.union(*b))];
    }
    'again: loop {
        for i in 0..rects.len() {
            for j in i + 1..rects.len() {
                if rects[i].inflate(NEAR, NEAR).overlaps(rects[j]) {
                    rects[i] = rects[i].union(rects[j]);
                    rects.swap_remove(j);
                    continue 'again;
                }
            }
        }
        break;
    }
    if rects.len() > MAX_RECTS {
        return vec![rects.iter().fold(rects[0], |a, b| a.union(*b))];
    }
    rects
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearby_rects_merge_and_far_ones_stay_apart() {
        let window = KRect::new(0.0, 0.0, 1000.0, 800.0);
        let rects = merge(
            vec![
                KRect::new(10.0, 10.0, 50.0, 30.0),
                KRect::new(55.0, 12.0, 90.0, 28.0),
                KRect::new(700.0, 600.0, 720.5, 640.0),
                KRect::new(-20.0, -20.0, 0.0, 5.0),
            ],
            window,
        );
        assert_eq!(rects.len(), 2);
        assert!(rects.contains(&KRect::new(10.0, 10.0, 90.0, 30.0)));
        assert!(rects.contains(&KRect::new(700.0, 600.0, 721.0, 640.0)));
    }

    #[test]
    fn too_many_rects_become_one() {
        let window = KRect::new(0.0, 0.0, 1000.0, 800.0);
        let rects: Vec<_> = (0..10).map(|i| KRect::new(i as f64 * 100.0, 0.0, i as f64 * 100.0 + 10.0, 10.0)).collect();
        assert_eq!(merge(rects, window), vec![KRect::new(0.0, 0.0, 910.0, 10.0)]);
    }
}
