use std::io::{BufRead, Cursor, Seek};
use std::sync::{Arc, LazyLock};

use image::codecs::{gif::GifDecoder, png::PngDecoder, webp::WebPDecoder};
use image::metadata::{LoopCount, Orientation};
use image::{AnimationDecoder, DynamicImage, ImageDecoder, ImageFormat as Format, ImageReader, RgbaImage};
use layrs_core::{Picture, Timeline};
use moxcms::{ColorProfile, DataColorSpace, Layout, TransformOptions};
use resvg::{tiny_skia, usvg};
use vello::peniko::{Blob, ImageAlphaType, ImageData, ImageFormat};
use vello_cpu::peniko::ImageAlphaType as CpuAlpha;
use vello_cpu::{PixelMetadata, Pixmap};

const MAX_SIDE: u32 = 4096;
const MIN_SIDE: u16 = 16;
const MAX_BYTES: u64 = 512 << 20;
const MAX_ANIMATION: usize = 96 << 20;
const FRAME_COST: usize = 512;
const SVG_SIDE: (f32, f32) = (512.0, 2048.0);

pub struct Level {
    pub(crate) pixmap: Arc<Pixmap>,
    pub(crate) data: ImageData,
}

type Levels = Vec<Level>;

struct Bytes(Arc<Pixmap>);

impl AsRef<[u8]> for Bytes {
    fn as_ref(&self) -> &[u8] {
        self.0.data_as_u8_slice()
    }
}

impl Level {
    fn new(rgba: Vec<u8>, width: u16, height: u16, alpha: CpuAlpha, see_through: bool) -> Level {
        let meta = PixelMetadata { alpha_type: alpha, may_have_transparency: see_through };
        let pixmap = Arc::new(Pixmap::from_parts(rgba.into_boxed_slice().into_vec(), width, height, meta));
        let data = ImageData {
            data: Blob::new(Arc::new(Bytes(pixmap.clone()))),
            format: ImageFormat::Rgba8,
            alpha_type: ImageAlphaType::AlphaPremultiplied,
            width: width as u32,
            height: height as u32,
        };
        Level { pixmap, data }
    }

    fn half(&self) -> Level {
        let (w, h) = (self.pixmap.width() as usize, self.pixmap.height() as usize);
        let (nw, nh) = (w.div_ceil(2), h.div_ceil(2));
        let src = self.pixmap.data_as_u8_slice();
        let mut out = Vec::with_capacity(nw * nh * 4);
        for y in 0..nh {
            let (a, b) = (2 * y * w * 4, (2 * y + 1).min(h - 1) * w * 4);
            for x in 0..nw {
                let (l, r) = (2 * x * 4, (2 * x + 1).min(w - 1) * 4);
                for c in 0..4 {
                    let sum: u32 = [a + l, a + r, b + l, b + r].iter().map(|i| src[i + c] as u32).sum();
                    out.push(((sum + 2) / 4) as u8);
                }
            }
        }
        Level::new(out, nw as u16, nh as u16, CpuAlpha::AlphaPremultiplied, self.pixmap.may_have_transparency())
    }

    fn side(&self) -> u16 {
        self.pixmap.width().min(self.pixmap.height())
    }
}

fn levels(first: Level) -> Levels {
    let mut levels = vec![first];
    while let Some(last) = levels.last().filter(|l| l.side() > MIN_SIDE) {
        let next = last.half();
        levels.push(next);
    }
    levels
}

fn weight(levels: &Levels) -> usize {
    levels.iter().map(|l| l.pixmap.data_as_u8_slice().len()).sum()
}

fn from_rgba(rgba: RgbaImage, see_through: bool) -> Levels {
    let (w, h) = (rgba.width() as u16, rgba.height() as u16);
    levels(Level::new(rgba.into_raw(), w, h, CpuAlpha::Alpha, see_through))
}

fn picture(size: [f32; 2], frames: Vec<Levels>, timeline: Option<Timeline>) -> Picture {
    let bytes = frames.iter().map(weight).sum();
    Picture::new(size, bytes, Arc::new(frames), timeline)
}

