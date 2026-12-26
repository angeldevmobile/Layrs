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
    assert_eq!(ui.take_events(), vec![Event::Focus(button), Event::Click(button)]);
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

const NONE: Mods = Mods { shift: false, command: false, word: false, control: false, alt: false };
const CMD: Mods = Mods { shift: false, command: true, word: false, control: false, alt: false };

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
    ui.key_down(Key::Left, Mods { shift: true, word: true, command: false, control: false, alt: false }, &mut clip);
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
fn composition_shows_in_place_and_only_changes_the_value_on_commit() {
    let mut ui = Ui::new();
    ui.resize(400.0, 300.0);
    let id = input(&mut ui, "uno dos");
    let mut clip = FakeClipboard::default();
    ui.apply(Command::Focus { id: Some(id) });
    ui.key_down(Key::End, NONE, &mut clip);
    ui.key_down(Key::Left, Mods { shift: true, word: true, command: false, control: false, alt: false }, &mut clip);
    ui.take_events();
    let shown = |ui: &Ui| layrs_core::layout_text(ui.node(id).unwrap());

    ui.set_preedit("にほん", Some((0, 6)));
    assert!(ui.composing());
    assert_eq!(shown(&ui), "uno にほん");
    ui.key_down(Key::Backspace, NONE, &mut clip);
    ui.set_preedit("にほ", Some((99, 4)));
    assert_eq!((value(&ui, id).as_str(), shown(&ui).as_str()), ("uno dos", "uno にほ"));
    assert_eq!(last_change(&mut ui), None);

    ui.set_preedit("", None);
    assert_eq!(shown(&ui), "uno dos");
    ui.set_preedit("日本", None);
    ui.commit_text("日本");
    assert_eq!(value(&ui, id), "uno 日本", "the selection comes back and is replaced");
    let changes = ui.take_events().into_iter().filter(|e| matches!(e, Event::Change(..))).count();
    assert_eq!(changes, 1);
    ui.insert_text("!");
    assert_eq!(value(&ui, id), "uno 日本!");
}

#[test]
fn leaving_the_field_commits_and_set_text_discards_the_composition() {
    let mut ui = Ui::new();
    ui.resize(400.0, 300.0);
    let id = input(&mut ui, "");
    ui.apply(Command::Focus { id: Some(id) });
    ui.take_events();
    ui.set_preedit("ni", Some((2, 2)));
    ui.apply(Command::Focus { id: None });
    assert_eq!(ui.take_events(), vec![Event::Change(id, "ni".into()), Event::Blur(id)]);
    ui.apply(Command::Focus { id: Some(id) });
    ui.set_preedit("hao", Some((3, 3)));
    ui.apply(Command::SetText { id, text: "x".into() });
    assert!(!ui.composing());
    assert_eq!(value(&ui, id), "x");
}

#[test]
fn ime_area_follows_the_composition_and_skips_passwords() {
    let mut ui = Ui::new();
    ui.resize(400.0, 300.0);
    let id = input(&mut ui, "hola ");
    assert_eq!(ui.ime_area(), None);
    ui.apply(Command::Focus { id: Some(id) });
    ui.key_down(Key::End, NONE, &mut FakeClipboard::default());
    let caret = ui.ime_area().unwrap();
    assert!(caret.x > ui.node(id).unwrap().content.x && caret.h > 0.0);
    ui.set_preedit("nihao", Some((5, 5)));
    let area = ui.ime_area().unwrap();
    assert!((area.x - caret.x).abs() < 1.0 && area.w > 10.0);
    ui.set_preedit(&"nihao".repeat(30), Some((150, 150)));
    let (area, content) = (ui.ime_area().unwrap(), ui.node(id).unwrap().content);
    assert!(area.x >= content.x && area.x + area.w <= content.x + content.w + 1.0);
    ui.apply(Command::SetMask { id, mask: Some('•') });
    assert!(!ui.composing());
    assert_eq!(ui.ime_area(), None);
}

