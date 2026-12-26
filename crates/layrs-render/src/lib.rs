use layrs_core::style::{Color, Edge, ScrollbarShow};
use std::sync::OnceLock;
use std::time::Instant;

use layrs_core::text::Ink;
use layrs_core::text::parley::{Line, PositionedLayoutItem};
use layrs_core::{Spin, Kind, Node, NodeId, ROOT, Rect, Ui, Visual};
use vello::kurbo::{Affine, Arc, Cap, Circle, Join, Rect as KRect, RoundedRect, RoundedRectRadii, Shape, Stroke};

mod canvas;
mod drawing;
mod damage;
mod picture;
pub use canvas::{Canvas, CpuRenderer};
pub use picture::{Level, decode, probe};
pub use vello;
pub use vello_cpu;

pub fn peniko_color(c: Color) -> vello::peniko::Color {
    vello::peniko::Color::new([c.r, c.g, c.b, c.a])
}

pub fn paint(ui: &Ui, scene: &mut impl Canvas, scale: f64) {
    let view = ui.node(ROOT).map(|n| n.rect).unwrap_or_default();
    paint_region(ui, scene, Affine::scale(scale), view, Instant::now());
}

pub(crate) fn paint_region(ui: &Ui, scene: &mut impl Canvas, base: Affine, cull: Rect, now: Instant) {
    let caret = ui.caret_visible(now);
    let view = ui.node(ROOT).map(|n| n.rect).unwrap_or_default();
    paint_node(ui, ROOT, scene, base, Frame { caret, view, cull: intersect(view, cull), now });
    if let Some((id, (dx, dy))) = ui.ghost()
        && let Some(node) = ui.node(id)
    {
        let t = base * Affine::translate((dx as f64, dy as f64));
        let all = node.rect.union(&node.bounds);
        scene.push_opacity(t, 0.75, krect(all).inflate(64.0, 64.0));
        paint_node(ui, id, scene, t, Frame { caret: false, view: all, cull: all, now });
        scene.pop();
    }
}

pub fn check_path(path: &str) -> Result<(), String> {
    vello::kurbo::BezPath::from_svg(path).map(|_| ()).map_err(|e| e.to_string())
}

fn krect(r: Rect) -> KRect {
    KRect::new(r.x as f64, r.y as f64, (r.x + r.w) as f64, (r.y + r.h) as f64)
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
    cull: Rect,
    now: Instant,
}

pub(crate) fn intersect(a: Rect, b: Rect) -> Rect {
    let (x0, y0) = (a.x.max(b.x), a.y.max(b.y));
    let (x1, y1) = ((a.x + a.w).min(b.x + b.w), (a.y + a.h).min(b.y + b.h));
    Rect { x: x0, y: y0, w: (x1 - x0).max(0.0), h: (y1 - y0).max(0.0) }
}

pub(crate) fn ink_bounds(node: &Node) -> Rect {
    let mut r = node.rect;
    if let Some(layout) = node.text_layout.as_ref().filter(|_| node.edit.is_none()) {
        r.w = r.w.max(node.content.x - r.x + layout.width());
        r.h = r.h.max(node.content.y - r.y + layout.height());
    }
    let [offset, blur, _] = node.style.shadow.params();
    let ring = node.style.ring;
    let reach = (offset + blur).max(if ring.width > 0.0 { ring.width + node.style.ring_offset } else { 0.0 });
    Rect { x: r.x - reach, y: r.y - reach, w: r.w + 2.0 * reach, h: r.h + 2.0 * reach }
}

const OVERHANG: f32 = 64.0;

