use layrs_core::style::{Color, Edge, ScrollbarShow};
use std::sync::OnceLock;
use std::time::Instant;

use layrs_core::{Kind, Node, NodeId, ROOT, Rect, Ui, Visual};
use vello::kurbo::{Affine, Arc, Cap, Circle, Join, Rect as KRect, RoundedRect, RoundedRectRadii, Stroke};
use vello::peniko::{Fill, Mix};
use vello::{Glyph, Scene};

pub use vello;

pub fn peniko_color(c: Color) -> vello::peniko::Color {
    vello::peniko::Color::new([c.r, c.g, c.b, c.a])
}

pub fn paint(ui: &Ui, scene: &mut Scene, scale: f64) {
    let now = Instant::now();
    let caret = ui.caret_visible(now);
    let view = ui.node(ROOT).map(|n| n.rect).unwrap_or_default();
    paint_node(ui, ROOT, scene, Affine::scale(scale), Frame { caret, view, now });
}

fn rounded(rect: Rect, radius: [f32; 4], inset: f64) -> RoundedRect {
    let r = KRect::new(rect.x as f64, rect.y as f64, (rect.x + rect.w) as f64, (rect.y + rect.h) as f64).inset(-inset);
    let max = (r.width().min(r.height()) / 2.0).max(0.0);
    let [tl, tr, br, bl] = radius.map(|v| ((v as f64) - inset).clamp(0.0, max));
    RoundedRect::from_rect(r, RoundedRectRadii::new(tl, tr, br, bl))
}

#[derive(Clone, Copy)]
struct Frame {
    caret: bool,
    view: Rect,
    now: Instant,
}

fn intersect(a: Rect, b: Rect) -> Rect {
    let (x0, y0) = (a.x.max(b.x), a.y.max(b.y));
    let (x1, y1) = ((a.x + a.w).min(b.x + b.w), (a.y + a.h).min(b.y + b.h));
    Rect { x: x0, y: y0, w: (x1 - x0).max(0.0), h: (y1 - y0).max(0.0) }
}

fn ink_bounds(node: &Node) -> Rect {
    let mut r = node.rect;
    if let Some(layout) = &node.text_layout {
        r.w = r.w.max(node.content.x - r.x + layout.width());
        r.h = r.h.max(node.content.y - r.y + layout.height());
    }
    let [offset, blur, _] = node.style.shadow.params();
    let ring = node.style.ring;
    let reach = (offset + blur).max(if ring.width > 0.0 { ring.width + node.style.ring_offset } else { 0.0 });
    Rect { x: r.x - reach, y: r.y - reach, w: r.w + 2.0 * reach, h: r.h + 2.0 * reach }
}

const OVERHANG: f32 = 64.0;

fn outside(node: &Node, view: Rect) -> bool {
    if node.style.scale != 1.0 || node.transition.is_some() {
        return false;
    }
    let mut r = ink_bounds(node);
    if !node.children.is_empty() {
        let b = node.bounds;
        r = r.union(&Rect { x: b.x - OVERHANG, y: b.y - OVERHANG, w: b.w + 2.0 * OVERHANG, h: b.h + 2.0 * OVERHANG });
    }
    r.x > view.x + view.w || r.y > view.y + view.h || r.x + r.w < view.x || r.y + r.h < view.y
}