#[test]
fn password_masks_and_blocks_copy() {
    let mut ui = Ui::new();
    ui.resize(400.0, 300.0);
    let id = input(&mut ui, "");
    ui.apply(Command::SetMask { id, mask: Some('•') });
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

fn scroll_list(ui: &mut Ui, rows: usize) -> (u64, u64, Vec<u64>) {
    let scroll = create(ui, ROOT, Kind::Scroll, decl(&[("h", 200.0.into()), ("w", 300.0.into())]), None, false);
    let content = create(ui, scroll, Kind::Box, decl(&[("shrink", 0.0.into()), ("p", 10.0.into())]), None, false);
    let items = (0..rows).map(|_| create(ui, content, Kind::Box, decl(&[("h", 50.0.into())]), None, false)).collect();
    ui.layout();
    (scroll, content, items)
}

#[test]
fn wheel_scrolls_and_clamps() {
    let mut ui = Ui::new();
    ui.resize(400.0, 400.0);
    let (scroll, _, items) = scroll_list(&mut ui, 10);
    let sc = ui.node(scroll).unwrap().scroller.unwrap();
    assert_eq!(sc.content[1], 520.0);
    assert_eq!(sc.max(1), 320.0);
    ui.pointer_moved(100.0, 100.0);
    assert!(ui.scroll_by(0.0, 120.0));
    assert_eq!(ui.node(items[0]).unwrap().rect.y, 10.0 - 120.0);
    ui.scroll_by(0.0, 10_000.0);
    assert_eq!(ui.node(scroll).unwrap().scroller.unwrap().offset[1], 320.0);
    assert!(!ui.scroll_by(0.0, 50.0), "already at the end");
    assert!(!ui.scroll_by(30.0, 0.0), "horizontal axis is disabled");
}

#[test]
fn nested_scroll_passes_wheel_to_outer_at_edge() {
    let mut ui = Ui::new();
    ui.resize(400.0, 400.0);
    let outer = create(&mut ui, ROOT, Kind::Scroll, decl(&[("h", 300.0.into())]), None, false);
    let content = create(&mut ui, outer, Kind::Box, decl(&[("shrink", 0.0.into())]), None, false);
    let inner = create(&mut ui, content, Kind::Scroll, decl(&[("h", 100.0.into())]), None, false);
    let inner_content = create(&mut ui, inner, Kind::Box, decl(&[("shrink", 0.0.into()), ("h", 150.0.into())]), None, false);
    let _ = (create(&mut ui, content, Kind::Box, decl(&[("h", 600.0.into())]), None, false), inner_content);
    ui.layout();
    ui.pointer_moved(50.0, 50.0);
    ui.scroll_by(0.0, 30.0);
    assert_eq!(ui.node(inner).unwrap().scroller.unwrap().offset[1], 30.0);
    ui.scroll_by(0.0, 100.0);
    assert_eq!(ui.node(inner).unwrap().scroller.unwrap().offset[1], 50.0);
    ui.scroll_by(0.0, 20.0);
    assert_eq!(ui.node(outer).unwrap().scroller.unwrap().offset[1], 20.0);
}

#[test]
fn scrollbar_thumb_drags_and_track_pages() {
    let mut ui = Ui::new();
    ui.resize(400.0, 400.0);
    let (scroll, _, _) = scroll_list(&mut ui, 10);
    let node = ui.node(scroll).unwrap();
    let (track, thumb) = layrs_core::scrollbar(node, 1, 24.0).unwrap();
    let x = track.x + track.w / 2.0;
    ui.pointer_moved(x, thumb.y + 5.0);
    ui.pointer_down(false);
    ui.pointer_moved(x, thumb.y + 5.0 + (track.h - thumb.h) / 2.0);
    ui.pointer_up();
    let offset = ui.node(scroll).unwrap().scroller.unwrap().offset[1];
    assert!((offset - 160.0).abs() < 0.5, "{offset}");
    ui.pointer_moved(x, track.y + 2.0);
    ui.pointer_down(false);
    ui.pointer_up();
    let paged = ui.node(scroll).unwrap().scroller.unwrap().offset[1];
    assert!((paged - (160.0 - 180.0f32).max(0.0)).abs() < 0.5, "{paged}");
    assert!(!ui.take_events().iter().any(|e| matches!(e, Event::Click(_))));
}

#[test]
fn focusing_an_input_scrolls_it_into_view() {
    let mut ui = Ui::new();
    ui.resize(400.0, 400.0);
    let (scroll, content, _) = scroll_list(&mut ui, 10);
    let field = create(&mut ui, content, Kind::Input, Decl::default(), Some(""), false);
    ui.layout();
    ui.apply(Command::Focus { id: Some(field) });
    let r = ui.node(field).unwrap().rect;
    assert!(r.y >= 0.0 && r.y + r.h <= 200.0, "{r:?}");
    assert!(ui.node(scroll).unwrap().scroller.unwrap().offset[1] > 0.0);
    ui.apply(Command::ScrollTo { id: scroll, x: None, y: Some(0.0) });
    assert_eq!(ui.node(scroll).unwrap().scroller.unwrap().offset[1], 0.0);
}

#[test]
fn scroll_to_end_stays_pinned_until_the_user_scrolls() {
    let mut ui = Ui::new();
    ui.resize(400.0, 400.0);
    let (scroll, content, _) = scroll_list(&mut ui, 10);
    ui.apply(Command::ScrollTo { id: scroll, x: None, y: Some(f32::MAX) });
    create(&mut ui, content, Kind::Box, decl(&[("h", 50.0.into())]), None, false);
    ui.layout();
    assert_eq!(ui.node(scroll).unwrap().scroller.unwrap().offset[1], 370.0);
    ui.pointer_moved(100.0, 100.0);
    ui.scroll_by(0.0, -20.0);
    create(&mut ui, content, Kind::Box, decl(&[("h", 50.0.into())]), None, false);
    ui.layout();
    assert_eq!(ui.node(scroll).unwrap().scroller.unwrap().offset[1], 350.0);
}

#[test]
fn scroll_reports_offset_and_viewport_once_per_change() {
    let mut ui = Ui::new();
    ui.resize(400.0, 400.0);
    let (scroll, _, _) = scroll_list(&mut ui, 10);
    let scrolls = |events: Vec<Event>| -> Vec<[f32; 4]> {
        events.into_iter().filter_map(|e| match e {
            Event::Scroll(id, info) if id == scroll => Some(info),
            _ => None,
        }).collect()
    };
    assert_eq!(scrolls(ui.take_events()), vec![[0.0, 0.0, 300.0, 200.0]]);
    ui.pointer_moved(100.0, 100.0);
    ui.scroll_by(0.0, 48.0);
    ui.layout();
    assert_eq!(scrolls(ui.take_events()), vec![[0.0, 48.0, 300.0, 200.0]]);
    ui.resize(400.0, 399.0);
    ui.layout();
    assert!(scrolls(ui.take_events()).is_empty());
}

struct FakeList {
    id: u64,
    rows: std::collections::BTreeMap<usize, u64>,
    clickable: Option<fn(usize) -> bool>,
}

impl FakeList {
    fn new(ui: &mut Ui, count: usize, gap: f32, estimate: Option<f32>) -> Self {
        Self::with_overscan(ui, count, gap, estimate, 0.0)
    }

    fn with_overscan(ui: &mut Ui, count: usize, gap: f32, estimate: Option<f32>, overscan: f32) -> Self {
        let id = create(ui, ROOT, Kind::List, decl(&[("h", 300.0.into()), ("w", 200.0.into())]), None, false);
        ui.apply(Command::ListConfig { id, count, gap, estimate, overscan });
        FakeList { id, rows: Default::default(), clickable: None }
    }

    fn serve(&mut self, ui: &mut Ui, height: impl Fn(usize) -> f32) {
        for _ in 0..10 {
            ui.layout();
            let ranges: Vec<_> = ui.take_events().into_iter().filter_map(|e| match e {
                Event::ListRange(id, s, e, keep) if id == self.id => Some((s, e, keep)),
                _ => None,
            }).collect();
            let Some(&(start, end, keep)) = ranges.last() else { return };
            let stale: Vec<_> = self.rows.keys().copied().filter(|i| (*i < start || *i >= end) && Some(*i) != keep).collect();
            for i in stale {
                ui.apply(Command::Remove { id: self.rows.remove(&i).unwrap() });
            }
            for i in start..end {
                if !self.rows.contains_key(&i) {
                    let clickable = self.clickable.as_ref().is_some_and(|f| f(i));
                    let row = create(ui, self.id, Kind::Box, decl(&[("h", (height(i) as f64).into())]), None, clickable);
                    ui.apply(Command::ListSlot { id: self.id, node: row, index: i });
                    self.rows.insert(i, row);
                }
            }
        }
        panic!("the list range did not settle");
    }

    fn y(&self, ui: &Ui, i: usize) -> f32 {
        ui.node(self.rows[&i]).unwrap().rect.y
    }
}

#[test]
fn list_measures_variable_heights_with_gap() {
    let mut ui = Ui::new();
    ui.resize(400.0, 400.0);
    let mut list = FakeList::new(&mut ui, 1000, 4.0, None);
    let height = |i: usize| if i.is_multiple_of(2) { 30.0 } else { 70.0 };
    list.serve(&mut ui, height);
    assert_eq!(list.y(&ui, 0), 0.0);
    assert_eq!(list.y(&ui, 1), 34.0);
    assert_eq!(list.y(&ui, 2), 108.0);
    assert_eq!(*list.rows.keys().last().unwrap(), 5, "only rows touching the 300px viewport are built");
    ui.pointer_moved(50.0, 50.0);
    ui.scroll_by(0.0, 108.0);
    list.serve(&mut ui, height);
    assert_eq!(list.y(&ui, 2), 0.0);
    assert!(!list.rows.contains_key(&0));
    let late = list.rows.keys().last().copied().unwrap();
    assert_eq!(ui.node(list.rows[&late]).unwrap().rect.w, 200.0, "rows built later also fill the width");
    let sc = ui.node(list.id).unwrap().scroller.unwrap();
    assert!(sc.content[1] > 50_000.0 && sc.content[1] < 52_000.0, "{}", sc.content[1]);
}

#[test]
fn list_keeps_precision_with_huge_content() {
    let mut ui = Ui::new();
    ui.resize(400.0, 400.0);
    let mut list = FakeList::new(&mut ui, 50_000_000, 0.0, Some(37.0));
    list.serve(&mut ui, |_| 37.0);
    ui.apply(Command::ListScrollToIndex { id: list.id, index: 40_000_000 });
    list.serve(&mut ui, |_| 37.0);
    assert_eq!(list.y(&ui, 40_000_000), 0.0);
    ui.pointer_moved(50.0, 50.0);
    ui.scroll_by(0.0, 1.5);
    list.serve(&mut ui, |_| 37.0);
    assert_eq!(list.y(&ui, 40_000_000), -1.5);
    assert_eq!(list.y(&ui, 40_000_001), 35.5);
}

#[test]
fn list_anchors_when_rows_above_change_height() {
    let mut ui = Ui::new();
    ui.resize(400.0, 400.0);
    let mut list = FakeList::with_overscan(&mut ui, 100, 0.0, Some(50.0), 120.0);
    list.serve(&mut ui, |_| 50.0);
    ui.apply(Command::ListScrollToIndex { id: list.id, index: 20 });
    list.serve(&mut ui, |_| 50.0);
    assert!(list.rows.contains_key(&18), "row 18 is built as overscan above the viewport");
    assert_eq!(list.y(&ui, 20), 0.0);
    ui.apply(Command::SetDecl { id: list.rows[&18], decl: decl(&[("h", 200.0.into())]) });
    list.serve(&mut ui, |_| 50.0);
    assert_eq!(list.y(&ui, 20), 0.0, "what is on screen does not jump");
    assert_eq!(list.y(&ui, 18), -250.0);
}

#[test]
fn list_reset_keeps_rows_and_follows_the_anchor_row() {
    let mut ui = Ui::new();
    ui.resize(400.0, 400.0);
    let mut list = FakeList::new(&mut ui, 100, 0.0, Some(40.0));
    list.serve(&mut ui, |_| 40.0);
    ui.apply(Command::ListScrollToIndex { id: list.id, index: 10 });
    list.serve(&mut ui, |_| 40.0);
    let row10 = list.rows[&10];
    let kept: Vec<(u64, usize)> = list.rows.iter().map(|(i, n)| (*n, i + 5)).collect();
    ui.apply(Command::ListReset { id: list.id, count: 105, kept });
    list.rows = list.rows.iter().map(|(i, n)| (i + 5, *n)).collect();
    list.serve(&mut ui, |_| 40.0);
    assert_eq!(list.rows[&15], row10);
    assert_eq!(list.y(&ui, 15), 0.0, "the row that was at the top stays at the top");
}

#[test]
fn list_scroll_to_end_stays_pinned_when_items_grow() {
    let mut ui = Ui::new();
    ui.resize(400.0, 400.0);
    let mut list = FakeList::new(&mut ui, 50, 0.0, Some(40.0));
    list.serve(&mut ui, |_| 40.0);
    ui.apply(Command::ScrollTo { id: list.id, x: None, y: Some(f32::INFINITY) });
    list.serve(&mut ui, |_| 40.0);
    let kept: Vec<(u64, usize)> = list.rows.iter().map(|(i, n)| (*n, *i)).collect();
    ui.apply(Command::ListReset { id: list.id, count: 60, kept });
    list.serve(&mut ui, |_| 40.0);
    assert_eq!(list.y(&ui, 59), 260.0);
}

#[test]
fn active_state_applies_the_active_style_layer() {
    let mut ui = Ui::new();
    ui.resize(400.0, 300.0);
    let active = Value::Map(vec![("bg".into(), "primary".into())]);
    let item = create(&mut ui, ROOT, Kind::Box, decl(&[("bg", "surface".into()), ("active", active)]), None, true);
    ui.layout();
    let idle = ui.node(item).unwrap().style.bg;
    ui.apply(Command::SetActive { id: item, active: true });
    assert_ne!(ui.node(item).unwrap().style.bg, idle);
    ui.apply(Command::SetActive { id: item, active: false });
    assert_eq!(ui.node(item).unwrap().style.bg, idle);
}

#[test]
fn icons_are_square_and_follow_text_size() {
    let mut ui = Ui::new();
    ui.resize(400.0, 300.0);
    let row = create(&mut ui, ROOT, Kind::Box, decl(&[("direction", "row".into()), ("align", "start".into())]), None, false);
    let plain = create(&mut ui, row, Kind::Icon, Decl::default(), Some("git-commit"), false);
    let small = create(&mut ui, row, Kind::Icon, decl(&[("size", 12.0.into())]), Some("x"), false);
    let sized = create(&mut ui, row, Kind::Icon, decl(&[("w", 32.0.into())]), Some("x"), false);
    ui.layout();
    let size = |id| {
        let r = ui.node(id).unwrap().rect;
        (r.w, r.h)
    };
    assert_eq!(size(plain), (20.0, 20.0));
    assert_eq!(size(small), (15.0, 15.0));
    assert_eq!(size(sized), (32.0, 32.0));
    assert!(ui.node(plain).unwrap().text_layout.is_none());
}

#[test]
fn state_changes_animate_with_transition() {
    use std::time::{Duration, Instant};
    let mut ui = Ui::new();
    ui.resize(400.0, 300.0);
    let hover = Value::Map(vec![("bg".into(), "#ffffff".into()), ("scale".into(), 2.0.into())]);
    let slow = create(
        &mut ui,
        ROOT,
        Kind::Box,
        decl(&[("h", 50.0.into()), ("bg", "#000000".into()), ("transition", 20000.0.into()), ("easing", "linear".into()), ("hover", hover.clone())]),
        None,
        false,
    );
    let instant = create(&mut ui, ROOT, Kind::Box, decl(&[("h", 50.0.into()), ("bg", "#000000".into()), ("hover", hover)]), None, false);
    ui.layout();

    let t0 = Instant::now();
    ui.pointer_moved(10.0, 10.0);
    let t1 = Instant::now();
    let node = ui.node(slow).unwrap();
    let start = node.visual(t1);
    assert!(start.bg.r < 0.1 && start.scale < 1.1, "{start:?}");
    let mid = node.visual(t0 + Duration::from_secs(10));
    assert!(mid.bg.r > 0.4 && mid.bg.r < 0.6 && mid.scale > 1.4 && mid.scale < 1.6, "{mid:?}");
    assert_eq!(node.visual(t1 + Duration::from_secs(25)).bg.r, 1.0);
    assert!(ui.animating(t1));
    assert!(ui.animating(t1 + Duration::from_secs(25)), "un frame más para pintar el valor final");
    assert!(!ui.animating(t1 + Duration::from_secs(25)));
    assert!(ui.node(slow).unwrap().transition.is_none());

    ui.pointer_moved(10.0, 60.0);
    assert_eq!(ui.node(instant).unwrap().visual(Instant::now()).bg.r, 1.0);
    let back = ui.node(slow).unwrap().visual(Instant::now());
    assert!(back.bg.r > 0.9, "{back:?}");
    ui.pointer_moved(10.0, 10.0);
    let again = ui.node(slow).unwrap().visual(Instant::now());
    assert!(again.bg.r > 0.9, "una transición interrumpida sigue desde donde estaba: {again:?}");
}

fn presence(hidden: bool) -> Decl {
    let fade = || Value::Map(vec![("opacity".into(), 0.0.into()), ("translate_y".into(), 10.0.into())]);
    decl(&[
        ("h", 40.0.into()),
        ("hidden", hidden.into()),
        ("transition", 20000.0.into()),
        ("easing", "linear".into()),
        ("enter", fade()),
        ("exit", fade()),
    ])
}

#[test]
fn hidden_nodes_fade_out_in_place_while_layout_moves_on() {
    use std::time::{Duration, Instant};
    let mut ui = Ui::new();
    ui.resize(400.0, 300.0);
    let card = create(&mut ui, ROOT, Kind::Box, presence(false), None, false);
    let below = create(&mut ui, ROOT, Kind::Box, decl(&[("h", 40.0.into())]), None, false);
    ui.layout();
    while ui.animating(Instant::now() + Duration::from_secs(60)) {}
    let t0 = Instant::now();
    ui.apply(Command::SetDecl { id: card, decl: presence(true) });
    ui.layout();
    assert_eq!(ui.node(below).unwrap().rect.y, 0.0);
    let ghost = ui.node(card).unwrap();
    assert!(ghost.painted() && ghost.rect.h == 40.0);
    assert!(!ui.hit_path(10.0, 10.0).contains(&card));
    let mid = ghost.visual(t0 + Duration::from_secs(10));
    assert!(mid.opacity > 0.4 && mid.opacity < 0.6 && mid.translate[1] > 4.0, "{mid:?}");

    ui.apply(Command::SetDecl { id: card, decl: presence(false) });
    let back = ui.node(card).unwrap().visual(Instant::now());
    assert!(back.opacity > 0.9, "volver a mostrar sigue desde donde iba: {back:?}");

    ui.apply(Command::SetDecl { id: card, decl: presence(true) });
    let end = Instant::now() + Duration::from_secs(30);
    while ui.animating(end) {}
    assert!(!ui.node(card).unwrap().painted());
}

#[test]
fn new_nodes_with_enter_animate_in() {
    use std::time::{Duration, Instant};
    let mut ui = Ui::new();
    ui.resize(400.0, 300.0);
    let card = create(&mut ui, ROOT, Kind::Box, presence(false), None, false);
    let plain = create(&mut ui, ROOT, Kind::Box, decl(&[("h", 40.0.into()), ("transition", 20000.0.into())]), None, false);
    let now = Instant::now();
    assert!(ui.node(card).unwrap().visual(now).opacity < 0.1);
    assert_eq!(ui.node(plain).unwrap().visual(now).opacity, 1.0);
    assert_eq!(ui.node(card).unwrap().visual(now + Duration::from_secs(25)).opacity, 1.0);
}

#[test]
fn removed_nodes_with_exit_leave_before_disappearing() {
    use std::time::{Duration, Instant};
    let mut ui = Ui::new();
    ui.resize(400.0, 300.0);
    let card = create(&mut ui, ROOT, Kind::Box, presence(false), None, false);
    let child = create(&mut ui, card, Kind::Box, decl(&[("h", 10.0.into())]), None, false);
    let below = create(&mut ui, ROOT, Kind::Box, decl(&[("h", 40.0.into())]), None, false);
    let plain = create(&mut ui, ROOT, Kind::Box, decl(&[("h", 40.0.into())]), None, false);
    ui.layout();
    while ui.animating(Instant::now() + Duration::from_secs(60)) {}
    ui.apply(Command::Remove { id: plain });
    assert!(ui.node(plain).is_none());

    ui.apply(Command::Remove { id: card });
    ui.layout();
    assert!(ui.node(card).is_some_and(|n| n.painted()) && ui.node(child).is_some());
    assert_eq!(ui.node(below).unwrap().rect.y, 0.0);
    ui.apply(Command::SetDecl { id: card, decl: presence(false) });
    assert!(ui.node(card).unwrap().style.hidden, "un nodo eliminado no vuelve");

    let end = Instant::now() + Duration::from_secs(30);
    while ui.animating(end) {}
    assert!(ui.node(card).is_none() && ui.node(child).is_none());
}

fn advance(ui: &mut Ui, ms: u64) {
    std::thread::sleep(std::time::Duration::from_millis(ms));
    ui.animating(std::time::Instant::now());
    ui.layout();
}

fn progress(since: std::time::Instant) -> f32 {
    (since.elapsed().as_secs_f32() / 0.4).min(1.0)
}

fn sized(pairs: &[(&str, Value)]) -> Decl {
    let mut all = vec![("transition", 400.0.into()), ("easing", "linear".into()), ("align_self", "start".into())];
    all.extend(pairs.iter().cloned());
    decl(&all)
}

#[test]
fn size_changes_animate_through_layout() {
    let mut ui = Ui::new();
    ui.resize(600.0, 400.0);
    let bar = create(&mut ui, ROOT, Kind::Box, sized(&[("w", 100.0.into()), ("h", 20.0.into())]), None, false);
    let padded = create(&mut ui, ROOT, Kind::Box, sized(&[("w", 50.0.into())]), None, false);
    create(&mut ui, padded, Kind::Box, decl(&[("h", 20.0.into())]), None, false);
    ui.layout();
    assert_eq!(ui.node(padded).unwrap().rect.h, 20.0);

    let start = std::time::Instant::now();
    ui.apply(Command::SetDecl { id: bar, decl: sized(&[("w", 300.0.into()), ("h", 20.0.into())]) });
    ui.apply(Command::SetDecl { id: padded, decl: sized(&[("w", 50.0.into()), ("py", 40.0.into())]) });
    ui.layout();
    assert!(ui.node(bar).unwrap().rect.w <= 101.0 + 200.0 * progress(start));
    advance(&mut ui, 200);
    let (w, h) = (ui.node(bar).unwrap().rect.w, ui.node(padded).unwrap().rect.h);
    assert!(w >= 199.0 && w <= 101.0 + 200.0 * progress(start), "ancho a mitad de camino: {w}");
    assert!(h >= 59.0 && h <= 21.0 + 80.0 * progress(start), "alto a mitad de camino: {h}");
    assert!(ui.node(bar).unwrap().resizing() || progress(start) == 1.0);
    advance(&mut ui, 300);
    advance(&mut ui, 0);
    assert_eq!(ui.node(bar).unwrap().rect.w, 300.0);
    assert_eq!(ui.node(padded).unwrap().rect.h, 100.0);
    assert!(!ui.node(bar).unwrap().resizing());
}

#[test]
fn exit_and_enter_sizes_close_and_open_the_gap() {
    let collapse = || Value::Map(vec![("h".into(), 0.0.into()), ("opacity".into(), 0.0.into())]);
    let card_decl = || sized(&[("h", 40.0.into()), ("enter", collapse()), ("exit", collapse())]);
    let mut ui = Ui::new();
    ui.resize(600.0, 400.0);
    let start = std::time::Instant::now();
    let card = create(&mut ui, ROOT, Kind::Box, card_decl(), None, false);
    let below = create(&mut ui, ROOT, Kind::Box, decl(&[("h", 40.0.into())]), None, false);
    ui.layout();
    assert!(ui.node(below).unwrap().rect.y <= 1.0 + 40.0 * progress(start), "entra desde alto 0");
    advance(&mut ui, 200);
    let y = ui.node(below).unwrap().rect.y;
    assert!(y >= 19.0 && y <= 1.0 + 40.0 * progress(start), "el hueco se abre poco a poco: {y}");
    advance(&mut ui, 300);
    advance(&mut ui, 0);
    assert_eq!(ui.node(below).unwrap().rect.y, 40.0);

    let start = std::time::Instant::now();
    ui.apply(Command::Remove { id: card });
    ui.layout();
    assert!(ui.node(below).unwrap().rect.y >= 39.0 - 40.0 * progress(start), "al salir no salta");
    assert!(!ui.hit_path(10.0, 10.0).contains(&card));
    advance(&mut ui, 200);
    let y = ui.node(below).unwrap().rect.y;
    assert!(y <= 21.0 && y >= 39.0 - 40.0 * progress(start), "el hueco se cierra poco a poco: {y}");
    advance(&mut ui, 300);
    advance(&mut ui, 0);
    assert!(ui.node(card).is_none());
    assert_eq!(ui.node(below).unwrap().rect.y, 0.0);
}

#[test]
fn collapsing_shrinks_padding_and_absorbs_the_gap() {
    let collapse = Value::Map(vec![("h".into(), 0.0.into())]);
    let mut ui = Ui::new();
    ui.resize(600.0, 400.0);
    let column = create(&mut ui, ROOT, Kind::Box, decl(&[("gap", 10.0.into())]), None, false);
    let card = create(
        &mut ui,
        column,
        Kind::Box,
        sized(&[("h", 40.0.into()), ("p", 16.0.into()), ("border", "1 subtle".into()), ("exit", collapse)]),
        None,
        false,
    );
    let below = create(&mut ui, column, Kind::Box, decl(&[("h", 40.0.into())]), None, false);
    ui.layout();
    assert_eq!(ui.node(below).unwrap().rect.y, 50.0);
    ui.apply(Command::Remove { id: card });
    ui.layout();
    advance(&mut ui, 350);
    let y = ui.node(below).unwrap().rect.y;
    assert!(y < 10.0, "al final del cierre no queda el gap ni el padding: {y}");
    advance(&mut ui, 100);
    advance(&mut ui, 0);
    assert!(ui.node(card).is_none());
    assert_eq!(ui.node(below).unwrap().rect.y, 0.0);
}

#[test]
fn keyboard_focus_reaches_buttons_and_shows_a_ring() {
    let mut ui = Ui::new();
    ui.resize(400.0, 300.0);
    let mut clip = FakeClipboard::default();
    let field = input(&mut ui, "");
    let save = create(&mut ui, ROOT, Kind::Button, Decl::default(), Some("Guardar"), true);
    let custom = create(&mut ui, ROOT, Kind::Box, decl(&[("h", 30.0.into()), ("focus_visible", Value::Map(vec![("bg".into(), "primary".into())]))]), None, true);
    create(&mut ui, ROOT, Kind::Box, decl(&[("h", 30.0.into())]), None, false);
    ui.layout();
    let none = Mods::default();

    ui.key_down(Key::Tab, none, &mut clip);
    assert_eq!(ui.focused(), Some(field));
    ui.key_down(Key::Tab, none, &mut clip);
    assert_eq!(ui.focused(), Some(save));
    assert!(ui.node(save).unwrap().style.ring.width > 0.0, "anillo del tema con teclado");
    ui.key_down(Key::Tab, none, &mut clip);
    assert_eq!(ui.focused(), Some(custom));
    assert_eq!(ui.node(custom).unwrap().style.ring.width, 0.0, "con focus_visible propio no hay anillo por defecto");
    assert_ne!(ui.node(custom).unwrap().style.bg.a, 0.0);
    ui.key_down(Key::Tab, Mods { shift: true, ..none }, &mut clip);
    assert_eq!(ui.focused(), Some(save));
    ui.take_events();

    assert!(ui.key_down(Key::Space, none, &mut clip));
    assert!(ui.node(save).unwrap().state.pressed);
    assert!(ui.take_events().iter().all(|e| !matches!(e, Event::Click(_))), "el clic llega al soltar");
    ui.key_up(Key::Space);
    assert!(!ui.node(save).unwrap().state.pressed);
    assert_eq!(ui.take_events(), vec![Event::Click(save)]);
    ui.key_down(Key::Enter, none, &mut clip);
    ui.key_up(Key::Enter);
    assert_eq!(ui.take_events(), vec![Event::Click(save)]);

    let r = ui.node(save).unwrap().rect;
    ui.pointer_moved(r.x + 5.0, r.y + 5.0);
    assert!(ui.node(save).unwrap().style.ring.width > 0.0, "mover el ratón no quita el anillo");
    ui.pointer_down(false);
    ui.pointer_up();
    assert_eq!(ui.focused(), Some(save));
    assert_eq!(ui.node(save).unwrap().style.ring.width, 0.0, "un clic enfoca sin anillo");

    ui.apply(Command::SetDisabled { id: save, disabled: true });
    assert_eq!(ui.focused(), None);
    ui.key_down(Key::Tab, none, &mut clip);
    ui.key_down(Key::Tab, none, &mut clip);
    assert_eq!(ui.focused(), Some(custom), "los deshabilitados se saltan");
    ui.key_down(Key::Escape, none, &mut clip);
    assert_eq!(ui.focused(), None);
}

#[test]
fn space_types_in_inputs() {
    let mut ui = Ui::new();
    ui.resize(400.0, 300.0);
    let mut clip = FakeClipboard::default();
    let field = input(&mut ui, "a");
    ui.layout();
    ui.apply(Command::Focus { id: Some(field) });
    assert!(!ui.key_down(Key::Space, Mods::default(), &mut clip));
}

#[test]
fn arrows_move_focus_inside_a_group_and_tab_enters_at_the_active_item() {
    let mut ui = Ui::new();
    ui.resize(400.0, 300.0);
    let mut clip = FakeClipboard::default();
    let none = Mods::default();
    let before = create(&mut ui, ROOT, Kind::Button, Decl::default(), Some("Antes"), true);
    let group = create(&mut ui, ROOT, Kind::Box, Decl::default(), None, false);
    ui.apply(Command::SetArrows { id: group, on: true });
    let items: Vec<u64> = (0..3).map(|_| create(&mut ui, group, Kind::Box, decl(&[("h", 30.0.into())]), None, true)).collect();
    let after = create(&mut ui, ROOT, Kind::Button, Decl::default(), Some("Después"), true);
    ui.apply(Command::SetActive { id: items[1], active: true });
    ui.layout();

    ui.key_down(Key::Tab, none, &mut clip);
    assert_eq!(ui.focused(), Some(before));
    ui.key_down(Key::Tab, none, &mut clip);
    assert_eq!(ui.focused(), Some(items[1]), "Tab entra por el elemento activo");
    assert!(ui.key_down(Key::Down, none, &mut clip));
    assert_eq!(ui.focused(), Some(items[2]));
    ui.key_down(Key::Down, none, &mut clip);
    assert_eq!(ui.focused(), Some(items[0]), "da la vuelta");
    ui.key_down(Key::Up, none, &mut clip);
    assert_eq!(ui.focused(), Some(items[2]));
    ui.key_down(Key::Home, none, &mut clip);
    assert_eq!(ui.focused(), Some(items[0]));
    ui.key_down(Key::End, none, &mut clip);
    assert_eq!(ui.focused(), Some(items[2]));
    assert!(!ui.key_down(Key::Right, none, &mut clip), "en columna, izquierda y derecha no hacen nada");
    ui.key_down(Key::Tab, none, &mut clip);
    assert_eq!(ui.focused(), Some(after), "Tab sale del grupo de una vez");
    ui.key_down(Key::Tab, Mods { shift: true, ..none }, &mut clip);
    assert_eq!(ui.focused(), Some(items[1]));

    ui.apply(Command::SetDisabled { id: items[2], disabled: true });
    ui.key_down(Key::Down, none, &mut clip);
    assert_eq!(ui.focused(), Some(items[0]), "los deshabilitados se saltan");
    ui.take_events();
    ui.key_down(Key::Enter, none, &mut clip);
    ui.key_up(Key::Enter);
    assert_eq!(ui.take_events(), vec![Event::Click(items[0])]);

    ui.apply(Command::SetDecl { id: group, decl: decl(&[("direction", "row".into())]) });
    ui.layout();
    ui.key_down(Key::Right, none, &mut clip);
    assert_eq!(ui.focused(), Some(items[1]), "en fila van izquierda y derecha");
    assert!(!ui.key_down(Key::Down, none, &mut clip));
}

#[test]
fn arrows_walk_a_virtual_list_and_wait_for_rows_that_do_not_exist_yet() {
    let mut ui = Ui::new();
    ui.resize(400.0, 400.0);
    let mut clip = FakeClipboard::default();
    let none = Mods::default();
    let mut list = FakeList::new(&mut ui, 1000, 0.0, Some(40.0));
    list.clickable = Some(|i| i != 5);
    list.serve(&mut ui, |_| 40.0);
    let after = create(&mut ui, ROOT, Kind::Button, Decl::default(), Some("Después"), true);
    ui.layout();

    ui.key_down(Key::Tab, none, &mut clip);
    assert_eq!(ui.focused(), Some(list.rows[&0]));
    ui.key_down(Key::Down, none, &mut clip);
    assert_eq!(ui.focused(), Some(list.rows[&1]));
    ui.key_down(Key::Up, none, &mut clip);
    assert!(ui.key_down(Key::Up, none, &mut clip), "arriba del todo no da la vuelta");
    assert_eq!(ui.focused(), Some(list.rows[&0]));

    ui.key_down(Key::PageDown, none, &mut clip);
    assert_eq!(ui.focused(), Some(list.rows[&7]), "una página son 300 px");
    ui.key_down(Key::Up, none, &mut clip);
    ui.key_down(Key::Up, none, &mut clip);
    assert_eq!(ui.focused(), Some(list.rows[&4]), "se salta la fila sin nada enfocable");

    ui.key_down(Key::End, none, &mut clip);
    list.serve(&mut ui, |_| 40.0);
    assert_eq!(ui.focused(), Some(list.rows[&999]), "la última fila se enfoca cuando existe");
    let r = ui.node(list.rows[&999]).unwrap().rect;
    assert_eq!(r.y + r.h, 300.0, "y queda a la vista");

    ui.key_down(Key::Tab, none, &mut clip);
    assert_eq!(ui.focused(), Some(after), "Tab sale de la lista de una vez");
    ui.key_down(Key::Tab, Mods { shift: true, ..none }, &mut clip);
    assert_eq!(ui.focused(), Some(list.rows[&999]), "y vuelve a la última fila enfocada");

    ui.key_down(Key::Home, none, &mut clip);
    list.serve(&mut ui, |_| 40.0);
    assert_eq!(ui.focused(), Some(list.rows[&0]));
    assert_eq!(list.y(&ui, 0), 0.0);
}

#[test]
fn list_focus_reveals_rows_of_variable_height() {
    let mut ui = Ui::new();
    ui.resize(400.0, 400.0);
    let mut clip = FakeClipboard::default();
    let none = Mods::default();
    let mut list = FakeList::new(&mut ui, 100_000, 0.0, None);
    list.clickable = Some(|_| true);
    let h = |i: usize| if i % 5 == 0 { 90.0 } else { 52.0 };
    list.serve(&mut ui, h);
    ui.key_down(Key::Tab, none, &mut clip);
    for key in [Key::Down, Key::PageDown, Key::End] {
        ui.key_down(key, none, &mut clip);
        list.serve(&mut ui, h);
        ui.layout();
        let f = ui.focused().expect("con foco");
        let r = ui.node(f).unwrap().rect;
        let i = list.rows.iter().find(|(_, n)| **n == f).map(|(i, _)| *i);
        assert!(r.y >= 0.0 && r.y + r.h <= 300.01, "{key:?}: fila {i:?} en {r:?}");
    }
}

#[test]
fn the_focused_row_survives_scrolling_away() {
    let mut ui = Ui::new();
    ui.resize(400.0, 400.0);
    let mut clip = FakeClipboard::default();
    let none = Mods::default();
    let mut list = FakeList::new(&mut ui, 10_000, 0.0, Some(40.0));
    list.clickable = Some(|_| true);
    list.serve(&mut ui, |_| 40.0);
    ui.key_down(Key::Tab, none, &mut clip);
    ui.key_down(Key::Down, none, &mut clip);
    let row = list.rows[&1];
    assert_eq!(ui.focused(), Some(row));

    ui.apply(Command::ScrollTo { id: list.id, x: None, y: Some(200_000.0) });
    list.serve(&mut ui, |_| 40.0);
    assert_eq!(list.rows.get(&1), Some(&row), "la fila con foco no se destruye");
    assert_eq!(ui.focused(), Some(row));
    assert!(list.rows.contains_key(&5000));

    ui.key_down(Key::Down, none, &mut clip);
    list.serve(&mut ui, |_| 40.0);
    assert_eq!(ui.focused(), Some(list.rows[&2]), "la siguiente flecha vuelve a la lista desde la fila con foco");
    assert_eq!(list.y(&ui, 2), 0.0);
    ui.apply(Command::ScrollTo { id: list.id, x: None, y: Some(200_000.0) });
    list.serve(&mut ui, |_| 40.0);
    assert!(!list.rows.contains_key(&1), "la fila que perdió el foco ya se puede destruir");
}

#[test]
fn unfocusable_nodes_still_click_but_never_take_focus() {
    let mut ui = Ui::new();
    ui.resize(400.0, 300.0);
    let mut clip = FakeClipboard::default();
    let none = Mods::default();
    let field = input(&mut ui, "hola");
    let tool = create(&mut ui, ROOT, Kind::Button, Decl::default(), Some("Negrita"), true);
    ui.apply(Command::SetFocusable { id: tool, focusable: false });
    let save = create(&mut ui, ROOT, Kind::Button, Decl::default(), Some("Guardar"), true);
    ui.layout();

    ui.key_down(Key::Tab, none, &mut clip);
    ui.key_down(Key::Tab, none, &mut clip);
    assert_eq!(ui.focused(), Some(save), "Tab se salta el nodo");
    ui.apply(Command::Focus { id: Some(field) });
    ui.apply(Command::Focus { id: Some(tool) });
    assert_eq!(ui.focused(), Some(field), "enfocarlo a mano no hace nada");
    ui.take_events();

    let r = ui.node(tool).unwrap().rect;
    ui.pointer_moved(r.x + 5.0, r.y + 5.0);
    ui.pointer_down(false);
    ui.pointer_up();
    assert_eq!(ui.focused(), Some(field), "un clic no le quita el foco al input");
    assert_eq!(ui.take_events(), vec![Event::Click(tool)]);

    ui.apply(Command::SetFocusable { id: save, focusable: false });
    ui.apply(Command::Focus { id: Some(save) });
    assert_eq!(ui.focused(), Some(field));
    ui.apply(Command::SetFocusable { id: field, focusable: false });
    assert_eq!(ui.focused(), None, "quitarlo con foco lo desenfoca");
}

#[test]
fn hiding_a_container_blurs_the_focus_inside_it() {
    let mut ui = Ui::new();
    ui.resize(400.0, 300.0);
    let panel = create(&mut ui, ROOT, Kind::Box, Decl::default(), None, false);
    let field = {
        let id = next_id();
        ui.apply(Command::Create { id, parent: Some(panel), index: None, kind: Kind::Input, decl: Decl::default(), text: None, clickable: false });
        id
    };
    ui.layout();
    ui.apply(Command::Focus { id: Some(field) });
    assert_eq!(ui.focused(), Some(field));
    ui.apply(Command::SetDecl { id: panel, decl: decl(&[("hidden", true.into())]) });
    assert_eq!(ui.focused(), None);
}

#[test]
fn visible_spinners_keep_frames_coming() {
    let mut ui = Ui::new();
    ui.resize(400.0, 300.0);
    let view = create(&mut ui, ROOT, Kind::Box, Decl::default(), None, false);
    create(&mut ui, view, Kind::Spinner, decl(&[("w", 20.0.into()), ("h", 20.0.into())]), None, false);
    ui.layout();
    assert!(ui.animating(std::time::Instant::now()));
    ui.apply(Command::SetDecl { id: view, decl: decl(&[("hidden", true.into())]) });
    ui.layout();
    assert!(!ui.animating(std::time::Instant::now()), "un spinner dentro de algo oculto no pide frames");
}

#[test]
fn truncated_text_ends_with_an_ellipsis_that_fits() {
    let mut ui = Ui::new();
    ui.resize(400.0, 300.0);
    let narrow = create(&mut ui, ROOT, Kind::Text, decl(&[("w", 80.0.into()), ("truncate", true.into())]), Some("Un mensaje de commit bastante largo"), false);
    let wide = create(&mut ui, ROOT, Kind::Text, decl(&[("w", 390.0.into()), ("truncate", true.into())]), Some("Corto"), false);
    ui.layout();
    let node = ui.node(narrow).unwrap();
    let (width, short) = node.truncated.as_ref().expect("el texto largo se acorta");
    assert_eq!(*width, 80.0);
    assert!(short.width() <= 80.5 && short.width() > 40.0, "ocupa casi todo el ancho sin pasarse: {}", short.width());
    assert!(ui.node(wide).unwrap().truncated.is_none(), "lo que cabe no se toca");

    ui.apply(Command::SetDecl { id: narrow, decl: decl(&[("w", 390.0.into()), ("truncate", true.into())]) });
    ui.layout();
    assert!(ui.node(narrow).unwrap().truncated.is_none(), "si después cabe, vuelve el texto completo");
}

#[test]
fn tabs_are_drawn_as_spaces() {
    let mut ui = Ui::new();
    ui.resize(400.0, 300.0);
    let tabbed = create(&mut ui, ROOT, Kind::Text, Decl::default(), Some("a\tb"), false);
    let spaced = create(&mut ui, ROOT, Kind::Text, Decl::default(), Some("a    b"), false);
    let field = input(&mut ui, "x\ty");
    ui.layout();
    let width = |id| ui.node(id).unwrap().text_layout.as_ref().unwrap().width();
    assert_eq!(width(tabbed), width(spaced));
    assert_eq!(ui.node(field).unwrap().text.as_deref(), Some("x\ty"), "el valor del input no cambia");
}

#[test]
fn buttons_with_their_own_bg_hover_in_that_color() {
    let mut ui = Ui::new();
    ui.resize(400.0, 300.0);
    let plain = create(&mut ui, ROOT, Kind::Button, Decl::default(), Some("Azul"), true);
    let custom = create(&mut ui, ROOT, Kind::Button, decl(&[("bg", "subtle".into())]), Some("Gris"), true);
    let explicit = create(&mut ui, ROOT, Kind::Button, decl(&[("bg", "subtle".into()), ("hover", Value::Map(vec![("bg".into(), "danger".into())]))]), Some("Rojo"), true);
    ui.layout();
    let hovered = |ui: &mut Ui, id: u64| {
        let r = ui.node(id).unwrap().rect;
        ui.pointer_moved(r.x + 4.0, r.y + 4.0);
        let n = ui.node(id).unwrap();
        (n.style.bg, n.decl.hover.as_ref().and_then(|h| h.bg.clone()))
    };
    let idle = ui.node(custom).unwrap().style.bg;
    let (bg, _) = hovered(&mut ui, custom);
    assert_eq!((bg.r, bg.g, bg.b), (idle.r, idle.g, idle.b), "el hover usa el mismo color");
    assert!(bg.a < idle.a, "un poco más transparente");
    let (_, rule) = hovered(&mut ui, plain);
    assert_eq!(format!("{rule:?}"), format!("{:?}", Some(layrs_core::style::Responsive::One(layrs_core::style::ColorRef::parse("primary/85").unwrap()))));
    let (_, rule) = hovered(&mut ui, explicit);
    assert_eq!(format!("{rule:?}"), format!("{:?}", Some(layrs_core::style::Responsive::One(layrs_core::style::ColorRef::parse("danger").unwrap()))));
}

#[test]
fn lists_can_scroll_sideways_to_their_widest_row() {
    let mut ui = Ui::new();
    ui.resize(400.0, 400.0);
    let id = create(&mut ui, ROOT, Kind::List, decl(&[("h", 300.0.into()), ("w", 200.0.into())]), None, false);
    ui.apply(Command::SetScrollAxes { id, x: true, y: true });
    ui.apply(Command::ListConfig { id, count: 3, gap: 0.0, estimate: Some(30.0), overscan: 0.0 });
    ui.layout();
    ui.take_events();
    let widths = [100.0, 500.0, 50.0];
    let rows: Vec<u64> = widths.iter().enumerate().map(|(i, w)| {
        let wrapper = create(&mut ui, id, Kind::Box, Decl::default(), None, false);
        create(&mut ui, wrapper, Kind::Box, decl(&[("w", (*w as f64).into()), ("h", 30.0.into())]), None, false);
        ui.apply(Command::ListSlot { id, node: wrapper, index: i });
        wrapper
    }).collect();
    ui.layout();
    let sc = ui.node(id).unwrap().scroller.unwrap();
    assert_eq!(sc.content[0], 500.0, "el ancho del contenido es el de la fila más ancha");
    for row in &rows {
        assert_eq!(ui.node(*row).unwrap().rect.w, 500.0, "todas las filas ocupan ese ancho");
    }
    ui.pointer_moved(50.0, 50.0);
    ui.scroll_by(120.0, 0.0);
    ui.layout();
    assert_eq!(ui.node(rows[0]).unwrap().rect.x, -120.0);
    ui.scroll_by(10_000.0, 0.0);
    ui.layout();
    assert_eq!(ui.node(rows[0]).unwrap().rect.x, -300.0, "no pasa del final");

    ui.apply(Command::ListReset { id, count: 1, kept: vec![(rows[0], 0)] });
    ui.layout();
    assert_eq!(ui.node(id).unwrap().scroller.unwrap().content[0], 200.0, "al cambiar los elementos se vuelve a medir");
    assert_eq!(ui.node(rows[0]).unwrap().rect.x, 0.0);
}

#[test]
fn layers_cover_the_window_trap_focus_and_give_it_back() {
    let mut ui = Ui::new();
    ui.resize(400.0, 300.0);
    let view = create(&mut ui, ROOT, Kind::Box, decl(&[("grow", true.into())]), None, false);
    let open = create(&mut ui, view, Kind::Button, Decl::default(), Some("Abrir"), true);
    let other = create(&mut ui, view, Kind::Button, Decl::default(), Some("Otro"), true);
    let layer = create(&mut ui, view, Kind::Layer,
                       decl(&[("visible", false.into()), ("align", "center".into()), ("justify", "center".into())]), None, false);
    let panel = create(&mut ui, layer, Kind::Box, decl(&[("w", 200.0.into()), ("h", 100.0.into())]), None, false);
    let cancel = create(&mut ui, panel, Kind::Button, Decl::default(), Some("Cancelar"), true);
    let accept = create(&mut ui, panel, Kind::Button, Decl::default(), Some("Aceptar"), true);
    let later = create(&mut ui, ROOT, Kind::Box, decl(&[("h", 10.0.into())]), None, false);
    assert_eq!(ui.node(ROOT).unwrap().children, vec![view, later, layer]);
    assert_eq!(ui.node(layer).unwrap().parent, Some(ROOT));
    ui.layout();
    let mut clip = FakeClipboard::default();
    ui.apply(Command::Focus { id: Some(open) });
    ui.apply(Command::SetDecl { id: layer, decl: decl(&[("align", "center".into()), ("justify", "center".into())]) });
    ui.layout();
    let r = ui.node(layer).unwrap().rect;
    assert_eq!((r.x, r.y, r.w, r.h), (0.0, 0.0, 400.0, 300.0));
    assert_eq!(ui.node(panel).unwrap().rect.x, 100.0);
    assert_eq!(ui.focused(), Some(cancel));
    ui.key_down(Key::Tab, NONE, &mut clip);
    assert_eq!(ui.focused(), Some(accept));
    ui.key_down(Key::Tab, NONE, &mut clip);
    assert_eq!(ui.focused(), Some(cancel));
    ui.take_events();
    let o = ui.node(other).unwrap().rect;
    ui.pointer_moved(o.x + 2.0, o.y + 2.0);
    assert!(!ui.hovered().contains(&other));
    ui.pointer_down(false);
    ui.pointer_up();
    assert_eq!(ui.take_events(), vec![Event::Dismiss(layer)]);
    ui.pointer_moved(295.0, 195.0);
    ui.pointer_down(false);
    ui.pointer_up();
    assert!(!ui.take_events().iter().any(|e| matches!(e, Event::Dismiss(_) | Event::Click(_))), "clicks inside the panel do not dismiss");
    ui.apply(Command::Focus { id: Some(cancel) });
    ui.take_events();
    ui.key_down(Key::Escape, NONE, &mut clip);
    assert_eq!(ui.take_events(), vec![Event::Dismiss(layer)]);
    ui.apply(Command::SetDecl { id: layer, decl: decl(&[("visible", false.into())]) });
    ui.layout();
    assert_eq!(ui.focused(), Some(open));
    ui.apply(Command::Remove { id: view });
    assert!(ui.node(layer).is_none(), "a layer goes away with the view that made it");
}

#[test]
fn hover_follows_layout_changes_under_a_still_pointer() {
    let mut ui = Ui::new();
    ui.resize(400.0, 300.0);
    let button = create(&mut ui, ROOT, Kind::Button, decl(&[("w", 100.0.into())]), Some("Resuelto"), true);
    let layer = create(&mut ui, ROOT, Kind::Layer, Decl::default(), None, false);
    ui.layout();
    ui.pointer_moved(10.0, 10.0);
    assert!(ui.hovered().contains(&layer) && !ui.hovered().contains(&button));
    ui.apply(Command::SetDecl { id: layer, decl: decl(&[("visible", false.into())]) });
    ui.layout();
    assert!(ui.hovered().contains(&button), "{:?}", ui.hovered());
    ui.take_events();
    ui.pointer_down(false);
    ui.pointer_up();
    assert!(ui.take_events().contains(&Event::Click(button)));
}

#[test]
fn bounds_cover_children_that_stick_out() {
    let mut ui = Ui::new();
    ui.resize(400.0, 300.0);
    let parent = create(&mut ui, ROOT, Kind::Box, decl(&[("w", 100.0.into()), ("h", 50.0.into()), ("align", "start".into())]), None, false);
    let child = create(&mut ui, parent, Kind::Box, decl(&[("w", 300.0.into()), ("h", 120.0.into()), ("shrink", 0.0.into())]), None, false);
    let clipped = create(&mut ui, ROOT, Kind::Box, decl(&[("w", 100.0.into()), ("h", 50.0.into()), ("clip", true.into())]), None, false);
    create(&mut ui, clipped, Kind::Box, decl(&[("w", 300.0.into()), ("h", 120.0.into()), ("shrink", 0.0.into())]), None, false);
    ui.layout();
    let (p, c) = (ui.node(parent).unwrap(), ui.node(child).unwrap());
    assert_eq!((p.bounds.w, p.bounds.h), (c.rect.w, c.rect.h));
    let k = ui.node(clipped).unwrap();
    assert_eq!(k.bounds, k.rect, "clipped children do not widen the bounds");
}

#[test]
fn text_rewraps_when_width_changes_back_and_forth() {
    let mut ui = Ui::new();
    ui.resize(800.0, 300.0);
    let long = "Una frase bastante larga que se parte en varias líneas cuando falta sitio";
    let wrap = create(&mut ui, ROOT, Kind::Text, Decl::default(), Some(long), false);
    let centered = create(&mut ui, ROOT, Kind::Text, decl(&[("text_align", "center".into())]), Some("Hola"), false);
    ui.layout();
    let one_line = ui.node(wrap).unwrap().rect.h;
    let line_w = ui.node(centered).unwrap().text_layout.as_ref().unwrap().width();
    ui.resize(150.0, 300.0);
    ui.layout();
    let narrow = ui.node(wrap).unwrap().rect.h;
    assert!(narrow > one_line * 2.0);
    let layout = ui.node(wrap).unwrap().text_layout.as_ref().unwrap();
    assert!(layout.width() <= 150.5 && layout.len() > 2);
    ui.resize(800.0, 300.0);
    ui.layout();
    assert_eq!(ui.node(wrap).unwrap().rect.h, one_line);
    assert_eq!(ui.node(wrap).unwrap().text_layout.as_ref().unwrap().len(), 1);
    ui.resize(150.0, 300.0);
    ui.layout();
    assert_eq!(ui.node(wrap).unwrap().rect.h, narrow);
    let c = ui.node(centered).unwrap();
    assert!(c.text_layout.as_ref().unwrap().width() >= line_w);
    ui.apply(Command::SetText { id: wrap, text: "Corta".into() });
    ui.layout();
    assert_eq!(ui.node(wrap).unwrap().rect.h, one_line);
}

#[test]
fn right_click_and_the_menu_key_ask_for_the_nearest_context_menu() {
    let mut ui = Ui::new();
    ui.resize(400.0, 300.0);
    let row = create(&mut ui, ROOT, Kind::Box, decl(&[("w", 200.0.into()), ("h", 40.0.into())]), None, true);
    let label = create(&mut ui, row, Kind::Text, Decl::default(), Some("fila"), false);
    ui.layout();
    ui.pointer_moved(10.0, 10.0);
    assert!(!ui.context_click(), "no node offers a menu yet");
    ui.apply(Command::SetContext { id: row, on: true });
    assert!(ui.node(label).unwrap().rect.contains(10.0, 10.0));
    assert!(ui.context_click());
    assert_eq!(ui.context_origin(), (10.0, 10.0));
    assert_eq!(ui.take_events(), vec![Event::Focus(row), Event::Context(row)], "it focuses but does not click");
    assert!(ui.context_from_keyboard());
    assert_eq!(ui.context_origin(), (0.0, 40.0));
    assert_eq!(ui.take_events(), vec![Event::Context(row)]);
    ui.apply(Command::SetDisabled { id: row, disabled: true });
    assert!(!ui.context_click());
}

#[test]
fn inputs_offer_an_edit_menu_and_keep_the_clicked_selection() {
    let mut ui = Ui::new();
    ui.resize(400.0, 300.0);
    let input = create(&mut ui, ROOT, Kind::Input, decl(&[("w", 200.0.into())]), Some("hola mundo"), false);
    ui.layout();
    ui.pointer_moved(15.0, 10.0);
    assert!(ui.context_click());
    let (id, caret) = ui.selection().unwrap();
    assert!(id == input && caret.is_empty() && caret.start < 3, "the click places the caret: {caret:?}");
    assert_eq!(ui.take_events(), vec![Event::Focus(input), Event::EditMenu(input)]);
    ui.select(input, 0..4);
    assert!(ui.context_click());
    assert_eq!(ui.selection(), Some((input, 0..4)), "a click inside the selection keeps it");
    ui.pointer_moved(190.0, 10.0);
    ui.context_click();
    assert_eq!(ui.selection(), Some((input, 10..10)));
    ui.take_events();
    ui.apply(Command::SetContext { id: input, on: true });
    ui.context_from_keyboard();
    assert_eq!(ui.take_events(), vec![Event::Context(input)], "context_menu= replaces it");
    ui.apply(Command::SetContext { id: input, on: false });
    assert!(!ui.context_click() && !ui.context_from_keyboard());
}

fn textarea(ui: &mut Ui, text: &str, rows: (u16, u16)) -> u64 {
    let d = decl(&[("w", 200.0.into()), ("h", "auto".into()), ("py", 8.0.into())]);
    let id = create(ui, ROOT, Kind::Input, d, Some(text), false);
    ui.apply(Command::SetRows { id, min: rows.0, max: rows.1 });
    ui.layout();
    id
}

fn caret(ui: &Ui) -> usize {
    ui.selection().unwrap().1.end
}

#[test]
fn textareas_edit_several_lines() {
    let mut ui = Ui::new();
    ui.resize(400.0, 300.0);
    let id = textarea(&mut ui, "uno\r\ndos", (3, 3));
    let mut clip = FakeClipboard::default();
    assert_eq!(value(&ui, id), "uno\ndos");
    ui.apply(Command::Focus { id: Some(id) });
    assert_eq!(ui.selection(), Some((id, 0..0)), "focusing does not select everything");
    ui.key_down(Key::End, NONE, &mut clip);
    ui.key_down(Key::Enter, NONE, &mut clip);
    ui.insert_text("y");
    assert_eq!(value(&ui, id), "uno\ny\ndos");
    assert!(!ui.take_events().iter().any(|e| matches!(e, Event::Submit(_))));
    ui.key_down(Key::Enter, CMD, &mut clip);
    assert!(ui.take_events().contains(&Event::Submit(id)));
    ui.key_down(Key::Down, NONE, &mut clip);
    assert_eq!(caret(&ui), 7);
    ui.key_down(Key::Up, Mods { shift: true, ..NONE }, &mut clip);
    ui.key_down(Key::Char('c'), CMD, &mut clip);
    assert_eq!(clip.0.as_deref(), Some("\nd"));
    ui.key_down(Key::End, CMD, &mut clip);
    clip.0 = Some("\r\na\r\tb".into());
    ui.key_down(Key::Char('v'), CMD, &mut clip);
    assert_eq!(value(&ui, id), "uno\ny\ndos\na\n\tb");
    ui.key_down(Key::Home, CMD, &mut clip);
    assert_eq!(caret(&ui), 0);
    ui.key_down(Key::Delete, NONE, &mut clip);
    ui.key_down(Key::Down, NONE, &mut clip);
    ui.key_down(Key::Home, NONE, &mut clip);
    ui.key_down(Key::Backspace, NONE, &mut clip);
    assert_eq!(value(&ui, id), "noy\ndos\na\n\tb", "backspace joins lines");
}

#[test]
fn long_words_stay_inside_a_row() {
    let mut ui = Ui::new();
    ui.resize(300.0, 400.0);
    let row = create(&mut ui, ROOT, Kind::Box, decl(&[("direction", "row".into()), ("gap", 8.0.into())]), None, false);
    let avatar = create(&mut ui, row, Kind::Box, decl(&[("w", 40.0.into()), ("h", 40.0.into()), ("shrink", 0.0.into())]), None, false);
    let column = create(&mut ui, row, Kind::Box, decl(&[]), None, false);
    let url = create(&mut ui, column, Kind::Text, decl(&[]), Some(&"0123456789abcdef".repeat(8)), false);
    let label = create(&mut ui, ROOT, Kind::Button, decl(&[("w", 20.0.into())]), Some("Guardar"), false);
    ui.layout();
    let lines = |id| ui.node(id).unwrap().text_layout.as_ref().unwrap().len();
    let r = ui.node(url).unwrap().rect;
    assert!(r.x + r.w <= 300.0 && r.w > 200.0 && lines(url) > 2, "{r:?}");
    assert_eq!(ui.node(avatar).unwrap().rect.w, 40.0);
    assert_eq!(lines(label), 1);
}

#[test]
fn textareas_wrap_grow_and_scroll() {
    let mut ui = Ui::new();
    ui.resize(400.0, 600.0);
    let id = textarea(&mut ui, "", (2, 4));
    let mut clip = FakeClipboard::default();
    let height = |ui: &Ui| ui.node(id).unwrap().rect.h;
    let offset = |ui: &Ui| ui.node(id).unwrap().scroller.unwrap().offset[1];
    let two = height(&ui);
    ui.apply(Command::Focus { id: Some(id) });
    ui.insert_text("una frase larga que no cabe en doscientos puntos de ancho y se parte");
    ui.layout();
    let wrapped = height(&ui);
    assert!(wrapped > two, "wrapped lines count: {two} {wrapped}");
    ui.insert_text(&"\nlinea".repeat(20));
    ui.layout();
    let four = height(&ui);
    let row = layrs_core::line_height(ui.node(id).unwrap());
    assert!((four - two - 2.0 * row).abs() < 2.0, "{two} {four} {row}");
    let node = ui.node(id).unwrap();
    let max = node.scroller.unwrap().max(1);
    assert!(max > 10.0 * row && (offset(&ui) - max).abs() < 1.0, "the caret stays in view");

    ui.pointer_moved(50.0, 30.0);
    assert!(ui.scroll_by(0.0, -100.0));
    ui.layout();
    assert!((offset(&ui) - (max - 100.0)).abs() < 1.0, "the wheel moves away from the caret");
    ui.pointer_down(false);
    ui.pointer_up();
    let clicked = caret(&ui);
    assert!(clicked > 0 && clicked < value(&ui, id).len());
    ui.key_down(Key::Home, CMD, &mut clip);
    assert_eq!(offset(&ui), 0.0);
    ui.key_down(Key::PageDown, NONE, &mut clip);
    ui.key_down(Key::PageDown, NONE, &mut clip);
    assert!(offset(&ui) > row);
    ui.key_down(Key::Char('a'), CMD, &mut clip);
    ui.key_down(Key::Delete, NONE, &mut clip);
    ui.layout();
    assert_eq!((height(&ui), offset(&ui)), (two, 0.0));
    ui.insert_text(&"abcdefghij".repeat(9));
    ui.layout();
    let node = ui.node(id).unwrap();
    let field = &node.edit.as_ref().unwrap().field;
    assert!(field.line_count() > 2 && field.width() <= node.content.w, "words wider than the field break");
}

#[test]
fn undo_goes_word_by_word_and_redo_comes_back() {
    let mut ui = Ui::new();
    ui.resize(400.0, 300.0);
    let id = input(&mut ui, "");
    let mut clip = FakeClipboard(Some(" pegado".into()));
    let shift = Mods { shift: true, ..CMD };
    ui.apply(Command::Focus { id: Some(id) });
    let typed = |ui: &mut Ui, text: &str| text.chars().for_each(|c| ui.insert_text(&c.to_string()));
    typed(&mut ui, "hola año ñu");
    ui.key_down(Key::Char('v'), CMD, &mut clip);
    ui.key_down(Key::Backspace, NONE, &mut clip);
    ui.key_down(Key::Backspace, NONE, &mut clip);
    let steps = ["hola año ñu pega", "hola año ñu pegado", "hola año ñu", "hola año ", "hola ", ""];
    for (i, text) in steps.iter().enumerate() {
        assert_eq!(value(&ui, id), *text, "step {i}");
        ui.take_events();
        ui.key_down(Key::Char('z'), CMD, &mut clip);
        assert_eq!(last_change(&mut ui).as_deref(), steps.get(i + 1).copied());
    }
    assert!(!ui.can_undo(id, false) && ui.can_undo(id, true));
    for (i, text) in steps.iter().rev().enumerate() {
        assert_eq!((value(&ui, id).as_str(), caret(&ui)), (*text, text.len()));
        ui.key_down(if i % 2 == 0 { Key::Char('y') } else { Key::Char('Z') }, if i % 2 == 0 { CMD } else { shift }, &mut clip);
    }
    ui.key_down(Key::Char('z'), CMD, &mut clip);
    typed(&mut ui, "!");
    assert!(!ui.can_undo(id, true), "a new edit drops what could be redone");

    ui.key_down(Key::Char('a'), CMD, &mut clip);
    typed(&mut ui, "ya");
    ui.key_down(Key::Char('z'), CMD, &mut clip);
    assert_eq!(value(&ui, id), "hola año ñu pegado!");
    assert_eq!(ui.selection(), Some((id, 0..value(&ui, id).len())), "the replaced selection comes back");
}

#[test]
fn text_set_by_the_app_starts_a_new_history() {
    let mut ui = Ui::new();
    ui.resize(400.0, 300.0);
    let id = input(&mut ui, "");
    let mut clip = FakeClipboard::default();
    let set = |ui: &mut Ui, text: &str| ui.apply(Command::SetText { id, text: text.into() });
    ui.apply(Command::Focus { id: Some(id) });
    for c in ["a", "ñ", "o"] {
        ui.insert_text(c);
        let upper = value(&ui, id).to_uppercase();
        set(&mut ui, &upper);
    }
    assert_eq!(value(&ui, id), "AÑO");
    ui.key_down(Key::Char('z'), CMD, &mut clip);
    assert_eq!(value(&ui, id), "", "a correction from on_change is undone with the typing");
    ui.key_down(Key::Char('y'), CMD, &mut clip);
    assert_eq!(value(&ui, id), "AÑO");

    ui.insert_text("x");
    ui.pointer_moved(390.0, 290.0);
    ui.pointer_down(false);
    ui.pointer_up();
    set(&mut ui, "otra nota");
    ui.apply(Command::Focus { id: Some(id) });
    ui.key_down(Key::Char('z'), CMD, &mut clip);
    assert_eq!(value(&ui, id), "otra nota");
    ui.insert_text("x");
    set(&mut ui, "");
    assert!(!ui.can_undo(id, false), "clearing the field forgets it");

    ui.apply(Command::SetMask { id, mask: Some('•') });
    ui.insert_text("secreto");
    ui.key_down(Key::Char('z'), CMD, &mut clip);
    assert_eq!(value(&ui, id), "secreto", "passwords keep no history");
}

#[test]
fn undo_and_redo_always_return_to_the_same_texts() {
    let mut ui = Ui::new();
    ui.resize(400.0, 300.0);
    let id = textarea(&mut ui, "inicio", (3, 6));
    let mut clip = FakeClipboard(Some("más\nlíneas 😀".into()));
    ui.apply(Command::Focus { id: Some(id) });
    let mut seed = 7u32;
    let keys = [Key::Left, Key::Right, Key::Up, Key::End, Key::Backspace, Key::Delete, Key::Enter];
    for _ in 0..600 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let r = (seed >> 16) as usize;
        let mods = Mods { shift: r % 5 == 0, word: r % 7 == 0, command: false, control: false, alt: false };
        match r % 16 {
            0..6 => ui.insert_text(["a", "ñ", " ", "b", "😀", "x"][r % 16]),
            6..13 => _ = ui.key_down(keys[r % 16 - 6], mods, &mut clip),
            13 => _ = ui.key_down(Key::Char('v'), CMD, &mut clip),
            14 => _ = ui.key_down(Key::Char('z'), CMD, &mut clip),
            _ => _ = ui.key_down(Key::Char('y'), CMD, &mut clip),
        }
    }
    let end = value(&ui, id);
    let mut back = vec![end];
    while ui.can_undo(id, false) {
        ui.undo(id, false);
        back.push(value(&ui, id));
    }
    assert_eq!(back.last().unwrap(), "inicio");
    assert!(back.len() > 30);
    for text in back.iter().rev().skip(1) {
        ui.undo(id, true);
        assert_eq!(&value(&ui, id), text);
    }
}

