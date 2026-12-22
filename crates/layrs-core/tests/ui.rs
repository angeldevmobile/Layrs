use layrs_core::style::{Decl, Value};
use layrs_core::{Command, Event, Kind, ROOT, Ui, next_id};

fn decl(pairs: &[(&str, Value)]) -> Decl {
    let entries: Vec<_> = pairs.iter().map(|(k, v)| (k.to_string(), v.clone())).collect();
    Decl::parse(&entries).unwrap()
}

fn create(ui: &mut Ui, parent: u64, kind: Kind, d: Decl, text: Option<&str>, clickable: bool) -> u64 {
    let id = next_id();
    ui.apply(Command::Create { id, parent: Some(parent), index: None, kind, decl: d, text: text.map(Into::into), clickable });
    id
}

#[test]
fn lays_out_rows_with_gap_and_grow() {
    let mut ui = Ui::new();
    ui.resize(400.0, 300.0);
    let row = create(&mut ui, ROOT, Kind::Box, decl(&[("direction", "row".into()), ("gap", 10.0.into()), ("p", 20.0.into())]), None, false);
    let a = create(&mut ui, row, Kind::Box, decl(&[("w", 50.0.into()), ("h", 20.0.into())]), None, false);
    let b = create(&mut ui, row, Kind::Box, decl(&[("grow", true.into()), ("h", 20.0.into())]), None, false);
    ui.layout();
    let (ra, rb) = (ui.node(a).unwrap().rect, ui.node(b).unwrap().rect);
    assert_eq!((ra.x, ra.y, ra.w), (20.0, 20.0, 50.0));
    assert_eq!(rb.x, 80.0);
    assert_eq!(rb.w, 400.0 - 20.0 - 80.0);
}

#[test]
fn responsive_direction_switches_at_breakpoint() {
    let mut ui = Ui::new();
    let dir = Value::Map(vec![("base".into(), "column".into()), ("md".into(), "row".into())]);
    let parent = create(&mut ui, ROOT, Kind::Box, decl(&[("direction", dir)]), None, false);
    let first = create(&mut ui, parent, Kind::Box, decl(&[("w", 40.0.into()), ("h", 40.0.into())]), None, false);
    let second = create(&mut ui, parent, Kind::Box, decl(&[("w", 40.0.into()), ("h", 40.0.into())]), None, false);
    let _ = first;
    ui.resize(500.0, 400.0);
    ui.layout();
    assert_eq!(ui.node(second).unwrap().rect.y, 40.0);
    ui.resize(900.0, 400.0);
    ui.layout();
    let r = ui.node(second).unwrap().rect;
    assert_eq!((r.x, r.y), (40.0, 0.0));
}

#[test]
fn text_nodes_get_measured_size() {
    let mut ui = Ui::new();
    ui.resize(400.0, 300.0);
    let text = create(&mut ui, ROOT, Kind::Text, decl(&[("align_self", "start".into())]), Some("Hola Layrs"), false);
    ui.layout();
    let r = ui.node(text).unwrap().rect;
    assert!(r.w > 40.0 && r.h > 10.0, "{r:?}");
}

#[test]
fn click_fires_on_release_over_same_button() {
    let mut ui = Ui::new();
    ui.resize(400.0, 300.0);
    let button = create(&mut ui, ROOT, Kind::Button, decl(&[("w", 100.0.into())]), Some("Sumar"), true);
    ui.layout();
    let before = ui.node(button).unwrap().style.bg;
    ui.pointer_moved(10.0, 10.0);
    assert_ne!(ui.node(button).unwrap().style.bg, before, "hover changes background");
    ui.pointer_down();
    assert_eq!(ui.pointer_up(), Some(Event::Click(button)));
    ui.pointer_down();
    ui.pointer_moved(300.0, 200.0);
    assert_eq!(ui.pointer_up(), None);
}

#[test]
fn disabled_buttons_do_not_click() {
    let mut ui = Ui::new();
    ui.resize(400.0, 300.0);
    let button = create(&mut ui, ROOT, Kind::Button, Decl::default(), Some("No"), true);
    ui.apply(Command::SetDisabled { id: button, disabled: true });
    ui.layout();
    ui.pointer_moved(5.0, 5.0);
    ui.pointer_down();
    assert_eq!(ui.pointer_up(), None);
}
