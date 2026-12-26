use std::time::{Duration, Instant};

use layrs_core::style::{Decl, Value};
use layrs_core::{Command, Fit, Kind, NodeId, ROOT, Ui, next_id};
use layrs_render::{CpuRenderer, peniko_color};

const W: u16 = 600;
const H: u16 = 400;
const SCALE: f64 = 1.25;

fn decl(pairs: &[(&str, Value)]) -> Decl {
    let entries: Vec<_> = pairs.iter().map(|(k, v)| (k.to_string(), v.clone())).collect();
    Decl::parse(&entries).unwrap()
}

fn create(ui: &mut Ui, parent: NodeId, kind: Kind, d: Decl, text: Option<&str>, clickable: bool) -> NodeId {
    let id = next_id();
    ui.apply(Command::Create { id, parent: Some(parent), index: None, kind, decl: d, text: text.map(Into::into), clickable });
    id
}

struct Fixture {
    ui: Ui,
    retained: CpuRenderer,
    pixels: Vec<u32>,
    now: Instant,
    at: Option<Instant>,
}

impl Fixture {
    fn frame(&mut self) -> Vec<layrs_render::vello::kurbo::Rect> {
        self.ui.layout();
        let base = peniko_color(self.ui.node(ROOT).unwrap().style.bg.with_alpha(1.0));
        let fresh = self.pixels.is_empty();
        if fresh {
            self.pixels = vec![0; W as usize * H as usize];
        }
        self.now = self.at.take().unwrap_or_else(Instant::now);
        self.retained.render(&self.ui, SCALE, base, &mut self.pixels, fresh, self.now)
    }

    fn check(&mut self, what: &str) -> f64 {
        let rects = self.frame();
        let base = peniko_color(self.ui.node(ROOT).unwrap().style.bg.with_alpha(1.0));
        let mut full = vec![0u32; W as usize * H as usize];
        CpuRenderer::new(W, H).render(&self.ui, SCALE, base, &mut full, true, self.now);
        let differ: Vec<_> = (0..full.len())
            .filter(|i| {
                let d = |s: u32| ((self.pixels[*i] >> s) & 0xff).abs_diff((full[*i] >> s) & 0xff);
                d(0).max(d(8)).max(d(16)) > 2
            })
            .map(|i| (i % W as usize, i / W as usize))
            .collect();
        assert!(differ.is_empty(), "{what}: el repintado parcial no coincide con el completo en {} px: {:?}…{:?}",
                differ.len(), &differ[..differ.len().min(12)], differ.last());
        assert!(rects.iter().map(|r| r.area()).sum::<f64>() >= self.retained.repainted() * (W as f64 * H as f64) - 1.0);
        self.retained.repainted()
    }
}

#[test]
fn partial_repaints_match_full_repaints() {
    let mut ui = Ui::new();
    ui.resize(W as f32 / SCALE as f32, H as f32 / SCALE as f32);
    let scroll = create(&mut ui, ROOT, Kind::Scroll, decl(&[("grow", true.into()), ("p", 12.0.into()), ("gap", 8.0.into())]), None, false);
    let mut buttons = Vec::new();
    let mut texts = Vec::new();
    for i in 0..12 {
        let row = create(&mut ui, scroll, Kind::Box, decl(&[
            ("direction", "row".into()), ("gap", 8.0.into()), ("p", 8.0.into()), ("align", "center".into()),
            ("bg", "surface".into()), ("radius", 8.0.into()), ("border", "1 subtle".into()), ("shadow", "md".into()),
            ("shrink", 0.0.into()),
        ]), None, false);
        texts.push(create(&mut ui, row, Kind::Text, decl(&[("grow", true.into())]), Some(&format!("Fila {i}")), false));
        buttons.push(create(&mut ui, row, Kind::Button, decl(&[
            ("bg", "primary".into()), ("color", "on-primary".into()), ("radius", 6.0.into()),
            ("hover", Value::Map(vec![("bg".into(), "danger".into())])),
        ]), Some("Abrir"), true));
    }
    let input = create(&mut ui, ROOT, Kind::Input, decl(&[("m", 12.0.into())]), Some("hola"), true);
    let mut f = Fixture { ui, retained: CpuRenderer::new(W, H), pixels: Vec::new(), now: Instant::now(), at: None };
    assert_eq!(f.check("primer frame"), 1.0);
    assert_eq!(f.check("sin cambios"), 0.0);

    let b = f.ui.node(buttons[1]).unwrap().rect;
    f.ui.pointer_moved(b.x + 4.0, b.y + 4.0);
    let hover = f.check("hover");
    assert!(hover > 0.0 && hover < 0.1, "el hover repinta un {:.1} %", hover * 100.0);
    f.ui.pointer_moved(1.0, 1.0);
    f.check("fin del hover");

    f.ui.apply(Command::SetText { id: texts[2], text: "Un texto bastante más largo".into() });
    f.check("texto nuevo");
    f.ui.apply(Command::Remove { id: buttons[3] });
    f.check("nodo quitado");
    let r = f.ui.node(input).unwrap().rect;
    f.ui.pointer_moved(r.x + r.w - 4.0, r.y + r.h / 2.0);
    f.ui.pointer_down(false);
    f.ui.pointer_up();
    f.ui.pointer_moved(1.0, 1.0);
    f.check("clic en el input");
    std::thread::sleep(Duration::from_millis(400));
    f.check("anillo de foco terminado");
    f.at = f.ui.next_blink(f.now).map(|t| t + Duration::from_millis(1));
    let caret = f.check("parpadeo del cursor");
    assert!(caret > 0.0 && caret < 0.01, "el cursor repinta un {:.2} %", caret * 100.0);
    f.ui.set_preedit("nihao", Some((5, 5)));
    let preedit = f.check("composición");
    assert!(preedit > 0.0 && preedit < 0.1, "la composición repinta un {:.1} %", preedit * 100.0);
    f.ui.set_preedit("nihao", Some((0, 2)));
    f.check("otro tramo elegido");
    f.ui.commit_text("你好");
    f.check("texto confirmado");
    for (dy, what) in [(40.0, "scroll"), (40.0, "otro scroll"), (-24.0, "scroll hacia arriba"), (3.0, "scroll fraccionario")] {
        f.ui.scroll_by(0.0, dy);
        let area = f.check(what);
        assert!(dy == 3.0 || area < 0.25, "{what}: repinta un {:.1} %", area * 100.0);
    }
    let b = f.ui.node(buttons[6]).unwrap().rect;
    f.ui.pointer_moved(b.x + 4.0, b.y + 4.0);
    f.ui.scroll_by(0.0, 16.0);
    f.check("scroll con hover");
    f.ui.pointer_moved(1.0, 1.0);
    f.check("hover tras el scroll");
    f.ui.apply(Command::Theme(Value::Map(vec![("mode".into(), "light".into())])));
    f.check("cambio de tema");
}