#[test]
fn images_keep_their_shape_and_never_grow_past_their_size() {
    let mut ui = Ui::new();
    ui.resize(400.0, 1000.0);
    let picture = |w: f32, h: f32| Some(layrs_core::Picture::new([w, h], 0, std::sync::Arc::new(()), None));
    let mut add = |parent, d: &[(&str, Value)], size: (f32, f32)| {
        let id = create(&mut ui, parent, Kind::Image, decl(d), None, false);
        ui.apply(Command::SetImage { id, picture: picture(size.0, size.1) });
        id
    };
    let logo = add(ROOT, &[], (100.0, 50.0));
    let photo = add(ROOT, &[], (4000.0, 2000.0));
    let wide = add(ROOT, &[("w", 200.0.into())], (4000.0, 2000.0));
    let tall = add(ROOT, &[("h", 40.0.into())], (4000.0, 2000.0));
    let full = add(ROOT, &[("w", "fill".into())], (100.0, 50.0));
    let half = add(ROOT, &[("max_w", "50%".into())], (4000.0, 2000.0));
    let limited = add(ROOT, &[("max_h", 30.0.into())], (100.0, 50.0));
    let both = add(ROOT, &[("w", 40.0.into()), ("h", 40.0.into())], (100.0, 50.0));
    let padded = add(ROOT, &[("p", 5.0.into())], (100.0, 50.0));
    let centered = add(ROOT, &[("align_self", "center".into())], (100.0, 50.0));
    let row = create(&mut ui, ROOT, Kind::Box, decl(&[("direction", "row".into()), ("h", 90.0.into()), ("shrink", 0.0.into())]), None, false);
    let in_row = create(&mut ui, row, Kind::Image, decl(&[]), None, false);
    ui.layout();
    assert_eq!(ui.node(in_row).unwrap().rect.w, 0.0, "nothing to show yet");
    ui.apply(Command::SetImage { id: in_row, picture: picture(100.0, 50.0) });
    ui.layout();
    let size = |id| (ui.node(id).unwrap().rect.w, ui.node(id).unwrap().rect.h);
    let got = [logo, photo, wide, tall, full, half, limited, both, padded, centered, in_row].map(size);
    let want = [(100.0, 50.0), (400.0, 200.0), (200.0, 100.0), (80.0, 40.0), (400.0, 200.0), (200.0, 100.0), (60.0, 30.0),
        (40.0, 40.0), (110.0, 60.0), (100.0, 50.0), (100.0, 50.0)];
    assert_eq!(got, want);
    assert_eq!(ui.node(centered).unwrap().rect.x, 150.0);

    let shown = |ui: &Ui| ui.node(both).unwrap().picture_rect().map(|r| (r.w, r.h)).unwrap();
    assert_eq!(shown(&ui), (40.0, 20.0));
    ui.apply(Command::SetFit { id: both, fit: layrs_core::Fit::Cover });
    assert_eq!(shown(&ui), (80.0, 40.0));
    ui.apply(Command::SetFit { id: both, fit: layrs_core::Fit::Fill });
    assert_eq!(shown(&ui), (40.0, 40.0));
    ui.apply(Command::SetImage { id: logo, picture: None });
    ui.layout();
    assert_eq!(ui.node(logo).unwrap().rect.h, 0.0);
}