fn paint_node(ui: &Ui, id: NodeId, scene: &mut Scene, parent: Affine, frame: Frame) {
    let Some(node) = ui.node(id) else { return };
    let s = &node.style;
    if !node.painted() || node.rect.w <= 0.0 && node.rect.h <= 0.0 || outside(node, frame.view) {
        return;
    }
    let caret = frame.caret;
    let v = node.visual(frame.now);
    let rect = node.rect;
    let mut t = parent;
    if v.translate != [0.0, 0.0] {
        t *= Affine::translate((v.translate[0] as f64, v.translate[1] as f64));
    }
    if v.scale != 1.0 {
        let (cx, cy) = ((rect.x + rect.w / 2.0) as f64, (rect.y + rect.h / 2.0) as f64);
        t = t * Affine::translate((cx, cy)) * Affine::scale(v.scale as f64) * Affine::translate((-cx, -cy));
    }
    let shape = rounded(rect, v.radius, 0.0);
    let faded = v.opacity < 1.0;
    if faded {
        scene.push_layer(Fill::NonZero, Mix::Normal, v.opacity, t, &shape.rect().inflate(64.0, 64.0));
    }

    let [offset, blur, alpha] = v.shadow;
    if alpha > 0.0 {
        let shadow_t = t * Affine::translate((0.0, offset as f64));
        let radius = v.radius[0].min(rect.w.min(rect.h) / 2.0) as f64;
        let color = peniko_color(Color::BLACK.with_alpha(alpha));
        scene.draw_blurred_rounded_rect(shadow_t, shape.rect(), color, radius, blur as f64 / 2.0);
    }
    if v.bg.a > 0.0 {
        scene.fill(Fill::NonZero, t, peniko_color(v.bg), None, &shape);
    }
    paint_borders(scene, t, rect, v.radius, &v.borders);

    let clip = s.clip || node.scroller.is_some() || node.resizing();
    if clip {
        scene.push_clip_layer(Fill::NonZero, t, &shape);
    }
    let child_frame = Frame { view: if clip { intersect(frame.view, rect) } else { frame.view }, ..frame };
    if node.kind == Kind::Icon {
        paint_icon(node, &v, scene, t);
    } else if node.kind == Kind::Spinner {
        paint_spinner(node, &v, scene, t, frame.now);
    } else if node.kind == Kind::Input {
        paint_input(ui, id, node, scene, t, caret, v.color);
    } else if let Some(layout) = &node.text_layout {
        let content = node.content;
        let dy = if node.kind == Kind::Button { ((content.h - layout.height()) / 2.0).max(0.0) } else { 0.0 };
        let origin = t * Affine::translate((content.x as f64, (content.y + dy) as f64));
        let clip_text = s.text.truncate && !s.clip;
        if clip_text {
            scene.push_clip_layer(Fill::NonZero, t, &rounded(content, [0.0; 4], 0.0));
        }
        let layout = node.truncated.as_ref().map_or(layout, |(_, short)| short);
        paint_text(scene, layout, origin, v.color);
        if clip_text {
            scene.pop_layer();
        }
    }
    for child in &node.children {
        paint_node(ui, *child, scene, t, child_frame);
    }
    if node.scroller.is_some() {
        paint_scrollbars(ui, id, node, scene, t);
    }
    if clip {
        scene.pop_layer();
    }
    if v.ring.width > 0.0 && v.ring.color.a > 0.0 {
        let w = v.ring.width as f64;
        let mut stroke = Stroke::new(w);
        if v.ring.dashed {
            stroke = stroke.with_dashes(0.0, [w * 3.0, w * 2.0]);
        }
        let grow = v.ring_offset + v.ring.width / 2.0;
        let half = v.ring.width / 2.0;
        let view = frame.view;
        let x0 = (rect.x - grow).max(view.x + half);
        let y0 = (rect.y - grow).max(view.y + half);
        let x1 = (rect.x + rect.w + grow).min(view.x + view.w - half);
        let y1 = (rect.y + rect.h + grow).min(view.y + view.h - half);
        if x1 > x0 && y1 > y0 {
            let radius = v.radius.map(|r| if r > 0.0 { r + grow } else { 0.0 });
            let ring = Rect { x: x0, y: y0, w: x1 - x0, h: y1 - y0 };
            scene.stroke(&stroke, t, peniko_color(v.ring.color), None, &rounded(ring, radius, 0.0));
        }
    }
    if faded {
        scene.pop_layer();
    }
}

fn paint_icon(node: &Node, v: &Visual, scene: &mut Scene, t: Affine) {
    let Some(icon) = node.text.as_deref().and_then(layrs_icons::get) else { return };
    let c = node.content;
    let size = c.w.min(c.h) as f64;
    if size <= 0.0 || v.color.a <= 0.0 {
        return;
    }
    let k = size / layrs_icons::VIEWBOX;
    let at = t
        * Affine::translate((c.x as f64 + (c.w as f64 - size) / 2.0, c.y as f64 + (c.h as f64 - size) / 2.0))
        * Affine::scale(k);
    let color = peniko_color(v.color);
    let stroke = Stroke::new(v.stroke as f64).with_caps(Cap::Round).with_join(Join::Round);
    if v.stroke > 0.0 {
        scene.stroke(&stroke, at, color, None, &icon.stroke);
    }
    if !icon.fill.is_empty() {
        scene.fill(Fill::NonZero, at, color, None, &icon.fill);
    }
}

const SPIN_PERIOD: f64 = 0.8;

fn paint_spinner(node: &Node, v: &Visual, scene: &mut Scene, t: Affine, now: Instant) {
    static START: OnceLock<Instant> = OnceLock::new();
    let c = node.content;
    let width = (v.stroke as f64).max(1.0);
    let radius = (c.w.min(c.h) as f64 - width) / 2.0;
    if radius <= 0.0 || v.color.a <= 0.0 {
        return;
    }
    let center = (c.x as f64 + c.w as f64 / 2.0, c.y as f64 + c.h as f64 / 2.0);
    let stroke = Stroke::new(width).with_caps(Cap::Round);
    let track = v.color.with_alpha(v.color.a * 0.2);
    scene.stroke(&stroke, t, peniko_color(track), None, &Circle::new(center, radius));
    let turns = now.duration_since(*START.get_or_init(|| now)).as_secs_f64() / SPIN_PERIOD;
    let start = turns.fract() * std::f64::consts::TAU;
    let arc = Arc::new(center, (radius, radius), start, std::f64::consts::TAU * 0.28, 0.0);
    scene.stroke(&stroke, t, peniko_color(v.color), None, &arc);
}

