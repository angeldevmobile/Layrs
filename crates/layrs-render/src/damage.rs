use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::time::Instant;

use layrs_core::style::{Color, Edge};
use layrs_core::{Kind, Node, NodeId, ROOT, Rect, Ui, Visual};
use vello::kurbo::{Affine, Rect as KRect, Vec2};

use crate::{clips, ink_bounds, intersect, node_transform, outside, scrollbar_alpha};

const MAX_RECTS: usize = 6;
const NEAR: f64 = 16.0;
const SCROLLBAR: NodeId = 1 << 62;
const CARET: NodeId = 1 << 61;
const GHOST: NodeId = 1 << 60;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Blit {
    pub region: KRect,
    pub dx: f64,
    pub dy: f64,
}

impl Blit {
    fn moved(&self, r: KRect) -> KRect {
        (r + Vec2::new(self.dx, self.dy)).intersect(self.region)
    }

    fn edges(&self, edge: f64) -> [KRect; 4] {
        let r = self.region;
        let band = |d: f64, end: bool| if d == 0.0 { 0.0 } else { edge + if (d < 0.0) == end { d.abs() } else { 0.0 } };
        let (top, bottom, left, right) = (band(self.dy, false), band(self.dy, true), band(self.dx, false), band(self.dx, true));
        [
            KRect::new(r.x0, r.y0, r.x1, r.y0 + top),
            KRect::new(r.x0, r.y1 - bottom, r.x1, r.y1),
            KRect::new(r.x0, r.y0, r.x0 + left, r.y1),
            KRect::new(r.x1 - right, r.y0, r.x1, r.y1),
        ]
    }
}

#[derive(Default)]
pub(crate) struct Damage {
    prev: HashMap<NodeId, (KRect, u64)>,
    scroll: HashMap<NodeId, [f64; 2]>,
}

struct Walk<'a> {
    ui: &'a Ui,
    now: Instant,
    caret: bool,
    scale: f64,
    window: KRect,
    prev: &'a HashMap<NodeId, (KRect, u64)>,
    prev_scroll: &'a HashMap<NodeId, [f64; 2]>,
    out: HashMap<NodeId, (KRect, u64)>,
    scroll: HashMap<NodeId, [f64; 2]>,
    shift: [f64; 2],
    inside: bool,
    path: Vec<NodeId>,
    blit: Option<Blit>,
    edge: f64,
    ancestors: Vec<NodeId>,
    sub: HashSet<NodeId>,
    forced: Vec<KRect>,
}

impl Damage {
    pub(crate) fn update(&mut self, ui: &Ui, scale: f64, window: KRect, now: Instant) -> (Option<Blit>, Vec<KRect>) {
        let view = ui.node(ROOT).map(|n| n.rect).unwrap_or_default();
        let mut walk = Walk {
            ui,
            now,
            caret: ui.caret_visible(now),
            scale,
            window,
            prev: &self.prev,
            prev_scroll: &self.scroll,
            out: HashMap::with_capacity(self.prev.len()),
            scroll: HashMap::new(),
            shift: [0.0; 2],
            inside: false,
            path: Vec::new(),
            blit: None,
            edge: 0.0,
            ancestors: Vec::new(),
            sub: HashSet::new(),
            forced: Vec::new(),
        };
        walk.node(ROOT, Affine::scale(scale), view, 1.0, 0);
        if let Some((id, (dx, dy))) = ui.ghost()
            && let Some(node) = ui.node(id)
        {
            let place = Affine::scale(scale) * Affine::translate((dx as f64, dy as f64));
            let area = place.transform_rect_bbox(krect(ink_bounds(node).union(&node.bounds))).inflate(3.0, 3.0).intersect(window);
            let mut h = DefaultHasher::new();
            [q(dx as f64), q(dy as f64)].hash(&mut h);
            walk.out.insert(id | GHOST, (area, h.finish()));
        }
        let Walk { out: next, scroll, blit, edge, ancestors, sub, forced, .. } = walk;
        let mut changed = forced;
        for (id, (rect, sig)) in &next {
            let old = self.prev.get(id);
            match blit {
                Some(b) if sub.contains(id) => match old {
                    Some((_, s)) if s == sig => {}
                    Some((before, _)) => changed.extend([b.moved(*before), *rect]),
                    None => changed.push(*rect),
                },
                Some(b)
                    if !ancestors.contains(id)
                        && (rect.overlaps(b.region) || old.is_some_and(|(r, _)| r.overlaps(b.region))) =>
                {
                    changed.push(*rect);
                    if let Some((before, _)) = old {
                        changed.extend([*before, b.moved(*before)]);
                    }
                }
                _ => match old {
                    Some((_, s)) if s == sig => {}
                    Some((before, _)) => changed.extend([*before, *rect]),
                    None => changed.push(*rect),
                },
            }
        }
        for (id, (r, _)) in &self.prev {
            if !next.contains_key(id) {
                changed.push(*r);
                if let Some(b) = blit {
                    changed.push(b.moved(*r));
                }
            }
        }
        if let Some(b) = blit {
            changed.extend(b.edges(edge));
        }
        self.prev = next;
        self.scroll = scroll;
        (blit, merge(changed, window))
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
        self.rect_key(node.rect).hash(&mut h);
        self.rect_key(node.content).hash(&mut h);
        if v.ring.width > 0.0 {
            self.rect_key(view).hash(&mut h);
        }
        clips(node).hash(&mut h);
        opacity.to_bits().hash(&mut h);
        visual_bits(&v, &mut h);
        self.content(id, node, &mut h);
        let sig = h.finish();
        let bounds = t.transform_rect_bbox(krect(ink_bounds(node))).inflate(3.0, 3.0).intersect(self.window);
        self.insert(id, bounds, sig);
        let child_view = if clips(node) { intersect(view, node.rect) } else { view };
        let alpha = opacity * v.opacity;
        let pos = node.scroller.map(|_| scroll_pos(node));
        let blitting = pos.is_some_and(|p| self.try_blit(id, &v, t, child_view, alpha, p, sig));
        let (shift, inside) = (self.shift, self.inside);
        if let Some(p) = pos {
            self.shift = [shift[0] + p[0], shift[1] + p[1]];
        }
        self.inside |= blitting;
        self.path.push(id);
        for (i, child) in node.children.iter().enumerate() {
            self.node(*child, t, child_view, alpha, i);
        }
        self.path.pop();
        self.shift = shift;
        self.inside = inside;
        if node.scroller.is_some() {
            self.scrollbars(id, node, t);
        }
        self.caret(id, node, t);
    }

