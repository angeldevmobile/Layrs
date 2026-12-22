use layrs_core::style::{Color, Edge, Shadow};
use layrs_core::{Kind, NodeId, ROOT, Rect, Ui};
use vello::kurbo::{Affine, Rect as KRect, RoundedRect, RoundedRectRadii, Stroke};
use vello::peniko::{Fill, Mix};
use vello::{Glyph, Scene};

pub use vello;

pub fn peniko_color(c: Color) -> vello::peniko::Color {
    vello::peniko::Color::new([c.r, c.g, c.b, c.a])
}

pub fn paint(ui: &Ui, scene: &mut Scene, scale: f64) {
    paint_node(ui, ROOT, scene, Affine::scale(scale));
}

fn rounded(rect: Rect, radius: [f32; 4], inset: f64) -> RoundedRect {
    let r = KRect::new(rect.x as f64, rect.y as f64, (rect.x + rect.w) as f64, (rect.y + rect.h) as f64).inset(-inset);
    let max = (r.width().min(r.height()) / 2.0).max(0.0);
    let [tl, tr, br, bl] = radius.map(|v| ((v as f64) - inset).clamp(0.0, max));
    RoundedRect::from_rect(r, RoundedRectRadii::new(tl, tr, br, bl))
}

fn shadow_params(shadow: Shadow) -> Option<(f64, f64, f32)> {
    match shadow {
        Shadow::None => None,
        Shadow::Sm => Some((1.0, 2.0, 0.10)),
        Shadow::Md => Some((3.0, 6.0, 0.14)),
        Shadow::Lg => Some((8.0, 14.0, 0.16)),
        Shadow::Xl => Some((16.0, 24.0, 0.20)),
    }
}

fn paint_node(ui: &Ui, id: NodeId, scene: &mut Scene, parent: Affine) {
    let Some(node) = ui.node(id) else { return };
    let s = &node.style;
    if s.hidden || node.rect.w <= 0.0 && node.rect.h <= 0.0 {
        return;
    }
    let rect = node.rect;
    let mut t = parent;
    if s.scale != 1.0 {
        let (cx, cy) = ((rect.x + rect.w / 2.0) as f64, (rect.y + rect.h / 2.0) as f64);
        t = t * Affine::translate((cx, cy)) * Affine::scale(s.scale as f64) * Affine::translate((-cx, -cy));
    }
    let shape = rounded(rect, s.radius, 0.0);
    let faded = s.opacity < 1.0;
    if faded {
        scene.push_layer(Fill::NonZero, Mix::Normal, s.opacity, t, &shape.rect().inflate(64.0, 64.0));
    }

    if let Some((offset, blur, alpha)) = shadow_params(s.shadow) {
        let shadow_t = t * Affine::translate((0.0, offset));
        let radius = s.radius[0].min(rect.w.min(rect.h) / 2.0) as f64;
        scene.draw_blurred_rounded_rect(shadow_t, shape.rect(), peniko_color(Color::BLACK.with_alpha(alpha)), radius, blur / 2.0);
    }
    if s.bg.a > 0.0 {
        scene.fill(Fill::NonZero, t, peniko_color(s.bg), None, &shape);
    }
    paint_borders(scene, t, rect, s.radius, &s.borders);

    if s.clip {
        scene.push_clip_layer(Fill::NonZero, t, &shape);
    }
    if let Some(layout) = &node.text_layout {
        let content = node.content;
        let dy = if node.kind == Kind::Button { ((content.h - layout.height()) / 2.0).max(0.0) } else { 0.0 };
        let origin = t * Affine::translate((content.x as f64, (content.y + dy) as f64));
        let clip_text = s.text.truncate && !s.clip;
        if clip_text {
            scene.push_clip_layer(Fill::NonZero, t, &rounded(content, [0.0; 4], 0.0));
        }
        paint_text(scene, layout, origin, s.color);
        if clip_text {
            scene.pop_layer();
        }
    }
    for child in &node.children {
        paint_node(ui, *child, scene, t);
    }
    if s.clip {
        scene.pop_layer();
    }
    if faded {
        scene.pop_layer();
    }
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
        scene.stroke(&stroke, t, peniko_color(e.color), None, &rounded(rect, radius, -w / 2.0));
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