pub(crate) fn outside(node: &Node, view: Rect) -> bool {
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

fn paint_node(ui: &Ui, id: NodeId, scene: &mut impl Canvas, parent: Affine, frame: Frame) {
    let Some(node) = ui.node(id) else { return };
    let s = &node.style;
    if !node.painted() || node.rect.w <= 0.0 && node.rect.h <= 0.0 || outside(node, frame.cull) {
        return;
    }
    let caret = frame.caret;
    let v = node.visual(frame.now);
    let rect = node.rect;
    let t = node_transform(node, &v, parent);
    let shape = rounded(rect, v.radius, 0.0);
    let faded = v.opacity < 1.0;
    if faded {
        scene.push_opacity(t, v.opacity, shape.rect().inflate(64.0, 64.0));
    }

    let [offset, blur, alpha] = v.shadow;
    if alpha > 0.0 {
        let shadow_t = t * Affine::translate((0.0, offset as f64));
        let radius = v.radius[0].min(rect.w.min(rect.h) / 2.0) as f64;
        let color = peniko_color(Color::BLACK.with_alpha(alpha));
        let reach = (offset.abs() + blur * 1.25) as f64 + 1.0;
        let mut outside = shape.rect().inflate(reach, reach).to_path(0.1);
        outside.extend(shape.to_path(0.1).reverse_subpaths());
        outside.apply_affine(Affine::translate((0.0, -offset as f64)));
        scene.shadow(shadow_t, shape.rect(), color, radius, blur as f64 / 2.0, &outside);
    }
    if v.bg.a > 0.0 {
        scene.fill(t, peniko_color(v.bg), &shape);
    }
    paint_borders(scene, t, rect, v.radius, &v.borders);

    let clip = clips(node);
    if clip {
        scene.push_clip(t, &shape);
    }
    let child_frame = if clip {
        Frame { view: intersect(frame.view, rect), cull: intersect(frame.cull, rect), ..frame }
    } else {
        frame
    };
    if node.kind == Kind::Icon {
        paint_icon(node, &v, scene, t);
    } else if node.kind == Kind::Image {
        paint_picture(node, &v, scene, t, frame.now);
    } else if node.kind == Kind::Spinner {
        paint_spinner(node, &v, scene, t, frame.now);
    } else if node.kind == Kind::Dial {
        paint_dial(node, &v, scene, t);
    } else if node.kind == Kind::Canvas {
        drawing::paint(ui, node, scene, t);
    } else if node.kind == Kind::Sweep {
        paint_sweep(node, &v, scene, t, frame.now);
    } else if node.kind == Kind::Input {
        paint_input(ui, id, node, scene, t, caret, v.color);
    } else if let Some(layout) = &node.text_layout {
        let content = node.content;
        let dy = if node.kind == Kind::Button { ((content.h - layout.height()) / 2.0).max(0.0) } else { 0.0 };
        let origin = t * Affine::translate((content.x as f64, (content.y + dy) as f64));
        let clip_text = s.text.truncate && !s.clip;
        if clip_text {
            scene.push_clip(t, &rounded(content, [0.0; 4], 0.0));
        }
        let layout = node.truncated.as_ref().map_or(layout, |(_, short)| short);
        if let Some(selection) = ui.marked(id) {
            let tint = peniko_color(s.selection);
            for (b, _) in selection.geometry(layout) {
                scene.fill(origin, tint, &KRect::new(b.x0, b.y0, b.x1, b.y1));
            }
        }
        let spans = node.extra.as_ref().map_or(&[][..], |e| &e.spans);
        if spans.is_empty() {
            paint_text(scene, layout, origin, v.color, None);
        } else {
            let base = peniko_color(v.color);
            let ink = |i: Ink| spans.get(i as usize).and_then(|s| s.color.as_ref()).map_or(base, |c| peniko_color(ui.color(c)));
            for line in layout.lines() {
                paint_inked(scene, &line, origin, &ink);
            }
        }
        if clip_text {
            scene.pop();
        }
    }
    for child in &node.children {
        paint_node(ui, *child, scene, t, child_frame);
    }
    if node.scroller.is_some() {
        paint_scrollbars(ui, id, node, scene, t);
    }
    if clip {
        scene.pop();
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
            scene.stroke(t, &stroke, peniko_color(v.ring.color), &rounded(ring, radius, 0.0));
        }
    }
    if faded {
        scene.pop();
    }
}

pub(crate) fn node_transform(node: &Node, v: &Visual, parent: Affine) -> Affine {
    let rect = node.rect;
    let mut t = parent;
    if v.translate != [0.0, 0.0] {
        t *= Affine::translate((v.translate[0] as f64, v.translate[1] as f64));
    }
    if v.scale != 1.0 {
        let (cx, cy) = ((rect.x + rect.w / 2.0) as f64, (rect.y + rect.h / 2.0) as f64);
        t = t * Affine::translate((cx, cy)) * Affine::scale(v.scale as f64) * Affine::translate((-cx, -cy));
    }
    t
}

