use layrs_core::{Node, Shape, Ui};
use vello::kurbo::{Affine, BezPath, Ellipse, Point, Shape as _, Stroke};

use crate::{Canvas, paint_text, peniko_color, rounded};

fn line(points: &[f32], closed: bool, smooth: bool) -> BezPath {
    let at: Vec<Point> = points.as_chunks::<2>().0.iter().map(|[x, y]| Point::new(*x as f64, *y as f64)).collect();
    let mut path = BezPath::new();
    let Some(first) = at.first() else { return path };
    path.move_to(*first);
    if smooth && at.len() > 2 {
        let slope = |a: Point, b: Point| if b.x == a.x { 0.0 } else { (b.y - a.y) / (b.x - a.x) };
        let tangent = |i: usize| {
            if i == 0 {
                return slope(at[0], at[1]);
            }
            if i + 1 == at.len() {
                return slope(at[i - 1], at[i]);
            }
            let (a, b) = (slope(at[i - 1], at[i]), slope(at[i], at[i + 1]));
            if a * b <= 0.0 { 0.0 } else { 2.0 * a * b / (a + b) }
        };
        for i in 1..at.len() {
            let third = (at[i].x - at[i - 1].x) / 3.0;
            let from = Point::new(at[i - 1].x + third, at[i - 1].y + tangent(i - 1) * third);
            let to = Point::new(at[i].x - third, at[i].y - tangent(i) * third);
            path.curve_to(from, to, at[i]);
        }
    } else {
        at[1..].iter().for_each(|p| path.line_to(*p));
    }
    if closed {
        path.close_path();
    }
    path
}

fn sector([x, y]: [f32; 2], outer: f32, inner: f32, from: f32, to: f32) -> BezPath {
    let center = Point::new(x as f64, y as f64);
    let (start, sweep) = ((from as f64 - 90.0).to_radians(), ((to - from) as f64).clamp(-360.0, 360.0).to_radians());
    let whole = sweep.abs() >= std::f64::consts::TAU - 1e-6;
    let arc = |radius: f64, start: f64, sweep: f64| vello::kurbo::Arc::new(center, (radius, radius), start, sweep, 0.0);
    let mut path: BezPath = arc(outer as f64, start, sweep).path_elements(0.05).collect();
    if whole {
        path.close_path();
    }
    if inner > 0.0 {
        let back = arc(inner as f64, start + sweep, -sweep).path_elements(0.05);
        for (i, element) in back.enumerate() {
            match (i, element) {
                (0, vello::kurbo::PathEl::MoveTo(p)) if !whole => path.line_to(p),
                (_, element) => path.push(element),
            }
        }
    } else if !whole {
        path.line_to(center);
    }
    path.close_path();
    path
}

pub(crate) fn paint(ui: &Ui, node: &Node, scene: &mut impl Canvas, t: Affine) {
    let Some(drawing) = node.extra.as_ref().and_then(|e| e.drawing.as_ref()) else { return };
    let t = t * Affine::translate((node.rect.x as f64, node.rect.y as f64));
    for op in &drawing.ops {
        let path = match &op.shape {
            Shape::Path { points, closed, smooth } => line(points, *closed, *smooth),
            Shape::Svg(path) => BezPath::from_svg(path).unwrap_or_default(),
            Shape::Rect { rect, radius } => rounded(*rect, *radius, 0.0).to_path(0.05),
            Shape::Ellipse { at, radius } => {
                Ellipse::new((at[0] as f64, at[1] as f64), (radius[0] as f64, radius[1] as f64), 0.0).to_path(0.05)
            }
            Shape::Arc { at, outer, inner, from, to } => sector(*at, *outer, *inner, *from, *to),
            Shape::Text { at, anchor, layout, .. } => {
                if let (Some(layout), Some(fill)) = (layout, &op.fill) {
                    let (x, y) = (at[0] - layout.width() * anchor[0], at[1] - layout.height() * anchor[1]);
                    paint_text(scene, layout, t * Affine::translate((x as f64, y as f64)), ui.color(fill), None);
                }
                continue;
            }
        };
        if path.elements().is_empty() {
            continue;
        }
        if let Some(fill) = &op.fill {
            scene.fill(t, peniko_color(ui.color(fill)), &path);
        }
        if let Some(color) = &op.stroke
            && op.width > 0.0
        {
            let mut stroke = Stroke::new(op.width as f64);
            if op.dashed {
                stroke = stroke.with_dashes(0.0, [6.0, 4.0]);
            }
            scene.stroke(t, &stroke, peniko_color(ui.color(color)), &path);
        }
    }
}