    #[allow(clippy::too_many_arguments)]
    fn try_blit(&mut self, id: NodeId, v: &Visual, t: Affine, clip: Rect, alpha: f32, pos: [f64; 2], sig: u64) -> bool {
        self.scroll.insert(id, pos);
        let Some(old) = self.prev_scroll.get(&id).copied() else { return false };
        if old == pos {
            return false;
        }
        let s = self.scale;
        let region = Affine::scale(s).transform_rect_bbox(krect(clip)).intersect(self.window).expand();
        let (dx, dy) = ((old[0] - pos[0]) * s, (old[1] - pos[1]) * s);
        let whole = |d: f64| (d - d.round()).abs() < 0.01;
        let ok = self.blit.is_none()
            && !self.inside
            && t == Affine::scale(s)
            && alpha >= 1.0
            && whole(dx)
            && whole(dy)
            && dx.abs() < region.width()
            && dy.abs() < region.height()
            && self.prev.get(&id).is_some_and(|(_, before)| *before == sig);
        if !ok {
            self.forced.push(region);
            return false;
        }
        let border = v.borders.iter().map(|e| e.width).fold(0.0, f32::max);
        let radius = v.radius.iter().copied().fold(0.0, f32::max);
        self.edge = (border + radius) as f64 * s + 2.0;
        self.blit = Some(Blit { region, dx: dx.round(), dy: dy.round() });
        self.ancestors = self.path.clone();
        self.ancestors.push(id);
        true
    }

    fn insert(&mut self, key: NodeId, bounds: KRect, sig: u64) {
        let bounds = match (self.inside, self.blit) {
            (true, Some(b)) => {
                self.sub.insert(key);
                bounds.intersect(b.region)
            }
            _ => bounds,
        };
        self.out.insert(key, (bounds, sig));
    }

    fn rect_key(&self, r: Rect) -> [i64; 4] {
        [q(r.x as f64 + self.shift[0]), q(r.y as f64 + self.shift[1]), q(r.w as f64), q(r.h as f64)]
    }

    fn caret(&mut self, id: NodeId, node: &Node, t: Affine) {
        let Some(edit) = &node.edit else { return };
        if !self.caret || self.ui.focused() != Some(id) || !edit.shows_caret() {
            return;
        }
        let b = edit.field.caret_box(edit.selection.focus(), 1.5);
        let (y0, y1) = if b.y1 - b.y0 >= 1.0 { (b.y0, b.y1) } else { (0.0, layrs_core::line_height(node) as f64) };
        let (ox, oy) = layrs_core::text_offset(node);
        let x = b.x0.round() + ox as f64;
        let caret = KRect::new(x, y0 + oy as f64, x + 1.5, y1 + oy as f64);
        let mut h = DefaultHasher::new();
        t.as_coeffs().map(f64::to_bits).hash(&mut h);
        [q(caret.x0 + self.shift[0]), q(caret.y0 + self.shift[1]), q(caret.height())].hash(&mut h);
        color_bits(node.style.caret).hash(&mut h);
        let bounds = t.transform_rect_bbox(caret).inflate(2.0, 2.0).intersect(self.window);
        self.insert(id | CARET, bounds, h.finish());
    }

