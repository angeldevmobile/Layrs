use vello::kurbo::{Affine, BezPath, Rect, Shape, Stroke};
use vello::peniko::{Color, Fill, FontData, Mix};
use vello::{Glyph, NormalizedCoord, Scene};
use vello_cpu::{Pixmap, RenderContext, RenderMode, RenderSettings, Resources};

const TOLERANCE: f64 = 0.1;

pub trait Canvas {
    fn fill(&mut self, t: Affine, color: Color, shape: &impl Shape);
    fn stroke(&mut self, t: Affine, stroke: &Stroke, color: Color, shape: &impl Shape);
    fn shadow(&mut self, t: Affine, rect: Rect, color: Color, radius: f64, std_dev: f64, area: &BezPath);
    fn push_opacity(&mut self, t: Affine, opacity: f32, bounds: Rect);
    fn push_clip(&mut self, t: Affine, shape: &impl Shape);
    fn pop(&mut self);
    fn glyphs(
        &mut self,
        t: Affine,
        font: &FontData,
        size: f32,
        coords: &[NormalizedCoord],
        glyphs: impl Iterator<Item = (u32, f32, f32)> + Clone,
        color: Color,
    );
}

impl Canvas for Scene {
    fn fill(&mut self, t: Affine, color: Color, shape: &impl Shape) {
        Scene::fill(self, Fill::NonZero, t, color, None, shape);
    }

    fn stroke(&mut self, t: Affine, stroke: &Stroke, color: Color, shape: &impl Shape) {
        Scene::stroke(self, stroke, t, color, None, shape);
    }

    fn shadow(&mut self, t: Affine, rect: Rect, color: Color, radius: f64, std_dev: f64, area: &BezPath) {
        self.push_clip_layer(Fill::NonZero, t, area);
        self.draw_blurred_rounded_rect(t, rect, color, radius, std_dev);
        self.pop_layer();
    }

    fn push_opacity(&mut self, t: Affine, opacity: f32, bounds: Rect) {
        self.push_layer(Fill::NonZero, Mix::Normal, opacity, t, &bounds);
    }

    fn push_clip(&mut self, t: Affine, shape: &impl Shape) {
        self.push_clip_layer(Fill::NonZero, t, shape);
    }

    fn pop(&mut self) {
        self.pop_layer();
    }

    fn glyphs(
        &mut self,
        t: Affine,
        font: &FontData,
        size: f32,
        coords: &[NormalizedCoord],
        glyphs: impl Iterator<Item = (u32, f32, f32)> + Clone,
        color: Color,
    ) {
        self.draw_glyphs(font)
            .font_size(size)
            .normalized_coords(coords)
            .transform(t)
            .brush(color)
            .draw(Fill::NonZero, glyphs.map(|(id, x, y)| Glyph { id, x, y }));
    }
}

pub struct CpuCanvas {
    ctx: RenderContext,
    resources: Resources,
    pixmap: Pixmap,
}

impl CpuCanvas {
    pub fn new(width: u16, height: u16) -> Self {
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).saturating_sub(1).min(4) as u16;
        let settings = RenderSettings { num_threads: threads, ..Default::default() };
        CpuCanvas {
            ctx: RenderContext::new_with(width.max(1), height.max(1), settings),
            resources: Resources::new(),
            pixmap: Pixmap::new(width.max(1), height.max(1)),
        }
    }

    pub fn size(&self) -> (u16, u16) {
        (self.ctx.width(), self.ctx.height())
    }

    pub fn begin(&mut self, base: Color) {
        self.ctx.reset();
        self.ctx.set_transform(Affine::IDENTITY);
        self.ctx.set_paint(base);
        self.ctx.fill_rect(&Rect::new(0.0, 0.0, self.ctx.width() as f64, self.ctx.height() as f64));
    }

    pub fn finish(&mut self) -> &Pixmap {
        self.ctx.flush();
        let settings = vello_cpu::RasterizerSettings { render_mode: RenderMode::OptimizeSpeed, ..Default::default() };
        self.ctx.render_with(&mut self.pixmap, &mut self.resources, settings);
        &self.pixmap
    }

    fn path(shape: &impl Shape) -> vello::kurbo::BezPath {
        shape.to_path(TOLERANCE)
    }
}

impl Canvas for CpuCanvas {
    fn fill(&mut self, t: Affine, color: Color, shape: &impl Shape) {
        self.ctx.set_transform(t);
        self.ctx.set_paint(color);
        match shape.as_rect() {
            Some(r) => self.ctx.fill_rect(&r),
            None => self.ctx.fill_path(&Self::path(shape)),
        }
    }

    fn stroke(&mut self, t: Affine, stroke: &Stroke, color: Color, shape: &impl Shape) {
        self.ctx.set_transform(t);
        self.ctx.set_paint(color);
        self.ctx.set_stroke(stroke.clone());
        self.ctx.stroke_path(&Self::path(shape));
    }

    fn shadow(&mut self, t: Affine, rect: Rect, color: Color, radius: f64, std_dev: f64, area: &BezPath) {
        self.ctx.set_transform(t);
        self.ctx.set_paint(color);
        self.ctx.fill_blurred_rounded_rect_in(area, &rect, radius as f32, std_dev as f32, false);
    }

    fn push_opacity(&mut self, _t: Affine, opacity: f32, _bounds: Rect) {
        self.ctx.push_opacity_layer(opacity);
    }

    fn push_clip(&mut self, t: Affine, shape: &impl Shape) {
        self.ctx.set_transform(t);
        self.ctx.push_clip_layer(&Self::path(shape));
    }

    fn pop(&mut self) {
        self.ctx.pop_layer();
    }

    fn glyphs(
        &mut self,
        t: Affine,
        font: &FontData,
        size: f32,
        coords: &[NormalizedCoord],
        glyphs: impl Iterator<Item = (u32, f32, f32)> + Clone,
        color: Color,
    ) {
        self.ctx.set_transform(t);
        self.ctx.set_paint(color);
        let _ = self
            .ctx
            .glyph_run(&mut self.resources, font)
            .font_size(size)
            .normalized_coords(bytemuck::cast_slice(coords))
            .fill_glyphs(glyphs.map(|(id, x, y)| vello_cpu::Glyph { id, x, y }));
    }
}