fn text(e: impl ToString) -> String {
    e.to_string()
}

fn is_svg(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(4096)];
    let head = head.strip_prefix(b"\xef\xbb\xbf").unwrap_or(head).trim_ascii_start();
    head.starts_with(b"<") && head.windows(4).any(|w| w == b"<svg")
}

fn root(svg: &[u8]) -> Option<Vec<u8>> {
    let start = svg.windows(4).position(|w| w == b"<svg")?;
    let mut quote = None;
    let end = svg[start..].iter().position(|c| {
        match (quote, c) {
            (Some(q), c) if q == *c => quote = None,
            (None, b'"' | b'\'') => quote = Some(*c),
            (None, b'>') => return true,
            _ => {}
        }
        false
    })?;
    let tag = &svg[start..start + end];
    let tag = tag.strip_suffix(b"/").unwrap_or(tag);
    let has = |name: &[u8]| tag.windows(name.len()).any(|w| w == name);
    (has(b"viewBox") || has(b"width") && has(b"height")).then(|| [tag, b"/>"].concat())
}

fn oriented([w, h]: [u32; 2], o: Orientation) -> [f32; 2] {
    let turned = matches!(o, Orientation::Rotate90 | Orientation::Rotate270 | Orientation::Rotate90FlipH | Orientation::Rotate270FlipH);
    if turned { [h as f32, w as f32] } else { [w as f32, h as f32] }
}

pub fn probe(head: &[u8]) -> Option<[f32; 2]> {
    if is_svg(head) {
        let size = tree(&root(head)?, None).ok()?.size();
        return Some([size.width(), size.height()]);
    }
    let mut decoder = ImageReader::new(Cursor::new(head)).with_guessed_format().ok()?.into_decoder().ok()?;
    let (w, h) = decoder.dimensions();
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    (w > 0 && h > 0).then(|| oriented([w, h], orientation))
}

pub fn decode(bytes: &[u8]) -> Result<Picture, String> {
    if is_svg(bytes) {
        return svg(bytes);
    }
    let reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format().map_err(text)?;
    let Some(format) = reader.format() else {
        return Err("not a PNG, JPEG, WebP, GIF or SVG image".into());
    };
    let mut decoder = reader.into_decoder().map_err(text)?;
    let (w, h) = decoder.dimensions();
    if w == 0 || h == 0 {
        return Err("the image is empty".into());
    }
    if decoder.total_bytes().max(w as u64 * h as u64 * 4) > MAX_BYTES {
        return Err(format!("the image is too large ({w} x {h})"));
    }
    if let Some(animated) = animation(bytes, format)? {
        return Ok(animated);
    }
    let orientation = decoder.orientation().map_err(text)?;
    let profile = decoder.icc_profile().ok().flatten();
    let mut image = DynamicImage::from_decoder(decoder).map_err(text)?;
    image.apply_orientation(orientation);
    let size = [image.width() as f32, image.height() as f32];
    if image.width().max(image.height()) > MAX_SIDE {
        image = image.thumbnail(MAX_SIDE, MAX_SIDE);
    }
    let see_through = image.color().has_alpha();
    let mut rgba = image.into_rgba8();
    if let Some(profile) = profile {
        to_srgb(&mut rgba, &profile);
    }
    Ok(picture(size, vec![from_rgba(rgba, see_through)], None))
}

fn to_srgb(image: &mut RgbaImage, profile: &[u8]) {
    let Ok(profile) = ColorProfile::new_from_slice(profile) else { return };
    if profile.color_space != DataColorSpace::Rgb {
        return;
    }
    let srgb = ColorProfile::new_srgb();
    let Ok(convert) = profile.create_transform_8bit(Layout::Rgba, &srgb, Layout::Rgba, TransformOptions::default()) else {
        return;
    };
    let row = image.width() as usize * 4;
    let mut out = vec![0; row];
    for line in image.chunks_exact_mut(row) {
        if convert.transform(line, &mut out).is_ok() {
            line.copy_from_slice(&out);
        }
    }
}