#[test]
fn animated_images_ask_for_frames_only_while_visible() {
    use std::time::{Duration, Instant};
    let mut ui = Ui::new();
    ui.resize(200.0, 100.0);
    let scroll = create(&mut ui, ROOT, Kind::Scroll, decl(&[("h", 100.0.into())]), None, false);
    let id = create(&mut ui, scroll, Kind::Image, decl(&[]), None, false);
    create(&mut ui, scroll, Kind::Box, decl(&[("h", 400.0.into()), ("shrink", 0.0.into())]), None, false);
    ui.apply(Command::SetImageSize { id, size: [50.0, 40.0] });
    ui.layout();
    assert_eq!(ui.node(id).unwrap().rect.h, 40.0, "the space is kept before the pixels arrive");
    let start = Instant::now();
    assert!(ui.next_picture_frame(start).is_none());
    let timeline = |plays| Some(layrs_core::Timeline { ends: vec![100, 300], plays });
    let play = |ui: &mut Ui, plays| {
        let picture = layrs_core::Picture::new([50.0, 40.0], 0, std::sync::Arc::new(()), timeline(plays));
        ui.apply(Command::SetImage { id, picture: Some(picture) });
        ui.layout();
        ui.next_picture_frame(start).unwrap() - Duration::from_millis(100)
    };
    let ms = Duration::from_millis;
    let since = play(&mut ui, None);
    let frame = |ui: &Ui, at: u64| ui.node(id).unwrap().picture_frame(since + ms(at));
    assert_eq!([0, 99, 100, 299, 300, 399, 400].map(|t| frame(&ui, t)), [0, 0, 1, 1, 0, 0, 1]);
    assert_eq!(ui.next_picture_frame(since + ms(650)), Some(since + ms(700)));
    ui.pointer_moved(20.0, 20.0);
    assert!(ui.scroll_by(0.0, 60.0));
    ui.layout();
    assert!(ui.next_picture_frame(since + ms(650)).is_none(), "scrolled away");
    ui.scroll_by(0.0, -60.0);
    ui.layout();
    let since = play(&mut ui, Some(2));
    assert_eq!(ui.next_picture_frame(since + ms(350)), Some(since + ms(400)));
    assert!(ui.next_picture_frame(since + ms(450)).is_none(), "the last frame stays");
    assert_eq!(ui.node(id).unwrap().picture_frame(since + ms(5000)), 1);
    ui.apply(Command::SetImage { id, picture: None });
    ui.layout();
    assert_eq!(ui.node(id).unwrap().rect.h, 0.0);
}