#[test]
fn textareas_repaint_like_a_full_frame() {
    let mut ui = Ui::new();
    ui.resize(W as f32 / SCALE as f32, H as f32 / SCALE as f32);
    let d = decl(&[("h", "auto".into()), ("py", 8.0.into()), ("m", 12.0.into()), ("w", 300.0.into()), ("transition", 0.0.into())]);
    let text = (0..40).map(|i| format!("línea {i}")).collect::<Vec<_>>().join("\n");
    let area = create(&mut ui, ROOT, Kind::Input, d, Some(&text), false);
    ui.apply(Command::SetRows { id: area, min: 3, max: 3 });
    let mut f = Fixture { ui, retained: CpuRenderer::new(W, H), pixels: Vec::new(), now: Instant::now(), at: None };
    f.check("primer frame");
    f.ui.pointer_moved(60.0, 40.0);
    f.check("ratón encima");
    f.ui.scroll_by(0.0, 100.0);
    f.check("rueda");
    f.ui.pointer_down(false);
    f.ui.pointer_moved(120.0, 80.0);
    f.check("selección de varias líneas");
    f.ui.pointer_up();
    f.ui.insert_text("a\nb");
    let typed = f.check("texto nuevo");
    assert!(typed < 0.25, "solo se repinta el campo: {:.1} %", typed * 100.0);
    f.ui.set_preedit("una composición larga que se parte en dos líneas porque no cabe en el ancho del campo de texto de la prueba", None);
    f.check("composición");
    f.ui.commit_text("ok");
    f.check("confirmada");
}

#[test]
fn images_repaint_like_a_full_frame() {
    let mut ui = Ui::new();
    ui.resize(W as f32 / SCALE as f32, H as f32 / SCALE as f32);
    let picture = |seed: u32| {
        let pixels = image::RgbaImage::from_fn(300, 200, |x, y| {
            image::Rgba([(x * seed) as u8, (y * 3) as u8, (x ^ y) as u8, if x < 100 { 120 } else { 255 }])
        });
        let mut png = std::io::Cursor::new(Vec::new());
        pixels.write_to(&mut png, image::ImageFormat::Png).unwrap();
        layrs_render::decode(png.get_ref()).unwrap()
    };
    let scroll = create(&mut ui, ROOT, Kind::Scroll, decl(&[("h", 120.0.into()), ("w", 200.0.into()), ("p", 9.0.into())]), None, false);
    let mut ids = Vec::new();
    for (fit, radius) in [(Fit::Cover, 20.0), (Fit::Contain, 0.0), (Fit::Contain, 30.0), (Fit::Fill, 8.0), (Fit::Cover, 0.0)] {
        let d = decl(&[("w", 90.0.into()), ("h", 90.0.into()), ("shrink", 0.0.into()), ("radius", radius.into()), ("transition", 0.0.into())]);
        let id = create(&mut ui, scroll, Kind::Image, d, None, false);
        ui.apply(Command::SetFit { id, fit });
        ids.push(id);
    }
    let mut f = Fixture { ui, retained: CpuRenderer::new(W, H), pixels: Vec::new(), now: Instant::now(), at: None };
    f.check("sin imagen");
    let blank = f.pixels.clone();
    for id in &ids {
        f.ui.apply(Command::SetImage { id: *id, picture: Some(picture(2)) });
    }
    assert!(f.check("llegan las imágenes") < 0.25);
    assert!(f.pixels.iter().zip(&blank).filter(|(a, b)| a != b).count() > 8000);
    f.ui.pointer_moved(50.0, 50.0);
    f.check("barra");
    for step in [16.0, 48.0, 100.0] {
        f.ui.scroll_by(0.0, step);
        assert!(f.check("desplazamiento") < 0.25);
    }
    f.ui.apply(Command::SetImage { id: ids[2], picture: Some(picture(5)) });
    f.check("otra imagen");
}