    fn content(&self, id: NodeId, node: &Node, h: &mut DefaultHasher) {
        if node.edit.is_none() {
            node.text.hash(h);
        }
        node.truncated.as_ref().map(|(w, _)| w.to_bits()).hash(h);
        node.text_layout.as_ref().map(|l| (l.width().to_bits(), l.height().to_bits())).hash(h);
        if let Some(edit) = &node.edit {
            let focused = self.ui.focused() == Some(id);
            focused.hash(h);
            (edit.field.version(), edit.field.width().to_bits(), edit.field.height().to_bits()).hash(h);
            edit.placeholder.hash(h);
            edit.preedit.as_ref().map(|p| (&p.text, p.cursor, p.replaced.start)).hash(h);
            (edit.selection.anchor().index(), edit.selection.focus().index()).hash(h);
            let (x, y) = layrs_core::text_offset(node);
            ((x - node.content.x).to_bits(), (y - node.content.y).to_bits()).hash(h);
        }
        if let Some(picture) = &node.picture {
            (picture.id, node.fit, node.picture_frame(self.now)).hash(h);
        }
        if let Some(extra) = &node.extra {
            if let Some(drawing) = &extra.drawing {
                drawing.id.hash(h);
                for color in drawing.ops.iter().flat_map(|op| [&op.fill, &op.stroke]).flatten() {
                    color_bits(self.ui.color(color)).hash(h);
                }
            }
            extra.spans.iter().for_each(|s| s.color.as_ref().map(|c| color_bits(self.ui.color(c))).hash(h));
            self.ui.marked(id).map(|s| (s.text_range(), color_bits(node.style.selection))).hash(h);
        }
        if matches!(node.kind, Kind::Spinner | Kind::Sweep) {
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
                self.rect_key(thumb).hash(&mut h);
                let r = t.transform_rect_bbox(krect(thumb)).inflate(2.0, 2.0);
                bounds = Some(bounds.map_or(r, |b| b.union(r)));
            }
        }
        if let Some(b) = bounds {
            self.insert(id | SCROLLBAR, b.intersect(self.window), h.finish());
        }
    }
}

fn scroll_pos(node: &Node) -> [f64; 2] {
    let offset = node.scroller.map_or([0.0; 2], |s| s.offset);
    let y = node.list.as_ref().map_or(offset[1] as f64, |l| l.position());
    [offset[0] as f64, y]
}

fn q(v: f64) -> i64 {
    (v * 64.0).round() as i64
}

fn krect(r: Rect) -> KRect {
    KRect::new(r.x as f64, r.y as f64, (r.x + r.w) as f64, (r.y + r.h) as f64)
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
                let union = rects[i].union(rects[j]);
                let wasted = union.area() - rects[i].area() - rects[j].area();
                if rects[i].inflate(NEAR, NEAR).overlaps(rects[j]) && wasted <= NEAR * NEAR * 16.0 {
                    rects[i] = union;
                    rects.swap_remove(j);
                    continue 'again;
                }
            }
        }
        break;
    }
    while rects.len() > MAX_RECTS {
        let mut best = (f64::INFINITY, 0, 1);
        for i in 0..rects.len() {
            for j in i + 1..rects.len() {
                let wasted = rects[i].union(rects[j]).area() - rects[i].area() - rects[j].area();
                if wasted < best.0 {
                    best = (wasted, i, j);
                }
            }
        }
        let (_, i, j) = best;
        rects[i] = rects[i].union(rects[j]);
        rects.swap_remove(j);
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
    fn too_many_rects_merge_the_closest() {
        let window = KRect::new(0.0, 0.0, 1000.0, 800.0);
        let mut rects: Vec<_> = (0..9).map(|i| KRect::new(i as f64 * 100.0, 0.0, i as f64 * 100.0 + 10.0, 10.0)).collect();
        rects.push(KRect::new(0.0, 700.0, 10.0, 710.0));
        let merged = merge(rects.clone(), window);
        assert_eq!(merged.len(), MAX_RECTS);
        assert!(rects.iter().all(|r| merged.iter().any(|m| m.contains_rect(*r))));
        assert!(merged.contains(&KRect::new(0.0, 700.0, 10.0, 710.0)));
    }
}