fn paint_scrollbars(ui: &Ui, id: NodeId, node: &Node, scene: &mut Scene, t: Affine) {
    let bar = node.style.scrollbar;
    let active = ui.dragging_scrollbar() == Some(id);
    let hovered = ui.hovered().contains(&id);
    let alpha = match (active, hovered, bar.show) {
        (true, _, _) => 0.8,
        (_, true, _) => 0.5,
        (_, _, ScrollbarShow::Always) => 0.35,
        _ => return,
    };
    let color = bar.color.with_alpha(alpha);
    for axis in 0..2 {
        if let Some((_, thumb)) = layrs_core::scrollbar(node, axis, ui.theme().scrollbar.min_thumb) {
            scene.fill(Fill::NonZero, t, peniko_color(color), None, &rounded(thumb, [bar.size / 2.0; 4], 0.0));
        }
    }
}

fn paint_input(ui: &Ui, id: NodeId, node: &Node, scene: &mut Scene, t: Affine, caret: bool, color: Color) {
    let (Some(layout), Some(edit)) = (&node.text_layout, &node.edit) else { return };
    let focused = ui.focused() == Some(id);
    let s = &node.style;
    let clip = Rect { x: node.content.x - 1.0, w: node.content.w + 2.0, ..node.rect };
    scene.push_clip_layer(Fill::NonZero, t, &rounded(clip, [0.0; 4], 0.0));
    let (ox, oy) = layrs_core::text_offset(node);
    let origin = t * Affine::translate((ox as f64, oy as f64));
    let empty = node.text.as_deref().is_none_or(str::is_empty);
    if focused && !edit.selection.is_collapsed() {
        let tint = s.selection;
        for (b, _) in edit.selection.geometry(layout) {
            scene.fill(Fill::NonZero, origin, peniko_color(tint), None, &KRect::new(b.x0, b.y0, b.x1, b.y1));
        }
    }
    match (&edit.placeholder_layout, empty) {
        (Some(placeholder), true) => {
            paint_text(scene, placeholder, origin, s.placeholder);
        }
        _ => paint_text(scene, layout, origin, color),
    }
    if focused && caret && edit.selection.is_collapsed() {
        let b = edit.selection.focus().geometry(layout, 1.5);
        let (y0, y1) = if b.y1 - b.y0 >= 1.0 { (b.y0, b.y1) } else { (0.0, layrs_core::line_height(node) as f64) };
        let x = b.x0.round();
        scene.fill(Fill::NonZero, origin, peniko_color(s.caret), None, &KRect::new(x, y0, x + 1.5, y1));
    }
    scene.pop_layer();
}

fn paint_borders(scene: &mut Scene, t: Affine, rect: Rect, radius: [f32; 4], edges: &[Edge; 4]) {
    if edges.iter().all(|e| e.width <= 0.0 || e.color.a <= 0.0) {
        return;
    }
    let uniform = edges.iter().all(|e| e == &edges[0]);
    if uniform {
        let e = edges[0];
        let w = e.width as f64;
        let mut stroke = Stroke::new(w);
        if e.dashed {
            stroke = stroke.with_dashes(0.0, [w * 3.0, w * 2.0]);
        }
        scene.stroke(&stroke, t, peniko_color(e.color), None, &rounded(rect, radius, w / 2.0));
        return;
    }
    let [top, right, bottom, left] = edges;
    let (x0, y0, x1, y1) = (rect.x as f64, rect.y as f64, (rect.x + rect.w) as f64, (rect.y + rect.h) as f64);
    let sides = [
        (top, KRect::new(x0, y0, x1, y0 + top.width as f64)),
        (right, KRect::new(x1 - right.width as f64, y0, x1, y1)),
        (bottom, KRect::new(x0, y1 - bottom.width as f64, x1, y1)),
        (left, KRect::new(x0, y0, x0 + left.width as f64, y1)),
    ];
    for (edge, r) in sides {
        if edge.width > 0.0 && edge.color.a > 0.0 {
            scene.fill(Fill::NonZero, t, peniko_color(edge.color), None, &r);
        }
    }
}

fn paint_text(scene: &mut Scene, layout: &layrs_core::text::TextLayout, origin: Affine, color: Color) {
    use layrs_core::text::parley::PositionedLayoutItem;
    let brush = peniko_color(color);
    for line in layout.lines() {
        for item in line.items() {
            let PositionedLayoutItem::GlyphRun(run) = item else { continue };
            let font_run = run.run();
            scene
                .draw_glyphs(font_run.font())
                .font_size(font_run.font_size())
                .normalized_coords(bytemuck::cast_slice(font_run.normalized_coords()))
                .transform(origin)
                .brush(brush)
                .draw(Fill::NonZero, run.positioned_glyphs().map(|g| Glyph { id: g.id, x: g.x, y: g.y }));
        }
    }
}
