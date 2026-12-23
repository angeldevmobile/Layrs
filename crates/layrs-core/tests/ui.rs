use layrs_core::style::{Decl, Value};
use layrs_core::{Clipboard, Command, Event, Key, Kind, Mods, ROOT, Ui, next_id};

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
    ui.pointer_down(false);
    ui.pointer_up();
    assert_eq!(ui.take_events(), vec![Event::Click(button)]);
    ui.pointer_down(false);
    ui.pointer_moved(300.0, 200.0);
    ui.pointer_up();
    assert!(ui.take_events().is_empty());
}

#[test]
fn disabled_buttons_do_not_click() {
    let mut ui = Ui::new();
    ui.resize(400.0, 300.0);
    let button = create(&mut ui, ROOT, Kind::Button, Decl::default(), Some("No"), true);
    ui.apply(Command::SetDisabled { id: button, disabled: true });
    ui.layout();
    ui.pointer_moved(5.0, 5.0);
    ui.pointer_down(false);
    ui.pointer_up();
    assert!(ui.take_events().is_empty());
}

#[derive(Default)]
struct FakeClipboard(Option<String>);

impl Clipboard for FakeClipboard {
    fn get(&mut self) -> Option<String> {
        self.0.clone()
    }
    fn set(&mut self, text: &str) {
        self.0 = Some(text.to_string());
    }
}

fn input(ui: &mut Ui, value: &str) -> u64 {
    let id = create(ui, ROOT, Kind::Input, decl(&[("w", 300.0.into())]), Some(value), false);
    ui.layout();
    id
}

fn value(ui: &Ui, id: u64) -> String {
    ui.node(id).unwrap().text.clone().unwrap()
}

fn last_change(ui: &mut Ui) -> Option<String> {
    ui.take_events().into_iter().rev().find_map(|e| match e {
        Event::Change(_, text) => Some(text),
        _ => None,
    })
}

const NONE: Mods = Mods { shift: false, command: false, word: false };
const CMD: Mods = Mods { shift: false, command: true, word: false };

#[test]
fn typing_edits_the_focused_input() {
    let mut ui = Ui::new();
    ui.resize(400.0, 300.0);
    let id = input(&mut ui, "");
    let mut clip = FakeClipboard::default();
    ui.insert_text("hola");
    assert_eq!(value(&ui, id), "", "nothing is focused yet");
    ui.pointer_moved(10.0, 10.0);
    ui.pointer_down(false);
    ui.pointer_up();
    assert_eq!(ui.focused(), Some(id));
    assert!(ui.take_events().contains(&Event::Focus(id)));
    ui.insert_text("holá");
    ui.insert_text(" mundo");
    assert_eq!(last_change(&mut ui).as_deref(), Some("holá mundo"));
    ui.key_down(Key::Backspace, Mods { word: true, ..NONE }, &mut clip);
    assert_eq!(value(&ui, id), "holá ");
    ui.key_down(Key::Backspace, NONE, &mut clip);
    ui.key_down(Key::Backspace, NONE, &mut clip);
    assert_eq!(value(&ui, id), "hol");
    ui.key_down(Key::Home, NONE, &mut clip);
    ui.insert_text("¡");
    ui.key_down(Key::Delete, NONE, &mut clip);
    assert_eq!(value(&ui, id), "¡ol");
    ui.key_down(Key::Enter, NONE, &mut clip);
    assert!(ui.take_events().contains(&Event::Submit(id)));
}

#[test]
fn selection_and_clipboard() {
    let mut ui = Ui::new();
    ui.resize(400.0, 300.0);
    let id = input(&mut ui, "uno dos");
    let mut clip = FakeClipboard::default();
    ui.apply(Command::Focus { id: Some(id) });
    ui.key_down(Key::End, NONE, &mut clip);
    ui.key_down(Key::Left, Mods { shift: true, word: true, command: false }, &mut clip);
    ui.key_down(Key::Char('x'), CMD, &mut clip);
    assert_eq!(clip.0.as_deref(), Some("dos"));
    assert_eq!(value(&ui, id), "uno ");
    ui.key_down(Key::Home, NONE, &mut clip);
    clip.0 = Some("dos\nlineas ".into());
    ui.key_down(Key::Char('v'), CMD, &mut clip);
    assert_eq!(value(&ui, id), "dos lineas uno ");
    ui.key_down(Key::Char('a'), CMD, &mut clip);
    ui.insert_text("x");
    assert_eq!(value(&ui, id), "x");
}

#[test]
fn password_masks_and_blocks_copy() {
    let mut ui = Ui::new();
    ui.resize(400.0, 300.0);
    let id = input(&mut ui, "");
    ui.apply(Command::SetPassword { id, password: true });
    ui.apply(Command::Focus { id: Some(id) });
    let mut clip = FakeClipboard::default();
    ui.insert_text("clave€1");
    ui.key_down(Key::Left, NONE, &mut clip);
    ui.key_down(Key::Backspace, NONE, &mut clip);
    assert_eq!(value(&ui, id), "clave1");
    ui.key_down(Key::Char('a'), CMD, &mut clip);
    ui.key_down(Key::Char('c'), CMD, &mut clip);
    assert_eq!(clip.0, None);
}

#[test]
fn tab_cycles_focus_and_skips_disabled() {
    let mut ui = Ui::new();
    ui.resize(400.0, 300.0);
    let a = input(&mut ui, "a");
    let b = input(&mut ui, "b");
    let c = input(&mut ui, "c");
    ui.apply(Command::SetDisabled { id: b, disabled: true });
    let mut clip = FakeClipboard::default();
    ui.key_down(Key::Tab, NONE, &mut clip);
    assert_eq!(ui.focused(), Some(a));
    ui.key_down(Key::Tab, NONE, &mut clip);
    assert_eq!(ui.focused(), Some(c));
    ui.key_down(Key::Tab, Mods { shift: true, ..NONE }, &mut clip);
    assert_eq!(ui.focused(), Some(a));
    ui.key_down(Key::Escape, NONE, &mut clip);
    assert_eq!(ui.focused(), None);
    assert!(ui.take_events().contains(&Event::Blur(a)));
}

#[test]
fn set_text_on_input_does_not_emit_change() {
    let mut ui = Ui::new();
    ui.resize(400.0, 300.0);
    let id = input(&mut ui, "");
    ui.apply(Command::Focus { id: Some(id) });
    ui.apply(Command::SetText { id, text: "desde python".into() });
    ui.insert_text("!");
    assert_eq!(value(&ui, id), "desde python!");
    let events = ui.take_events();
    assert_eq!(events.iter().filter(|e| matches!(e, Event::Change(..))).count(), 1);
}