fn popup(ui: &mut Ui, anchor: u64, style: &[(&str, Value)], place: layrs_core::Place) -> u64 {
    let id = next_id();
    ui.apply(Command::Create { id, parent: Some(anchor), index: None, kind: Kind::Float, decl: decl(style), text: None, clickable: false });
    ui.apply(Command::SetPlace { id, place });
    id
}

#[test]
fn floats_follow_their_anchor_and_flip_when_there_is_no_room() {
    let mut ui = Ui::new();
    ui.resize(400.0, 300.0);
    let gap = create(&mut ui, ROOT, Kind::Box, decl(&[("h", 20.0.into()), ("shrink", 0.0.into())]), None, false);
    let anchor = create(&mut ui, ROOT, Kind::Box, decl(&[("w", 200.0.into()), ("h", 30.0.into()), ("shrink", 0.0.into())]), None, true);
    let float = popup(&mut ui, anchor, &[("h", 100.0.into())], layrs_core::Place { match_width: true, ..Default::default() });
    ui.layout();
    let r = ui.node(float).unwrap().rect;
    assert_eq!((r.x, r.y, r.w, r.h), (4.0, 54.0, 200.0, 100.0));
    ui.apply(Command::SetDecl { id: gap, decl: decl(&[("h", 230.0.into()), ("shrink", 0.0.into())]) });
    ui.layout();
    assert_eq!(ui.node(float).unwrap().rect.y, 230.0 - 4.0 - 100.0);
    ui.apply(Command::SetDecl { id: float, decl: decl(&[("h", 900.0.into())]) });
    ui.layout();
    let r = ui.node(float).unwrap().rect;
    assert!(r.y >= 4.0 && r.y + r.h <= 226.0, "{r:?}");
    ui.apply(Command::Remove { id: anchor });
    assert!(ui.node(float).is_none(), "it goes away with its anchor");
}

