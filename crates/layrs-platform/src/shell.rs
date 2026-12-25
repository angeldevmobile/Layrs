use std::path::Path;
use std::time::Instant;

use layrs_core::{Command, Kind, ROOT, Ui, next_id};
use layrs_render::CpuRenderer;
use layrs_style::{Color, Decl, Value};

#[derive(Clone, Debug, PartialEq)]
pub enum MenuEntry {
    Separator,
    Item { id: u64, label: String, key: Option<String>, enabled: bool, checked: Option<bool> },
    Submenu { id: u64, label: String, enabled: bool, items: Vec<MenuEntry> },
}

#[derive(Clone, Debug, Default)]
pub struct MenuUpdate {
    pub id: u64,
    pub label: Option<String>,
    pub enabled: Option<bool>,
    pub checked: Option<bool>,
}

#[derive(Debug)]
pub enum Shell {
    MenuBar(Option<Vec<MenuEntry>>),
    Popup(Vec<MenuEntry>),
    Update(MenuUpdate),
    Tray { id: u64, image: Image, tooltip: String, close_to_tray: bool },
    TrayImage(Image),
    TrayTooltip(String),
    TrayMenu(Vec<MenuEntry>),
    RemoveTray,
    Notify { id: u64, title: String, body: String },
    Show,
    Hide,
    Quit,
}

pub fn decl(pairs: &[(&str, Value)]) -> Decl {
    Decl::parse(&pairs.iter().map(|(k, v)| (k.to_string(), v.clone())).collect::<Vec<_>>()).expect("valid style")
}

#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

impl Image {
    pub fn png(path: &Path) -> Result<Image, String> {
        let fail = |e: String| format!("no se pudo leer el icono {}: {e}", path.display());
        let file = std::fs::File::open(path).map_err(|e| fail(e.to_string()))?;
        let mut decoder = png::Decoder::new(std::io::BufReader::new(file));
        decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
        let mut reader = decoder.read_info().map_err(|e| fail(e.to_string()))?;
        let size = reader.output_buffer_size().ok_or_else(|| fail("es demasiado grande".into()))?;
        let mut data = vec![0; size];
        let info = reader.next_frame(&mut data).map_err(|e| fail(e.to_string()))?;
        data.truncate(info.buffer_size());
        let rgba = match info.color_type {
            png::ColorType::Rgba => data,
            png::ColorType::GrayscaleAlpha => data.chunks_exact(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
            other => return Err(fail(format!("formato {other:?} no soportado"))),
        };
        Ok(Image { rgba, width: info.width, height: info.height })
    }

    pub fn icon(name: &str, color: Color) -> Image {
        const SIZE: u32 = 32;
        let side = SIZE as f64;
        let mut ui = Ui::new();
        ui.resize(SIZE as f32, SIZE as f32);
        let decl = decl(&[("w", side.into()), ("h", side.into()), ("bg", "black".into()), ("color", "white".into()), ("stroke", 2.5.into())]);
        ui.apply(Command::Create { id: next_id(), parent: Some(ROOT), index: None, kind: Kind::Icon, decl, text: Some(name.into()), clickable: false });
        ui.layout();
        let mut pixels = vec![0u32; (SIZE * SIZE) as usize];
        let base = layrs_render::peniko_color(Color::BLACK);
        CpuRenderer::new(SIZE as u16, SIZE as u16).render(&ui, 1.0, base, &mut pixels, true, Instant::now());
        let [r, g, b, a] = color.to_rgba8();
        let rgba = pixels.iter().flat_map(|p| [r, g, b, ((p >> 8 & 0xff) * a as u32 / 255) as u8]).collect();
        Image { rgba, width: SIZE, height: SIZE }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lucide_icons_become_tinted_images_with_alpha() {
        let image = Image::icon("git-branch", Color::from_rgba8(10, 20, 30, 255));
        assert_eq!(image.rgba.len(), 32 * 32 * 4);
        let (clear, solid) = (image.rgba.chunks(4).filter(|p| p[3] == 0).count(), image.rgba.chunks(4).filter(|p| p[3] == 255).count());
        assert!(clear > 300 && solid > 50, "{clear} transparent, {solid} solid");
        assert!(image.rgba.chunks(4).all(|p| p[..3] == [10, 20, 30]));
        assert!(Image::png(Path::new("no-existe.png")).unwrap_err().contains("no-existe.png"));
    }
}