fn animation(bytes: &[u8], format: Format) -> Result<Option<Picture>, String> {
    let source = Cursor::new(bytes);
    match format {
        Format::Gif => frames(GifDecoder::new(source).map_err(text)?),
        Format::WebP => {
            let decoder = WebPDecoder::new(source).map_err(text)?;
            if decoder.has_animation() { frames(decoder) } else { Ok(None) }
        }
        Format::Png => apng(PngDecoder::new(source).map_err(text)?),
        _ => Ok(None),
    }
}

fn apng<R: BufRead + Seek>(decoder: PngDecoder<R>) -> Result<Option<Picture>, String> {
    if decoder.is_apng().map_err(text)? { frames(decoder.apng().map_err(text)?) } else { Ok(None) }
}

fn frames<'a>(decoder: impl AnimationDecoder<'a>) -> Result<Option<Picture>, String> {
    let plays = match decoder.loop_count() {
        LoopCount::Infinite => None,
        LoopCount::Finite(n) => Some(n.get()),
    };
    let (mut kept, mut ends): (Vec<Levels>, Vec<u32>) = (Vec::new(), Vec::new());
    let (mut size, mut total, mut skip, mut end) = ([0.0; 2], 0, 0, 0u32);
    for frame in decoder.into_frames() {
        let Ok(frame) = frame else {
            if kept.is_empty() {
                return Err("the image is damaged".into());
            }
            break;
        };
        let (n, d) = frame.delay().numer_denom_ms();
        let wait = n / d.max(1);
        end = end.saturating_add(if wait < 20 { 100 } else { wait });
        let rgba = frame.into_buffer();
        size = [rgba.width() as f32, rgba.height() as f32];
        let mut made = from_rgba(rgba, true);
        made.drain(..skip.min(made.len() - 1));
        total += weight(&made) + FRAME_COST;
        kept.push(made);
        ends.push(end);
        while total > MAX_ANIMATION && kept[0].len() > 1 {
            skip += 1;
            for levels in &mut kept {
                levels.remove(0);
            }
            total = kept.iter().map(|l| weight(l) + FRAME_COST).sum();
        }
        if total > MAX_ANIMATION {
            break;
        }
    }
    if kept.is_empty() {
        return Err("the image is empty".into());
    }
    let timeline = (kept.len() > 1).then_some(Timeline { ends, plays });
    Ok(Some(picture(size, kept, timeline)))
}

fn tree(bytes: &[u8], font: Option<&dyn usvg::FontResolver>) -> Result<usvg::Tree, String> {
    let mut resolvers = usvg::Resolvers::default();
    if let Some(font) = font {
        resolvers.font = font;
    }
    resolvers.image_href.resolve_string = Box::new(|_, _, _| None);
    usvg::Tree::from_data(bytes, &usvg::Options::default(), &resolvers).map_err(text)
}

fn svg(bytes: &[u8]) -> Result<Picture, String> {
    static FONTS: LazyLock<usvg::FontdbResolver> = LazyLock::new(usvg::FontdbResolver::system);
    let tree = tree(bytes, Some(&*FONTS))?;
    let (w, h) = (tree.size().width(), tree.size().height());
    let long = w.max(h);
    let k = (long * 2.0).clamp(SVG_SIDE.0, SVG_SIDE.1) / long;
    let (pw, ph) = (((w * k).round() as u32).max(1), ((h * k).round() as u32).max(1));
    let mut map = tiny_skia::Pixmap::new(pw, ph).ok_or("the image is empty")?;
    let fit = tiny_skia::Transform::from_scale(pw as f32 / w, ph as f32 / h);
    resvg::render(&tree, fit, &mut map.as_mut());
    let first = Level::new(map.take(), pw as u16, ph as u16, CpuAlpha::AlphaPremultiplied, true);
    Ok(picture([w, h], vec![levels(first)], None))
}

