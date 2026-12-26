use std::any::Any;
use std::io::Cursor;
use std::sync::Arc;

use image::{DynamicImage, ImageDecoder, ImageReader};
use layrs_core::Picture;
use vello::peniko::{Blob, ImageAlphaType, ImageData, ImageFormat};
use vello_cpu::Pixmap;
use vello_cpu::peniko::ImageAlphaType as CpuAlpha;
use vello_cpu::PixelMetadata;

const MAX_SIDE: u32 = 4096;
const MIN_SIDE: u16 = 16;
const MAX_BYTES: u64 = 512 << 20;

pub struct Level {
    pub(crate) pixmap: Arc<Pixmap>,
    pub(crate) data: ImageData,
}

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
}

pub fn decode(bytes: &[u8]) -> Result<Picture, String> {
    let reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format().map_err(|e| e.to_string())?;
    if reader.format().is_none() {
        return Err("not a PNG, JPEG, WebP or GIF image".into());
    }
    let mut decoder = reader.into_decoder().map_err(|e| e.to_string())?;
    let (w, h) = decoder.dimensions();
    if decoder.total_bytes().max(w as u64 * h as u64 * 4) > MAX_BYTES {
        return Err(format!("the image is too large ({w} x {h})"));
    }
    let orientation = decoder.orientation().map_err(|e| e.to_string())?;
    let mut image = DynamicImage::from_decoder(decoder).map_err(|e| e.to_string())?;
    image.apply_orientation(orientation);
    let size = [image.width() as f32, image.height() as f32];
    if size.contains(&0.0) {
        return Err("the image is empty".into());
    }
    if image.width().max(image.height()) > MAX_SIDE {
        image = image.thumbnail(MAX_SIDE, MAX_SIDE);
    }
    let see_through = image.color().has_alpha();
    let rgba = image.into_rgba8();
    let (w, h) = (rgba.width() as u16, rgba.height() as u16);
    let mut levels = vec![Level::new(rgba.into_raw(), w, h, CpuAlpha::Alpha, see_through)];
    while let Some(last) = levels.last().filter(|l| l.pixmap.width().min(l.pixmap.height()) > MIN_SIDE) {
        let next = last.half();
        levels.push(next);
    }
    let bytes = levels.iter().map(|l| l.pixmap.data_as_u8_slice().len()).sum();
    let pixels: Arc<dyn Any + Send + Sync> = Arc::new(levels);
    Ok(Picture::new(size, bytes, pixels))
}

pub(crate) fn level(picture: &Picture, width: f64, height: f64) -> Option<&Level> {
    let levels = picture.pixels.downcast_ref::<Vec<Level>>()?;
    levels.iter().rev().find(|l| l.pixmap.width() as f64 >= width && l.pixmap.height() as f64 >= height).or(levels.first())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageFormat as Format, Rgba, RgbaImage};

    fn encoded(image: impl Into<DynamicImage>, format: Format) -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        image.into().write_to(&mut out, format).unwrap();
        out.into_inner()
    }

    fn levels(p: &Picture) -> &Vec<Level> {
        p.pixels.downcast_ref().unwrap()
    }

    #[test]
    fn decodes_every_format_and_builds_smaller_levels() {
        let red = RgbaImage::from_pixel(101, 60, Rgba([200, 40, 20, 255]));
        for format in [Format::Png, Format::WebP, Format::Gif, Format::Jpeg] {
            let image = DynamicImage::from(red.clone());
            let bytes = if format == Format::Jpeg { encoded(image.into_rgb8(), format) } else { encoded(image, format) };
            let p = decode(&bytes).unwrap();
            assert_eq!(p.size, [101.0, 60.0]);
            let sizes: Vec<_> = levels(&p).iter().map(|l| (l.data.width, l.data.height)).collect();
            assert_eq!(sizes, [(101, 60), (51, 30), (26, 15)]);
            for l in levels(&p) {
                let px = l.pixmap.sample(l.pixmap.width() - 1, l.pixmap.height() - 1);
                assert!(px.r.abs_diff(200) < 6 && px.g.abs_diff(40) < 6 && px.a == 255, "{format:?} {px:?}");
            }
            assert_eq!(level(&p, 40.0, 24.0).unwrap().data.width, 51);
            assert_eq!(level(&p, 900.0, 900.0).unwrap().data.width, 101);
            assert_eq!(level(&p, 1.0, 1.0).unwrap().data.width, 26);
        }
    }

    #[test]
    fn huge_and_broken_images_are_handled() {
        let wide = decode(&encoded(RgbaImage::new(6000, 30), Format::Png)).unwrap();
        assert_eq!((wide.size, levels(&wide)[0].data.width), ([6000.0, 30.0], 4096));
        assert!(decode(b"hola").is_err_and(|e| e.contains("PNG")));
        let png = encoded(RgbaImage::new(40, 40), Format::Png);
        assert!(decode(&png[..png.len() / 2]).is_err());
        let mut bomb = png.clone();
        bomb[16..24].copy_from_slice(&[0, 0, 0xff, 0xff, 0, 0, 0xff, 0xff]);
        assert!(decode(&bomb).is_err());
    }
}