pub(crate) fn clips(node: &Node) -> bool {
    node.style.clip || node.scroller.is_some() || node.resizing() || node.kind == Kind::Canvas
}

fn paint_picture(node: &Node, v: &Visual, scene: &mut impl Canvas, t: Affine, now: Instant) {
    let (Some(picture), Some(at)) = (&node.picture, node.picture_rect()) else { return };
    let (c, r) = (node.content, node.rect);
    if c.w <= 0.0 || c.h <= 0.0 {
        return;
    }
    let k = t.determinant().abs().sqrt();
    let Some(level) = picture::level(picture, node.picture_frame(now), at.w as f64 * k, at.h as f64 * k) else { return };
    let inset = (c.x - r.x).min(c.y - r.y).min(r.x + r.w - c.x - c.w).min(r.y + r.h - c.y - c.h).max(0.0);
    let frame = rounded(c, v.radius.map(|x| (x - inset).max(0.0)), 0.0);
    let round = v.radius.iter().any(|x| *x > inset);
    let whole = KRect::new(at.x as f64, at.y as f64, (at.x + at.w) as f64, (at.y + at.h) as f64);
    let place = Affine::translate((at.x as f64, at.y as f64))
        * Affine::scale_non_uniform(at.w as f64 / level.data.width as f64, at.h as f64 / level.data.height as f64);
    let covers = at.w >= c.w - 0.01 && at.h >= c.h - 0.01;
    if !round {
        scene.image(t, level, place, &whole.intersect(frame.rect()));
    } else if covers {
        scene.image(t, level, place, &frame);
    } else {
        scene.push_clip(t, &frame);
        scene.image(t, level, place, &whole);
        scene.pop();
    }
}

fn paint_icon(node: &Node, v: &Visual, scene: &mut impl Canvas, t: Affine) {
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
        scene.stroke(at, &stroke, color, &icon.stroke);
    }
    if !icon.fill.is_empty() {
        scene.fill(at, color, &icon.fill);
    }
}

const SPIN_PERIOD: f64 = 0.8;
const SWEEP_PERIOD: f64 = 1.6;

fn turns(now: Instant, period: f64) -> f64 {
    static START: OnceLock<Instant> = OnceLock::new();
    now.duration_since(*START.get_or_init(|| now)).as_secs_f64() / period
}

fn paint_sweep(node: &Node, v: &Visual, scene: &mut impl Canvas, t: Affine, now: Instant) {
    let c = node.content;
    let (part, at) = (c.w * 0.35, turns(now, SWEEP_PERIOD).fract() as f32);
    let x = c.x - part + (c.w + part) * at;
    let shown = intersect(Rect { x, w: part, ..c }, c);
    if shown.w > 0.0 && shown.h > 0.0 {
        scene.fill(t, peniko_color(v.color), &rounded(shown, [c.h / 2.0; 4], 0.0));
    }
}