pub(crate) fn level(picture: &Picture, frame: usize, width: f64, height: f64) -> Option<&Level> {
    let frames = picture.pixels.downcast_ref::<Vec<Levels>>()?;
    let levels = frames.get(frame)?;
    levels.iter().rev().find(|l| l.pixmap.width() as f64 >= width && l.pixmap.height() as f64 >= height).or(levels.first())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::codecs::gif::{GifEncoder, Repeat};
    use image::{Delay, Frame, Rgba};

    fn encoded(image: impl Into<DynamicImage>, format: Format) -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        image.into().write_to(&mut out, format).unwrap();
        out.into_inner()
    }

    fn frames_of(p: &Picture) -> &Vec<Levels> {
        p.pixels.downcast_ref().unwrap()
    }

    #[test]
    fn decodes_every_format_and_builds_smaller_levels() {
        let red = RgbaImage::from_pixel(101, 60, Rgba([200, 40, 20, 255]));
        for format in [Format::Png, Format::WebP, Format::Gif, Format::Jpeg] {
            let image = DynamicImage::from(red.clone());
            let bytes = if format == Format::Jpeg { encoded(image.into_rgb8(), format) } else { encoded(image, format) };
            let p = decode(&bytes).unwrap();
            assert_eq!((p.size, probe(&bytes)), ([101.0, 60.0], Some([101.0, 60.0])));
            assert!(p.timeline.is_none());
            let sizes: Vec<_> = frames_of(&p)[0].iter().map(|l| (l.data.width, l.data.height)).collect();
            assert_eq!(sizes, [(101, 60), (51, 30), (26, 15)]);
            for l in &frames_of(&p)[0] {
                let px = l.pixmap.sample(l.pixmap.width() - 1, l.pixmap.height() - 1);
                assert!(px.r.abs_diff(200) < 6 && px.g.abs_diff(40) < 6 && px.a == 255, "{format:?} {px:?}");
            }
            assert_eq!(level(&p, 0, 40.0, 24.0).unwrap().data.width, 51);
            assert_eq!(level(&p, 0, 900.0, 900.0).unwrap().data.width, 101);
            assert_eq!(level(&p, 0, 1.0, 1.0).unwrap().data.width, 26);
        }
    }

    #[test]
    fn huge_and_broken_images_are_handled() {
        let wide = decode(&encoded(RgbaImage::new(6000, 30), Format::Png)).unwrap();
        assert_eq!((wide.size, frames_of(&wide)[0][0].data.width), ([6000.0, 30.0], 4096));
        assert!(decode(b"hola").is_err_and(|e| e.contains("PNG")));
        assert!(probe(b"hola").is_none());
        let png = encoded(RgbaImage::new(40, 40), Format::Png);
        assert!(decode(&png[..png.len() / 2]).is_err());
        let mut bomb = png.clone();
        bomb[16..24].copy_from_slice(&[0, 0, 0xff, 0xff, 0, 0, 0xff, 0xff]);
        assert!(decode(&bomb).is_err());
    }

    fn gif(side: u32, waits: &[u32], repeat: Repeat) -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = GifEncoder::new_with_speed(&mut out, 30);
        encoder.set_repeat(repeat).unwrap();
        for (i, wait) in waits.iter().enumerate() {
            let shade = RgbaImage::from_pixel(side, side, Rgba([(i * 80 % 256) as u8, 0, 0, 255]));
            encoder.encode_frame(Frame::from_parts(shade, 0, 0, Delay::from_numer_denom_ms(*wait, 1))).unwrap();
        }
        drop(encoder);
        out
    }

    #[test]
    fn animations_keep_their_frames_and_times() {
        let p = decode(&gif(20, &[50, 0, 200], Repeat::Finite(3))).unwrap();
        let t = p.timeline.as_ref().unwrap();
        assert_eq!((t.ends.as_slice(), t.plays), (&[50, 150, 350][..], Some(3)));
        let shades: Vec<u8> = frames_of(&p).iter().map(|f| f[0].pixmap.sample(0, 0).r).collect();
        assert!(shades[0] < 5 && shades[1].abs_diff(80) < 5 && shades[2].abs_diff(160) < 5, "{shades:?}");
        assert!(decode(&gif(20, &[50, 50], Repeat::Infinite)).unwrap().timeline.unwrap().plays.is_none());

        let long = decode(&gif(1000, &[40; 24], Repeat::Infinite)).unwrap();
        assert!(long.bytes <= MAX_ANIMATION && long.size == [1000.0, 1000.0]);
        assert_eq!(frames_of(&long).len(), 24);
        assert!(frames_of(&long).iter().all(|f| f[0].data.width == frames_of(&long)[0][0].data.width));
    }

    #[test]
    fn svg_is_drawn_sharp_and_reads_no_files() {
        let secret = std::env::temp_dir().join("layrs-secreto.png");
        std::fs::write(&secret, encoded(RgbaImage::from_pixel(8, 8, Rgba([0, 0, 255, 255])), Format::Png)).unwrap();
        let path = secret.display().to_string().replace('\\', "/");
        let code = format!(
            r##"<?xml version="1.0"?><svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="24" height="12"
            viewBox="0 0 24 12"><rect width="12" height="12" fill="#f00"/><image xlink:href="{path}" x="12" width="12" height="12"/></svg>"##
        );
        let p = decode(code.as_bytes()).unwrap();
        std::fs::remove_file(&secret).unwrap();
        assert_eq!(probe(code.as_bytes()), Some([24.0, 12.0]));
        let first = &frames_of(&p)[0][0];
        assert_eq!((p.size, first.data.width, first.data.height), ([24.0, 12.0], 512, 256));
        let (left, right) = (first.pixmap.sample(100, 100), first.pixmap.sample(400, 100));
        assert_eq!((left.r, left.a, right.a), (255, 255, 0));
        assert!(decode(b"<svg xmlns='http://www.w3.org/2000/svg'><rect").is_err());
    }

    #[test]
    fn measuring_an_svg_ignores_what_it_draws() {
        let sized = |attrs: &str, body: &str| format!("<!-- a > b --><svg xmlns='http://www.w3.org/2000/svg' {attrs}>{body}</svg>");
        for attrs in ["width='30' height='20'", "viewBox='0 0 7 9'", "width='2in' height='50%' viewBox='0 0 4 4'", "width='10' viewBox='0 0 4 2' id='a>b'"] {
            let code = sized(attrs, "<rect width='90' height='90'/>");
            assert_eq!(probe(code.as_bytes()), Some(decode(code.as_bytes()).unwrap().size), "{attrs}");
        }
        let mut body = "<g id='a0'><rect width='5' height='5'/></g>".to_string();
        for i in 1..18 {
            body += &format!("<g id='a{i}'><use href='#a{0}'/><use href='#a{0}'/></g>", i - 1);
        }
        let code = sized("width='30' height='20'", &body);
        let start = std::time::Instant::now();
        assert_eq!(probe(code.as_bytes()), Some([30.0, 20.0]));
        assert!(start.elapsed().as_millis() < 500);
    }

    #[test]
    fn endless_tiny_frames_stop() {
        let p = decode(&gif(1, &[20; 300_000], Repeat::Infinite)).unwrap();
        assert!(frames_of(&p).len() < 200_000);
    }

    #[test]
    fn colour_profiles_become_srgb() {
        let wide = ColorProfile::new_display_p3().encode().unwrap();
        let mut image = RgbaImage::from_pixel(4, 2, Rgba([200, 100, 100, 77]));
        to_srgb(&mut image, &wide);
        let px = image.get_pixel(3, 1).0;
        assert!(px[0] > 205 && px[1] < 100 && px[3] == 77, "{px:?}");
        let before = image.clone();
        to_srgb(&mut image, &ColorProfile::new_srgb().encode().unwrap());
        assert!(image.iter().zip(before.iter()).all(|(a, b)| a.abs_diff(*b) < 2));
        to_srgb(&mut image, b"basura");
    }
}
