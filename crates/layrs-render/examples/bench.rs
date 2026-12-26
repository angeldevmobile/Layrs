use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use layrs_core::style::{Decl, Value};
use layrs_core::{Command, Event, Kind, NodeId, ROOT, Ui, next_id};
use vello::Scene;

fn decl(pairs: &[(&str, Value)]) -> Decl {
    let entries: Vec<_> = pairs.iter().map(|(k, v)| (k.to_string(), v.clone())).collect();
    Decl::parse(&entries).unwrap()
}

fn create(ui: &mut Ui, parent: NodeId, kind: Kind, d: Decl, text: Option<String>, clickable: bool) -> NodeId {
    let id = next_id();
    ui.apply(Command::Create { id, parent: Some(parent), index: None, kind, decl: d, text, clickable });
    id
}

fn median(mut runs: Vec<Duration>) -> f64 {
    runs.sort();
    runs[runs.len() / 2].as_secs_f64() * 1000.0
}

fn time(n: usize, mut f: impl FnMut()) -> f64 {
    median((0..n).map(|_| {
        let t = Instant::now();
        f();
        t.elapsed()
    }).collect())
}

fn paint(ui: &Ui) {
    let mut scene = Scene::new();
    layrs_render::paint(ui, &mut scene, 1.0);
}

fn cards(ui: &mut Ui, rows: usize) -> Vec<NodeId> {
    let scroll = create(ui, ROOT, Kind::Scroll, decl(&[("grow", true.into())]), None, false);
    let content = create(ui, scroll, Kind::Box, decl(&[("shrink", 0.0.into()), ("gap", 8.0.into()), ("p", 16.0.into())]), None, false);
    (0..rows).map(|i| {
        let row = create(ui, content, Kind::Box, decl(&[
            ("direction", "row".into()), ("gap", 12.0.into()), ("p", 12.0.into()), ("align", "center".into()),
            ("bg", "surface".into()), ("radius", 8.0.into()), ("border", "1 subtle".into()),
            ("hover", Value::Map(vec![("bg".into(), "subtle".into())])),
        ]), None, false);
        create(ui, row, Kind::Text, decl(&[("grow", true.into()), ("truncate", true.into())]),
               Some(format!("Elemento {i} con un texto de ejemplo algo largo")), false);
        create(ui, row, Kind::Text, decl(&[("color", "muted".into()), ("size", "sm".into())]), Some(format!("#{i}")), false);
        create(ui, row, Kind::Button, Decl::default(), Some("Abrir".into()), true);
        row
    }).collect()
}

fn tree(rows: usize) {
    let nodes = rows * 4 + 2;
    let mut ui = Ui::new();
    ui.resize(1280.0, 800.0);
    let t = Instant::now();
    let built = cards(&mut ui, rows);
    let create_ms = t.elapsed().as_secs_f64() * 1000.0;
    let t = Instant::now();
    ui.layout();
    let layout_ms = t.elapsed().as_secs_f64() * 1000.0;
    let paint_ms = time(15, || paint(&ui));
    let mut wide = true;
    let resize_ms = time(15, || {
        wide = !wide;
        ui.resize(if wide { 1280.0 } else { 1000.0 }, 800.0);
        ui.layout();
    });
    let first = built[0];
    let target = ui.node(first).unwrap().rect;
    let mut inside = false;
    let hover_ms = time(31, || {
        inside = !inside;
        if inside { ui.pointer_moved(target.x + 4.0, target.y + 4.0) } else { ui.pointer_moved(1270.0, 790.0) }
        ui.layout();
        paint(&ui);
    });
    println!("| {nodes} nodos | crear {create_ms:.1} ms | primer layout {layout_ms:.1} ms | escena {paint_ms:.2} ms | \
              relayout al cambiar el ancho {resize_ms:.1} ms | hover (restyle + layout + escena) {hover_ms:.2} ms |");
}

struct List {
    id: NodeId,
    rows: BTreeMap<usize, NodeId>,
}

impl List {
    fn serve(&mut self, ui: &mut Ui) {
        loop {
            ui.layout();
            let range = ui.take_events().into_iter().rev().find_map(|e| match e {
                Event::ListRange(id, s, e, keep) if id == self.id => Some((s, e, keep)),
                _ => None,
            });
            let Some((start, end, keep)) = range else { return };
            let stale: Vec<_> = self.rows.keys().copied().filter(|i| (*i < start || *i >= end) && Some(*i) != keep).collect();
            for i in stale {
                ui.apply(Command::Remove { id: self.rows.remove(&i).unwrap() });
            }
            for i in start..end {
                if !self.rows.contains_key(&i) {
                    let row = create(ui, self.id, Kind::Text, decl(&[("px", 12.0.into()), ("py", 6.0.into())]),
                                     Some(format!("Fila {i} · algo de texto para medir")), false);
                    ui.apply(Command::ListSlot { id: self.id, node: row, index: i });
                    self.rows.insert(i, row);
                }
            }
        }
    }
}

fn list(count: usize) {
    let mut ui = Ui::new();
    ui.resize(1280.0, 800.0);
    let t = Instant::now();
    let id = create(&mut ui, ROOT, Kind::List, decl(&[("grow", true.into())]), None, false);
    ui.apply(Command::ListConfig { id, count, gap: 0.0, estimate: None, overscan: 200.0 });
    let mut list = List { id, rows: BTreeMap::new() };
    list.serve(&mut ui);
    let first_ms = t.elapsed().as_secs_f64() * 1000.0;
    ui.pointer_moved(400.0, 400.0);
    let step_ms = time(200, || {
        ui.scroll_by(0.0, 40.0);
        list.serve(&mut ui);
        paint(&ui);
    });
    let mut at = 0;
    let jump_ms = time(15, || {
        at = (at + count / 7) % count;
        ui.apply(Command::ListScrollToIndex { id, index: at });
        list.serve(&mut ui);
        paint(&ui);
    });
    println!("| lista de {count} filas | primer frame {first_ms:.1} ms | paso de rueda {step_ms:.2} ms | \
              salto a otra zona {jump_ms:.1} ms | filas construidas {} |", list.rows.len());
}

fn textarea(name: &str, text: String) {
    let kb = text.len() / 1024;
    let mut ui = Ui::new();
    ui.resize(1280.0, 800.0);
    let t = Instant::now();
    let id = create(&mut ui, ROOT, Kind::Input, decl(&[("w", 800.0.into())]), Some(text.clone()), false);
    ui.apply(Command::SetRows { id, min: 5, max: 20 });
    ui.layout();
    paint(&ui);
    let open_ms = t.elapsed().as_secs_f64() * 1000.0;
    ui.select(id, text.len() / 2..text.len() / 2);
    let mut key = || {
        ui.insert_text("a");
        ui.take_events();
        ui.layout();
        paint(&ui);
    };
    let first_ms = time(1, &mut key);
    let key_ms = time(101, &mut key);
    println!("| {name} de {kb} KB | abrir {open_ms:.0} ms | primera tecla {first_ms:.1} ms | tecla (editar + layout + escena) {key_ms:.2} ms |");
}

fn main() {
    let paragraph = "Un párrafo de prueba con palabras de distinto largo que ocupa más de una línea del campo de texto.\n";
    for kb in [10, 100, 1024] {
        textarea("campo con párrafos", paragraph.repeat(kb * 1024 / paragraph.len()));
    }
    textarea("un solo párrafo", paragraph.replace('\n', " ").repeat(100 * 1024 / paragraph.len()));
    for rows in [250, 2500] {
        tree(rows);
    }
    list(1_000_000);
}