fn paint_spinner(node: &Node, v: &Visual, scene: &mut impl Canvas, t: Affine, now: Instant) {
    use std::f64::consts::TAU;
    let c = node.content;
    let side = c.w.min(c.h) as f64;
    if side <= 0.0 || v.color.a <= 0.0 {
        return;
    }
    let (x, y) = (c.x as f64 + c.w as f64 / 2.0, c.y as f64 + c.h as f64 / 2.0);
    let turn = turns(now, SPIN_PERIOD);
    let faded = |a: f64| peniko_color(v.color.with_alpha(v.color.a * a as f32));
    let beat = |delay: f64| 0.5 + 0.5 * ((turn - delay) * TAU).sin();
    match node.extra.as_ref().map(|e| e.spin).unwrap_or_default() {
        Spin::Ring => paint_ring(c, v.stroke, v.color, (turn.fract(), 0.28), scene, t),
        Spin::Dots => {
            let radius = side * 0.13;
            for i in 0..3 {
                let rise = beat(i as f64 * 0.15);
                let at = (x + (i as f64 - 1.0) * side * 0.36, y + side * 0.18 * (1.0 - 2.0 * rise));
                scene.fill(t, faded(0.45 + 0.55 * rise), &Circle::new(at, radius));
            }
        }
        Spin::Bars => {
            let width = side * 0.14;
            for i in 0..4 {
                let half = side * (0.16 + 0.32 * beat(i as f64 * 0.14));
                let left = x + (i as f64 - 1.5) * side * 0.25 - width / 2.0;
                let bar = KRect::new(left, y - half, left + width, y + half).to_rounded_rect(width / 2.0);
                scene.fill(t, faded(1.0), &bar);
            }
        }
        Spin::Orbit => {
            for i in 0..8 {
                let angle = i as f64 / 8.0;
                let age = (turn - angle).rem_euclid(1.0);
                let (sin, cos) = (angle * TAU).sin_cos();
                let at = (x + cos * side * 0.4, y + sin * side * 0.4);
                scene.fill(t, faded(0.15 + 0.85 * (1.0 - age).powi(2)), &Circle::new(at, side * 0.09));
            }
        }
        Spin::Pulse => {
            for i in 0..2 {
                let grown = (turn / 2.0 + i as f64 * 0.5).fract();
                scene.fill(t, faded(0.7 * (1.0 - grown)), &Circle::new((x, y), side * 0.5 * grown));
            }
        }
        Spin::Wave => {
            let radius = side * 0.07;
            for i in 0..5 {
                let rise = beat(i as f64 * 0.16) - 0.5;
                scene.fill(t, faded(1.0), &Circle::new((x + (i as f64 - 2.0) * side * 0.21, y - rise * side * 0.6), radius));
            }
        }
    }
}

fn paint_ring(c: Rect, width: f32, color: layrs_style::Color, (from, part): (f64, f64), scene: &mut impl Canvas, t: Affine) {
    use std::f64::consts::{FRAC_PI_2, TAU};
    let width = (width as f64).max(1.0);
    let radius = (c.w.min(c.h) as f64 - width) / 2.0;
    if radius <= 0.0 || color.a <= 0.0 {
        return;
    }
    let center = (c.x as f64 + c.w as f64 / 2.0, c.y as f64 + c.h as f64 / 2.0);
    let stroke = Stroke::new(width).with_caps(Cap::Round);
    scene.stroke(t, &stroke, peniko_color(color.with_alpha(color.a * 0.2)), &Circle::new(center, radius));
    if part > 0.0 {
        let arc = Arc::new(center, (radius, radius), from * TAU - FRAC_PI_2, part.min(1.0) * TAU, 0.0);
        scene.stroke(t, &stroke, peniko_color(color), &arc);
    }
}

fn paint_dial(node: &Node, v: &Visual, scene: &mut impl Canvas, t: Affine) {
    paint_ring(node.rect, v.radius[0], v.color, (0.0, v.stroke as f64 / 100.0), scene, t);
}

fn paint_scrollbars(ui: &Ui, id: NodeId, node: &Node, scene: &mut impl Canvas, t: Affine) {
    let bar = node.style.scrollbar;
    let Some(alpha) = scrollbar_alpha(ui, id, node) else { return };
    let color = bar.color.with_alpha(alpha);
    for axis in 0..2 {
        if let Some((_, thumb)) = layrs_core::scrollbar(node, axis, ui.theme().scrollbar.min_thumb) {
            scene.fill(t, peniko_color(color), &rounded(thumb, [bar.size / 2.0; 4], 0.0));
        }
    }
}

pub(crate) fn scrollbar_alpha(ui: &Ui, id: NodeId, node: &Node) -> Option<f32> {
    let active = ui.dragging_scrollbar() == Some(id);
    let hovered = ui.hovered().contains(&id);
    match (active, hovered, node.style.scrollbar.show) {
        (true, _, _) => Some(0.8),
        (_, true, _) => Some(0.5),
        (_, _, ScrollbarShow::Always) => Some(0.35),
        _ => None,
    }
}

