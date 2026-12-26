use vello::kurbo::{Affine, BezPath, Rect, Shape, Stroke};
use vello::peniko::{Color, Fill, FontData, ImageBrush, ImageSampler, Mix};
use vello::{Glyph, NormalizedCoord, Scene};
use std::time::Instant;

use layrs_core::Ui;
use vello_cpu::{ImageSource, PixmapMut, RasterizerSettings, RenderContext, RenderMode, RenderSettings, Resources, TargetInit};

use crate::Level;
use crate::damage::{Blit, Damage};

const TOLERANCE: f64 = 0.1;
const FULL_REPAINT: f64 = 0.25;
// Hinted glyphs snap to whole pixels: this keeps baselines at exactly .5 from flipping with float error.
const OFF_TIE: Affine = Affine::new([1.0, 0.0, 0.0, 1.0, 0.0, 0.0037]);

pub trait Canvas {
    fn fill(&mut self, t: Affine, color: Color, shape: &impl Shape);
    fn stroke(&mut self, t: Affine, stroke: &Stroke, color: Color, shape: &impl Shape);
    fn shadow(&mut self, t: Affine, rect: Rect, color: Color, radius: f64, std_dev: f64, area: &BezPath);
    fn image(&mut self, t: Affine, level: &Level, place: Affine, shape: &impl Shape);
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

    fn image(&mut self, t: Affine, level: &Level, place: Affine, shape: &impl Shape) {
        let brush = ImageBrush::new(level.data.clone());
        Scene::fill(self, Fill::NonZero, t, &brush, Some(place), shape);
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

struct CpuCanvas<'a> {
    ctx: &'a mut RenderContext,
    resources: &'a mut Resources,
}

pub struct CpuRenderer {
    full: RenderContext,
    resources: Resources,
    damage: Damage,
    size: (u16, u16),
    repainted: f64,
}

impl CpuRenderer {
    pub fn new(width: u16, height: u16) -> Self {
        let (width, height) = (width.max(1), height.max(1));
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).saturating_sub(1).min(4) as u16;
        let settings = RenderSettings { num_threads: threads, ..Default::default() };
        CpuRenderer {
            full: RenderContext::new_with(width, height, settings),
            resources: Resources::new(),
            damage: Damage::default(),
            size: (width, height),
            repainted: 0.0,
        }
    }

    pub fn size(&self) -> (u16, u16) {
        self.size
    }

    pub fn repainted(&self) -> f64 {
        self.repainted
    }

    pub fn render(&mut self, ui: &Ui, scale: f64, base: Color, pixels: &mut [u32], fresh: bool, now: Instant) -> Vec<Rect> {
        let (width, height) = self.size;
        let window = Rect::new(0.0, 0.0, width as f64, height as f64);
        let (blit, changed) = self.damage.update(ui, scale, window, now);
        let area: f64 = changed.iter().map(Rect::area).sum();
        let full = fresh || area > FULL_REPAINT * window.area();
        let rects = if full { vec![window] } else { changed };
        self.repainted = rects.iter().map(Rect::area).sum::<f64>() / window.area();
        let blit = blit.filter(|_| !full);
        if let Some(b) = blit {
            shift_pixels(pixels, width as usize, b);
        }
        let bytes: &mut [u8] = bytemuck::cast_slice_mut(pixels);
        for r in &rects {
            let (w, h) = (r.width() as u16, r.height() as u16);
            let mut small;
            let ctx = if (w, h) == self.size {
                &mut self.full
            } else {
                small = RenderContext::new_with(w, h, RenderSettings { num_threads: 0, ..Default::default() });
                &mut small
            };
            ctx.reset();
            ctx.set_paint(base);
            ctx.fill_rect(&Rect::new(0.0, 0.0, w as f64, h as f64));
            let shift = Affine::translate((-r.x0, -r.y0)) * Affine::scale(scale);
            let k = 1.0 / scale as f32;
            let cull = layrs_core::Rect {
                x: r.x0 as f32 * k - 1.0,
                y: r.y0 as f32 * k - 1.0,
                w: r.width() as f32 * k + 2.0,
                h: r.height() as f32 * k + 2.0,
            };
            crate::paint_region(ui, &mut CpuCanvas { ctx, resources: &mut self.resources }, shift, cull, now);
            ctx.flush();
            let target = PixmapMut::new(width, height, &mut *bytes).expect("buffer del tamaño de la ventana");
            let settings = RasterizerSettings {
                render_mode: RenderMode::OptimizeSpeed,
                target_init: TargetInit::SrcOver,
                offset: (r.x0 as i32, r.y0 as i32),
                ..Default::default()
            };
            ctx.render_with(target, &mut self.resources, settings);
            to_bgra(bytes, width as usize, r);
        }
        rects.into_iter().chain(blit.map(|b| b.region)).collect()
    }
}

fn shift_pixels(pixels: &mut [u32], width: usize, b: Blit) {
    let (dx, dy) = (b.dx as isize, b.dy as isize);
    let r = b.region;
    let (x0, x1, y0, y1) = (r.x0 as isize, r.x1 as isize, r.y0 as isize, r.y1 as isize);
    let (left, right) = ((x0 + dx).max(x0), (x1 + dx).min(x1));
    if right <= left {
        return;
    }
    let len = (right - left) as usize;
    let w = width as isize;
    let mut copy = |y: isize| {
        let src = ((y - dy) * w + left - dx) as usize;
        pixels.copy_within(src..src + len, (y * w + left) as usize);
    };
    let rows = (y0 + dy).max(y0)..(y1 + dy).min(y1);
    if dy > 0 {
        rows.rev().for_each(&mut copy);
    } else {
        rows.for_each(&mut copy);
    }
}

fn to_bgra(bytes: &mut [u8], width: usize, r: &Rect) {
    let (x0, x1) = (r.x0 as usize, r.x1 as usize);
    for y in r.y0 as usize..r.y1 as usize {
        for px in bytes[(y * width + x0) * 4..(y * width + x1) * 4].as_chunks_mut::<4>().0 {
            px.swap(0, 2);
        }
    }
}

impl CpuCanvas<'_> {
    fn path(shape: &impl Shape) -> vello::kurbo::BezPath {
        shape.to_path(TOLERANCE)
    }
}

impl Canvas for CpuCanvas<'_> {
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

    fn image(&mut self, t: Affine, level: &Level, place: Affine, shape: &impl Shape) {
        self.ctx.set_transform(t);
        self.ctx.set_paint_transform(place);
        self.ctx.set_paint(ImageBrush { image: ImageSource::Pixmap(level.pixmap.clone()), sampler: ImageSampler::default() });
        match shape.as_rect() {
            Some(r) => self.ctx.fill_rect(&r),
            None => self.ctx.fill_path(&Self::path(shape)),
        }
        self.ctx.reset_paint_transform();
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
        self.ctx.set_transform(OFF_TIE * t);
        self.ctx.set_paint(color);
        let _ = self
            .ctx
            .glyph_run(self.resources, font)
            .font_size(size)
            .normalized_coords(bytemuck::cast_slice(coords))
            .fill_glyphs(glyphs.map(|(id, x, y)| vello_cpu::Glyph { id, x, y }));
    }
}
