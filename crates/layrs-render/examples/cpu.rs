use std::time::{Duration, Instant};

use layrs_core::style::{Decl, Value};
use layrs_core::{Command, Kind, NodeId, ROOT, Ui, next_id};
use layrs_render::{CpuRenderer, peniko_color};

fn decl(pairs: &[(&str, Value)]) -> Decl {
    let entries: Vec<_> = pairs.iter().map(|(k, v)| (k.to_string(), v.clone())).collect();
    Decl::parse(&entries).unwrap()
}

fn create(ui: &mut Ui, parent: NodeId, kind: Kind, d: Decl, text: Option<String>, clickable: bool) -> NodeId {
    let id = next_id();
    ui.apply(Command::Create { id, parent: Some(parent), index: None, kind, decl: d, text, clickable });
    id
}

fn build(ui: &mut Ui) -> NodeId {
    let scroll = create(ui, ROOT, Kind::Scroll, decl(&[("grow", true.into())]), None, false);
    let content = create(ui, scroll, Kind::Box, decl(&[("shrink", 0.0.into()), ("gap", 8.0.into()), ("p", 16.0.into())]), None, false);
    let mut first = 0;
    for i in 0..200 {
        let row = create(ui, content, Kind::Box, decl(&[
            ("direction", "row".into()), ("gap", 12.0.into()), ("p", 12.0.into()), ("align", "center".into()),
            ("bg", "surface".into()), ("radius", 8.0.into()), ("border", "1 subtle".into()), ("shadow", "sm".into()),
            ("hover", Value::Map(vec![("bg".into(), "subtle".into())])),
        ]), None, false);
        if i == 0 { first = row; }
        create(ui, row, Kind::Icon, Decl::default(), Some("git-commit".into()), false);
        create(ui, row, Kind::Text, decl(&[("grow", true.into()), ("truncate", true.into())]),
               Some(format!("Elemento {i} con un texto de ejemplo algo largo")), false);
        create(ui, row, Kind::Text, decl(&[("color", "muted".into()), ("size", "sm".into())]), Some(format!("#{i}")), false);
        create(ui, row, Kind::Button, decl(&[("bg", "primary".into()), ("color", "on-primary".into()), ("radius", 6.0.into())]), Some("Abrir".into()), true);
    }
    first
}

fn median(mut v: Vec<Duration>) -> f64 {
    v.sort();
    v[v.len() / 2].as_secs_f64() * 1000.0
}

fn main() {
    let out = std::env::args().nth(1);
    for (w, h, scale) in [(1180u32, 720u32, 1.25f64), (1920, 1080, 1.0), (2560, 1440, 1.5), (3840, 2160, 2.0)] {
        let mut ui = Ui::new();
        ui.resize(w as f32 / scale as f32, h as f32 / scale as f32);
        let first = build(&mut ui);
        ui.layout();
        let mut renderer = CpuRenderer::new(w as u16, h as u16);
        let mut pixels = vec![0u32; (w * h) as usize];
        let base = peniko_color(ui.node(ROOT).unwrap().style.bg.with_alpha(1.0));
        renderer.render(&ui, scale, base, &mut pixels, true, Instant::now());
        let full: Vec<_> = (0..15)
            .map(|_| {
                let t = Instant::now();
                renderer.render(&ui, scale, base, &mut pixels, true, Instant::now());
                t.elapsed()
            })
            .collect();
        let target = ui.node(first).unwrap().rect;
        let mut inside = false;
        let mut area = 0.0;
        let hover: Vec<_> = (0..31)
            .map(|_| {
                inside = !inside;
                if inside { ui.pointer_moved(target.x + 4.0, target.y + 4.0) } else { ui.pointer_moved(1.0, 1.0) }
                ui.layout();
                let t = Instant::now();
                let rects = renderer.render(&ui, scale, base, &mut pixels, false, Instant::now());
                area = rects.iter().map(|r| r.area()).sum::<f64>() / (w * h) as f64;
                t.elapsed()
            })
            .collect();
        ui.pointer_moved(1.0, 1.0);
        let mut repainted = 0.0;
        let scroll: Vec<_> = (0..31)
            .map(|_| {
                ui.scroll_by(0.0, 48.0);
                ui.layout();
                let t = Instant::now();
                renderer.render(&ui, scale, base, &mut pixels, false, Instant::now());
                repainted += renderer.repainted() / 31.0;
                t.elapsed()
            })
            .collect();
        println!(
            "{w}x{h} px: frame completo {:.1} ms, hover {:.2} ms (repinta un {:.1} %), paso de rueda {:.2} ms (repinta un {:.1} %)",
            median(full),
            median(hover),
            area * 100.0,
            median(scroll),
            repainted * 100.0
        );
        if let (Some(dir), true) = (&out, w == 1180) {
            let mut pixmap = layrs_render::vello_cpu::Pixmap::new(w as u16, h as u16);
            for (dst, px) in pixmap.data_as_u8_slice_mut().as_chunks_mut::<4>().0.iter_mut().zip(&pixels) {
                dst.copy_from_slice(&[(px >> 16) as u8, (px >> 8) as u8, *px as u8, 255]);
            }
            std::fs::write(format!("{dir}/cpu.png"), pixmap.into_png().unwrap()).unwrap();
        }
    }
}