fn paint_input(ui: &Ui, id: NodeId, node: &Node, scene: &mut impl Canvas, t: Affine, caret: bool, color: Color) {
    let Some(edit) = &node.edit else { return };
    let focused = ui.focused() == Some(id);
    let s = &node.style;
    let clip = Rect { x: node.content.x - 1.0, w: node.content.w + 2.0, ..node.rect };
    scene.push_clip(t, &rounded(clip, [0.0; 4], 0.0));
    let (ox, oy) = layrs_core::text_offset(node);
    let origin = t * Affine::translate((ox as f64, oy as f64));
    let shown = node.multiline().then(|| (node.rect.y - oy, node.rect.y + node.rect.h - oy));
    let empty = edit.preedit.is_none() && node.text.as_deref().is_none_or(str::is_empty);
    if focused && !edit.selection.is_collapsed() {
        let tint = s.selection;
        edit.field.boxes(edit.selection.text_range(), shown, |b, _| {
            scene.fill(origin, peniko_color(tint), &KRect::new(b.x0, b.y0, b.x1, b.y1));
        });
    }
    match (&edit.placeholder_layout, empty) {
        (Some(placeholder), true) => {
            paint_text(scene, placeholder, origin, s.placeholder, shown);
        }
        _ => {
            let brush = peniko_color(color);
            for l in edit.field.lines(shown) {
                paint_line(scene, &l.line, origin * Affine::translate((0.0, l.top.round() as f64)), brush);
            }
        }
    }
    if let Some(preedit) = &edit.preedit {
        let below = (s.text.size as f64 * 0.15).max(2.0);
        let mut line = |range: std::ops::Range<usize>, h: f64| {
            edit.field.boxes(range, shown, |b, baseline| {
                let y = (baseline as f64 + below).round();
                scene.fill(origin, peniko_color(color), &KRect::new(b.x0, y, b.x1, y + h));
            });
        };
        line(preedit.range(), 1.0);
        if let Some(target) = preedit.target() {
            line(target, 2.0);
        }
    }
    if focused && caret && edit.shows_caret() {
        let b = edit.field.caret_box(edit.selection.focus(), 1.5);
        let (y0, y1) = if b.y1 - b.y0 >= 1.0 { (b.y0, b.y1) } else { (0.0, layrs_core::line_height(node) as f64) };
        let x = b.x0.round();
        scene.fill(origin, peniko_color(s.caret), &KRect::new(x, y0, x + 1.5, y1));
    }
    scene.pop();
}

fn paint_borders(scene: &mut impl Canvas, t: Affine, rect: Rect, radius: [f32; 4], edges: &[Edge; 4]) {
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
        scene.stroke(t, &stroke, peniko_color(e.color), &rounded(rect, radius, w / 2.0));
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
            scene.fill(t, peniko_color(edge.color), &r);
        }
    }
}

fn paint_text(scene: &mut impl Canvas, layout: &layrs_core::text::TextLayout, origin: Affine, color: Color,
              shown: Option<(f32, f32)>) {
    let brush = peniko_color(color);
    for line in layout.lines() {
        let m = line.metrics();
        if shown.is_some_and(|(top, bottom)| m.block_max_coord < top || m.block_min_coord > bottom) {
            continue;
        }
        paint_line(scene, &line, origin, brush);
    }
}

fn paint_line(scene: &mut impl Canvas, line: &Line<'_, Ink>, origin: Affine, brush: vello::peniko::Color) {
    paint_inked(scene, line, origin, &|_| brush);
}

fn paint_inked(scene: &mut impl Canvas, line: &Line<'_, Ink>, origin: Affine, ink: &impl Fn(Ink) -> vello::peniko::Color) {
    for item in line.items() {
        let PositionedLayoutItem::GlyphRun(run) = item else { continue };
        let font_run = run.run();
        let style = run.style();
        let brush = ink(style.brush);
        let m = font_run.font_metrics();
        let mut rule = |offset: f32, size: f32| {
            let y = (run.baseline() - offset) as f64;
            let x = run.offset() as f64;
            scene.fill(origin, brush, &KRect::new(x, y, x + run.advance() as f64, y + size.max(1.0) as f64));
        };
        if style.underline.is_some() {
            rule(m.underline_offset, m.underline_size);
        }
        if style.strikethrough.is_some() {
            rule(m.strikethrough_offset, m.strikethrough_size);
        }
        let coords = bytemuck::cast_slice(font_run.normalized_coords());
        let glyphs = run.positioned_glyphs().map(|g| (g.id, g.x, g.y));
        scene.glyphs(origin, font_run.font(), font_run.font_size(), coords, glyphs, brush);
    }
}