#[test]
fn clicking_outside_a_float_or_escape_dismisses_it() {
    let mut ui = Ui::new();
    ui.resize(400.0, 300.0);
    let anchor = create(&mut ui, ROOT, Kind::Box, decl(&[("w", 100.0.into()), ("h", 30.0.into())]), None, true);
    let float = popup(&mut ui, anchor, &[("w", 80.0.into()), ("h", 60.0.into())], Default::default());
    let inside = create(&mut ui, float, Kind::Button, Decl::default(), Some("x"), true);
    ui.layout();
    assert_eq!(ui.focused(), Some(inside));
    let dismissed = |ui: &mut Ui| ui.take_events().contains(&Event::Dismiss(float));
    dismissed(&mut ui);
    for (at, closes) in [((10.0, 45.0), false), ((10.0, 10.0), false), ((300.0, 200.0), true)] {
        ui.pointer_moved(at.0, at.1);
        ui.pointer_down(false);
        ui.pointer_up();
        assert_eq!(dismissed(&mut ui), closes, "{at:?}");
    }
    ui.key_down(Key::Escape, NONE, &mut FakeClipboard::default());
    assert!(dismissed(&mut ui));
}

#[test]
fn shortcuts_parse_and_reject_unknown_keys() {
    use layrs_core::Shortcut;
    for name in ["Ctrl+K", "ctrl+shift+s", "F5", "Ctrl++", "Alt+Enter", "/", "Ctrl+Alt+Delete"] {
        assert!(Shortcut::parse(name).is_ok(), "{name}");
    }
    for name in ["Ctrl+Nope", "", "Hyper+K", "F25"] {
        assert!(Shortcut::parse(name).is_err(), "{name}");
    }
}
