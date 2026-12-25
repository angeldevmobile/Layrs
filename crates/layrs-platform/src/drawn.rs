use std::collections::HashSet;

use layrs_core::{Command, Event, Kind, NodeId, ROOT, Rect, Ui, next_id};
use layrs_style::Value;
use muda::accelerator::{Code, Modifiers};
use winit::keyboard::{Key, KeyCode, ModifiersState, NamedKey, PhysicalKey};

use crate::menus::accelerator;
use crate::native::Flow;
use crate::shell::decl;
use crate::{MenuEntry, MenuUpdate};

const MARGIN: f32 = 4.0;

struct Bar {
    node: NodeId,
    entries: Vec<MenuEntry>,
    labels: Vec<(NodeId, NodeId)>,
}

struct Popup {
    layer: NodeId,
    panel: NodeId,
    rows: Vec<NodeId>,
    entries: Vec<MenuEntry>,
    open: HashSet<NodeId>,
    at: (f32, f32),
    from: Option<NodeId>,
}

#[derive(Default)]
pub struct Drawn {
    bar: Option<Bar>,
    popup: Option<Popup>,
}

fn map(pairs: &[(&str, Value)]) -> Value {
    Value::Map(pairs.iter().map(|(k, v)| (k.to_string(), v.clone())).collect())
}

fn create(ui: &mut Ui, id: NodeId, parent: NodeId, kind: Kind, style: &[(&str, Value)], text: Option<String>, clickable: bool) {
    let index = (parent == ROOT && kind != Kind::Layer).then_some(0);
    ui.apply(Command::Create { id, parent: Some(parent), index, kind, decl: decl(style), text, clickable });
}

fn plain(label: &str) -> String {
    label.replace("&&", "\0").replace('&', "").replace('\0', "&")
}

fn mnemonic(label: &str) -> Option<char> {
    let label = label.replace("&&", "");
    label.split_once('&')?.1.chars().next().map(|c| c.to_ascii_lowercase())
}

fn find(entries: &[MenuEntry], id: NodeId) -> Option<&MenuEntry> {
    entries.iter().find_map(|e| match e {
        MenuEntry::Item { id: i, .. } if *i == id => Some(e),
        MenuEntry::Submenu { id: i, .. } if *i == id => Some(e),
        MenuEntry::Submenu { items, .. } => find(items, id),
        _ => None,
    })
}

fn patch(entries: &mut [MenuEntry], update: &MenuUpdate) -> bool {
    entries.iter_mut().any(|entry| match entry {
        MenuEntry::Item { id, label, enabled, checked, .. } if *id == update.id => {
            if let Some(new) = &update.label {
                label.clone_from(new);
            }
            *enabled = update.enabled.unwrap_or(*enabled);
            if checked.is_some() {
                *checked = update.checked.or(*checked);
            }
            true
        }
        MenuEntry::Submenu { id, label, enabled, .. } if *id == update.id => {
            if let Some(new) = &update.label {
                label.clone_from(new);
            }
            *enabled = update.enabled.unwrap_or(*enabled);
            true
        }
        MenuEntry::Submenu { items, .. } => patch(items, update),
        _ => false,
    })
}

fn shortcut(entries: &[MenuEntry], mods: Modifiers, code: Code) -> Option<NodeId> {
    entries.iter().find_map(|entry| match entry {
        MenuEntry::Item { id, key: Some(key), enabled: true, .. } => {
            accelerator(key).ok().filter(|a| a.matches(mods, code)).map(|_| *id)
        }
        MenuEntry::Submenu { enabled: true, items, .. } => shortcut(items, mods, code),
        _ => None,
    })
}

fn code_of(key: &Key, physical: PhysicalKey) -> Option<Code> {
    if let Key::Character(text) = key
        && let Some(c) = text.chars().next().filter(char::is_ascii_alphabetic)
    {
        return format!("Key{}", c.to_ascii_uppercase()).parse().ok();
    }
    match physical {
        PhysicalKey::Code(code) => format!("{code:?}").parse().ok(),
        PhysicalKey::Unidentified(_) => None,
    }
}

fn edits_text(code: PhysicalKey, key: &Key, mods: ModifiersState) -> bool {
    if mods.alt_key() || mods.super_key() {
        return false;
    }
    let PhysicalKey::Code(code) = code else { return true };
    if format!("{code:?}").strip_prefix('F').is_some_and(|n| n.parse::<u8>().is_ok()) {
        return false;
    }
    let moves = matches!(
        code,
        KeyCode::Backspace | KeyCode::Delete | KeyCode::Home | KeyCode::End | KeyCode::PageUp | KeyCode::PageDown
            | KeyCode::ArrowLeft | KeyCode::ArrowRight | KeyCode::ArrowUp | KeyCode::ArrowDown
    );
    let clipboard = matches!(key, Key::Character(c) if ["a", "c", "v", "x"].contains(&c.to_lowercase().as_str()));
    !mods.control_key() || moves || clipboard
}

impl Drawn {
    pub fn set_bar(&mut self, ui: &mut Ui, entries: Option<Vec<MenuEntry>>) {
        if self.popup.as_ref().is_some_and(|p| p.from.is_some()) {
            self.close(ui);
        }
        if let Some(bar) = self.bar.take() {
            ui.apply(Command::Remove { id: bar.node });
        }
        let Some(entries) = entries else { return };
        let node = next_id();
        let style = [
            ("direction", "row".into()),
            ("align", "center".into()),
            ("shrink", 0.0.into()),
            ("px", 4.0.into()),
            ("py", 3.0.into()),
            ("gap", 2.0.into()),
            ("bg", "surface".into()),
            ("border_b", "1 subtle".into()),
        ];
        create(ui, node, ROOT, Kind::Box, &style, None, false);
        let mut labels = Vec::new();
        for entry in &entries {
            let (MenuEntry::Item { id, label, enabled, .. } | MenuEntry::Submenu { id, label, enabled, .. }) = entry else {
                continue;
            };
            let style = [
                ("px", 10.0.into()),
                ("py", 4.0.into()),
                ("radius", 5.0.into()),
                ("hover", map(&[("bg", "subtle".into())])),
                ("active", map(&[("bg", "subtle".into())])),
                ("disabled", map(&[("opacity", 0.45.into())])),
            ];
            create(ui, *id, node, Kind::Box, &style, None, true);
            ui.apply(Command::SetFocusable { id: *id, focusable: false });
            let text = next_id();
            create(ui, text, *id, Kind::Text, &[("size", "sm".into())], Some(plain(label)), false);
            ui.apply(Command::SetDisabled { id: *id, disabled: !enabled });
            labels.push((*id, text));
        }
        self.bar = Some(Bar { node, entries, labels });
    }

    pub fn open(&mut self, ui: &mut Ui, entries: Vec<MenuEntry>) {
        self.show(ui, entries, ui.context_origin(), None);
    }

    fn show(&mut self, ui: &mut Ui, entries: Vec<MenuEntry>, at: (f32, f32), from: Option<NodeId>) {
        self.close(ui);
        if entries.is_empty() {
            return;
        }
        let (layer, panel) = (next_id(), next_id());
        create(ui, layer, ROOT, Kind::Layer, &[("align", "start".into())], None, false);
        let style = [
            ("bg", "surface".into()),
            ("border", "1 subtle".into()),
            ("radius", 8.0.into()),
            ("shadow", "lg".into()),
            ("p", 4.0.into()),
            ("min_w", 190.0.into()),
            ("max_w", "100%".into()),
            ("max_h", "100%".into()),
        ];
        create(ui, panel, layer, Kind::Scroll, &style, None, false);
        ui.apply(Command::SetArrows { id: panel, on: true });
        if let Some(id) = from {
            ui.apply(Command::SetActive { id, active: true });
        }
        self.popup = Some(Popup { layer, panel, rows: Vec::new(), entries, open: HashSet::new(), at, from });
        self.fill(ui);
    }

    pub fn close(&mut self, ui: &mut Ui) {
        let Some(popup) = self.popup.take() else { return };
        if let Some(id) = popup.from {
            ui.apply(Command::SetActive { id, active: false });
        }
        ui.apply(Command::Remove { id: popup.layer });
    }

    fn fill(&mut self, ui: &mut Ui) {
        let Some(popup) = self.popup.as_mut() else { return };
        let focused = ui.focused().filter(|id| popup.rows.contains(id));
        for id in std::mem::take(&mut popup.rows) {
            ui.apply(Command::Remove { id });
        }
        rows(ui, popup.panel, &popup.entries, &popup.open, 0, &mut popup.rows);
        let place = |ui: &mut Ui, x: f32, y: f32| {
            let style = [("align", "start".into()), ("pl", (x as f64).into()), ("pt", (y as f64).into())];
            ui.apply(Command::SetDecl { id: popup.layer, decl: decl(&style) });
            ui.layout();
        };
        place(ui, 0.0, 0.0);
        let rect = |id| ui.node(id).map(|n| n.rect).unwrap_or_default();
        let (window, panel) = (rect(ROOT), rect(popup.panel));
        let x = popup.at.0.min(window.w - panel.w - MARGIN).max(0.0);
        let y = popup.at.1.min(window.h - panel.h - MARGIN).max(0.0);
        place(ui, x.floor(), y.floor());
        if focused.is_some() {
            ui.focus(focused);
        }
    }

    fn open_bar(&mut self, ui: &mut Ui, id: NodeId) -> Flow {
        let Some(bar) = &self.bar else { return Flow::Pass };
        match find(&bar.entries, id) {
            Some(MenuEntry::Submenu { enabled: true, items, .. }) => {
                let items = items.clone();
                ui.layout();
                let Rect { x, y, h, .. } = ui.node(id).map(|n| n.rect).unwrap_or_default();
                self.show(ui, items, (x, y + h + 2.0), Some(id));
                Flow::Taken
            }
            Some(MenuEntry::Item { enabled: true, .. }) => Flow::Clicked(id),
            _ => Flow::Taken,
        }
    }

    fn menus(&self) -> Vec<NodeId> {
        let entries = self.bar.as_ref().map_or(&[][..], |b| &b.entries);
        entries.iter().filter_map(|e| match e {
            MenuEntry::Submenu { id, enabled: true, .. } => Some(*id),
            _ => None,
        }).collect()
    }

    pub fn intercept(&mut self, ui: &mut Ui, event: &Event) -> Flow {
        match event {
            Event::Dismiss(id) if self.popup.as_ref().is_some_and(|p| p.layer == *id) => {
                self.close(ui);
                Flow::Taken
            }
            Event::Click(id) => {
                if self.bar.as_ref().is_some_and(|b| b.labels.iter().any(|(top, _)| top == id)) {
                    return self.open_bar(ui, *id);
                }
                let Some(popup) = self.popup.as_mut() else { return Flow::Pass };
                match find(&popup.entries, *id) {
                    Some(MenuEntry::Submenu { .. }) => {
                        if !popup.open.remove(id) {
                            popup.open.insert(*id);
                        }
                        self.fill(ui);
                        Flow::Taken
                    }
                    Some(_) => {
                        self.close(ui);
                        Flow::Clicked(*id)
                    }
                    None => Flow::Pass,
                }
            }
            _ => Flow::Pass,
        }
    }

    pub fn pointer_moved(&mut self, ui: &mut Ui) {
        let (Some(from), Some((x, y))) = (self.popup.as_ref().and_then(|p| p.from), ui.pointer()) else { return };
        let over = self.menus().into_iter().find(|id| ui.node(*id).is_some_and(|n| n.rect.contains(x, y)));
        if let Some(id) = over.filter(|id| *id != from) {
            self.open_bar(ui, id);
        }
    }

    pub fn key(&mut self, ui: &mut Ui, key: &Key, physical: PhysicalKey, mods: ModifiersState) -> Flow {
        if let Some(popup) = &self.popup {
            let focused = ui.focused().unwrap_or(ROOT);
            let submenu = matches!(find(&popup.entries, focused), Some(MenuEntry::Submenu { .. }));
            let step = match key {
                Key::Named(NamedKey::ArrowRight) => 1,
                Key::Named(NamedKey::ArrowLeft) => -1,
                _ => return Flow::Pass,
            };
            if submenu && popup.open.contains(&focused) != (step == 1) {
                return self.intercept(ui, &Event::Click(focused));
            }
            let menus = self.menus();
            if let Some(at) = popup.from.and_then(|from| menus.iter().position(|id| *id == from)) {
                let next = (at as i32 + step).rem_euclid(menus.len() as i32);
                self.open_bar(ui, menus[next as usize]);
            }
            return Flow::Taken;
        }
        let Some(bar) = &self.bar else { return Flow::Pass };
        if ui.modal().is_some() || ui.composing() {
            return Flow::Pass;
        }
        if *key == Key::Named(NamedKey::F10) && mods.is_empty() {
            return self.menus().first().map_or(Flow::Pass, |id| self.open_bar_by_key(ui, *id));
        }
        if mods == ModifiersState::ALT
            && let Key::Character(text) = key
            && let Some(c) = text.chars().next().map(|c| c.to_ascii_lowercase())
        {
            let top = bar.entries.iter().find_map(|e| match e {
                MenuEntry::Item { id, label, .. } | MenuEntry::Submenu { id, label, .. } if mnemonic(label) == Some(c) => Some(*id),
                _ => None,
            });
            if let Some(id) = top {
                return self.open_bar_by_key(ui, id);
            }
        }
        let typing = ui.focused().and_then(|id| ui.node(id)).is_some_and(|n| n.kind == Kind::Input);
        if typing && edits_text(physical, key, mods) {
            return Flow::Pass;
        }
        let mut wanted = Modifiers::empty();
        for (on, m) in [
            (mods.control_key(), Modifiers::CONTROL),
            (mods.shift_key(), Modifiers::SHIFT),
            (mods.alt_key(), Modifiers::ALT),
            (mods.super_key(), Modifiers::META),
        ] {
            wanted.set(m, on);
        }
        code_of(key, physical).and_then(|code| shortcut(&bar.entries, wanted, code)).map_or(Flow::Pass, Flow::Clicked)
    }

    fn open_bar_by_key(&mut self, ui: &mut Ui, id: NodeId) -> Flow {
        ui.use_keyboard();
        self.open_bar(ui, id)
    }

    pub fn update(&mut self, ui: &mut Ui, update: &MenuUpdate) {
        if let Some(bar) = self.bar.as_mut() {
            patch(&mut bar.entries, update);
            if let Some((id, label)) = bar.labels.iter().find(|(id, _)| *id == update.id) {
                if let Some(text) = &update.label {
                    ui.apply(Command::SetText { id: *label, text: plain(text) });
                }
                if let Some(enabled) = update.enabled {
                    ui.apply(Command::SetDisabled { id: *id, disabled: !enabled });
                }
            }
        }
        if self.popup.as_mut().is_some_and(|p| patch(&mut p.entries, update)) {
            self.fill(ui);
        }
    }
}

fn rows(ui: &mut Ui, panel: NodeId, entries: &[MenuEntry], open: &HashSet<NodeId>, depth: usize, out: &mut Vec<NodeId>) {
    let marks = entries.iter().any(|e| matches!(e, MenuEntry::Item { checked: Some(_), .. }));
    for entry in entries {
        let (id, label, enabled) = match entry {
            MenuEntry::Separator => {
                let id = next_id();
                create(ui, id, panel, Kind::Box, &[("h", 1.0.into()), ("my", 4.0.into()), ("shrink", 0.0.into()), ("bg", "subtle".into())], None, false);
                out.push(id);
                continue;
            }
            MenuEntry::Item { id, label, enabled, .. } | MenuEntry::Submenu { id, label, enabled, .. } => (*id, label, *enabled),
        };
        let lit = map(&[("bg", "primary/15".into())]);
        let style = [
            ("direction", "row".into()),
            ("align", "center".into()),
            ("gap", 8.0.into()),
            ("shrink", 0.0.into()),
            ("h", 30.0.into()),
            ("pl", (10.0 + 16.0 * depth as f64).into()),
            ("pr", 10.0.into()),
            ("radius", 5.0.into()),
            ("hover", lit.clone()),
            ("focus_visible", lit),
            ("disabled", map(&[("opacity", 0.45.into())])),
        ];
        create(ui, id, panel, Kind::Box, &style, None, true);
        out.push(id);
        let mut add = |kind, style: &[(&str, Value)], text: String| create(ui, next_id(), id, kind, style, Some(text), false);
        if marks {
            let on = matches!(entry, MenuEntry::Item { checked: Some(true), .. });
            add(Kind::Icon, &[("size", 13.0.into()), ("opacity", if on { 1.0 } else { 0.0 }.into())], "check".into());
        }
        add(Kind::Text, &[("grow", 1.0.into()), ("size", "sm".into()), ("truncate", true.into())], plain(label));
        match entry {
            MenuEntry::Item { key: Some(key), .. } => {
                add(Kind::Text, &[("size", "xs".into()), ("color", "muted".into()), ("pl", 20.0.into())], key.clone());
            }
            MenuEntry::Submenu { .. } => {
                let icon = if open.contains(&id) { "chevron-down" } else { "chevron-right" };
                add(Kind::Icon, &[("size", 13.0.into()), ("color", "muted".into())], icon.into());
            }
            _ => {}
        }
        ui.apply(Command::SetDisabled { id, disabled: !enabled });
        if let MenuEntry::Submenu { items, .. } = entry
            && open.contains(&id)
        {
            rows(ui, panel, items, open, depth + 1, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct NoClipboard;
    impl layrs_core::Clipboard for NoClipboard {
        fn get(&mut self) -> Option<String> {
            None
        }
        fn set(&mut self, _: &str) {}
    }

    fn item(label: &str, key: Option<&str>) -> (u64, MenuEntry) {
        let id = next_id();
        (id, MenuEntry::Item { id, label: label.into(), key: key.map(str::to_string), enabled: true, checked: None })
    }

    fn sub(label: &str, items: Vec<MenuEntry>) -> (u64, MenuEntry) {
        let id = next_id();
        (id, MenuEntry::Submenu { id, label: label.into(), enabled: true, items })
    }

    fn screen() -> Ui {
        let mut ui = Ui::new();
        ui.resize(400.0, 300.0);
        ui
    }

    fn click(ui: &mut Ui, drawn: &mut Drawn, id: u64) -> Vec<Flow> {
        ui.layout();
        let r = ui.node(id).unwrap().rect;
        ui.pointer_moved(r.x + r.w / 2.0, r.y + r.h / 2.0);
        drawn.pointer_moved(ui);
        ui.pointer_down(false);
        ui.pointer_up();
        flows(ui, drawn)
    }

    fn flows(ui: &mut Ui, drawn: &mut Drawn) -> Vec<Flow> {
        ui.take_events().iter().map(|e| drawn.intercept(ui, e)).filter(|f| *f != Flow::Pass).collect()
    }

    #[test]
    fn a_popup_stays_inside_the_window_and_gives_the_focus_back() {
        let (mut ui, mut drawn) = (screen(), Drawn::default());
        let input = next_id();
        create(&mut ui, input, ROOT, Kind::Input, &[], Some("hola".into()), false);
        ui.layout();
        ui.focus(Some(input));
        let (a, first) = item("Uno", None);
        let (b, second) = item("Dos", Some("Ctrl+D"));
        let (s, more) = sub("Más", vec![second]);
        drawn.show(&mut ui, vec![first, MenuEntry::Separator, more], (390.0, 290.0), None);
        let panel = drawn.popup.as_ref().unwrap().panel;
        let r = ui.node(panel).unwrap().rect;
        assert!(r.w >= 190.0 && r.x + r.w <= 400.0 && r.y + r.h <= 300.0 && r.h > 60.0, "{r:?}");
        assert_eq!(ui.focused(), Some(a));
        assert_eq!(click(&mut ui, &mut drawn, s), vec![Flow::Taken]);
        assert!(ui.node(b).is_some() && ui.node(panel).unwrap().rect.h > r.h);
        assert_eq!(click(&mut ui, &mut drawn, b), vec![Flow::Clicked(b)]);
        assert!(ui.node(a).is_none() && ui.focused() == Some(input));
    }

    #[test]
    fn long_menus_scroll_instead_of_leaving_the_window() {
        let (mut ui, mut drawn) = (screen(), Drawn::default());
        let entries = (0..40).map(|i| item(&i.to_string(), None).1).collect();
        drawn.show(&mut ui, entries, (10.0, 200.0), None);
        let node = ui.node(drawn.popup.as_ref().unwrap().panel).unwrap();
        assert!(node.rect.h <= 300.0 && node.scroller.unwrap().max(1) > 500.0);
    }

    #[test]
    fn the_bar_opens_by_click_hover_and_keyboard() {
        let (mut ui, mut drawn) = (screen(), Drawn::default());
        let body = next_id();
        create(&mut ui, body, ROOT, Kind::Box, &[("fill", true.into())], None, false);
        let (open, one) = item("&Abrir", Some("Ctrl+O"));
        let (_, two) = item("Copiar", Some("F9"));
        let ((file, a), (edit, b)) = (sub("&Archivo", vec![one]), sub("&Editar", vec![two]));
        drawn.set_bar(&mut ui, Some(vec![a, b]));
        ui.layout();
        let bar = ui.node(drawn.bar.as_ref().unwrap().node).unwrap().rect;
        assert!(bar.y == 0.0 && bar.w == 400.0 && ui.node(body).unwrap().rect.y == bar.h);
        assert_eq!(click(&mut ui, &mut drawn, file), vec![Flow::Taken]);
        assert!(ui.node(open).is_some());
        let r = ui.node(edit).unwrap().rect;
        ui.pointer_moved(r.x + 3.0, r.y + 3.0);
        drawn.pointer_moved(&mut ui);
        assert_eq!(drawn.popup.as_ref().unwrap().from, Some(edit));
        let named = |k, c| (Key::Named(k), PhysicalKey::Code(c));
        let (left, code) = named(NamedKey::ArrowLeft, KeyCode::ArrowLeft);
        assert_eq!(drawn.key(&mut ui, &left, code, ModifiersState::empty()), Flow::Taken);
        assert_eq!(drawn.popup.as_ref().unwrap().from, Some(file));
        assert!(ui.key_down(layrs_core::Key::Escape, Default::default(), &mut NoClipboard));
        assert_eq!(flows(&mut ui, &mut drawn), vec![Flow::Taken]);
        assert!(drawn.popup.is_none() && ui.modal().is_none());
        let typed = |c: &str| Key::Character(c.into());
        let mut press = |k: &Key, c, m| {
            let flow = drawn.key(&mut ui, k, PhysicalKey::Code(c), m);
            (flow, drawn.popup.as_ref().and_then(|p| p.from))
        };
        assert_eq!(press(&typed("o"), KeyCode::KeyO, ModifiersState::CONTROL), (Flow::Clicked(open), None));
        assert_eq!(press(&typed("o"), KeyCode::KeyO, ModifiersState::empty()), (Flow::Pass, None));
        assert_eq!(press(&typed("e"), KeyCode::KeyE, ModifiersState::ALT), (Flow::Taken, Some(edit)));
    }

    #[test]
    fn shortcuts_leave_text_editing_alone() {
        let (mut ui, mut drawn) = (screen(), Drawn::default());
        let input = next_id();
        create(&mut ui, input, ROOT, Kind::Input, &[], None, false);
        ui.layout();
        ui.focus(Some(input));
        let (_, copy) = item("Copiar fila", Some("Ctrl+C"));
        let (del, delete) = item("Borrar", Some("Delete"));
        let (save, s) = item("Guardar", Some("Ctrl+S"));
        drawn.set_bar(&mut ui, Some(vec![sub("Editar", vec![copy, delete, s]).1]));
        let c = |c: &str| Key::Character(c.into());
        let mut press = |k: Key, p, m| drawn.key(&mut ui, &k, PhysicalKey::Code(p), m);
        assert_eq!(press(c("c"), KeyCode::KeyC, ModifiersState::CONTROL), Flow::Pass);
        assert_eq!(press(Key::Named(NamedKey::Delete), KeyCode::Delete, ModifiersState::empty()), Flow::Pass);
        assert_eq!(press(c("s"), KeyCode::KeyS, ModifiersState::CONTROL), Flow::Clicked(save));
        ui.focus(None);
        let delete = Key::Named(NamedKey::Delete);
        assert_eq!(drawn.key(&mut ui, &delete, PhysicalKey::Code(KeyCode::Delete), ModifiersState::empty()), Flow::Clicked(del));
    }

    #[test]
    fn updates_reach_the_open_menu() {
        let (mut ui, mut drawn) = (screen(), Drawn::default());
        let (id, entry) = item("Vaciar", None);
        let (top, menu) = sub("&Archivo", vec![entry]);
        drawn.set_bar(&mut ui, Some(vec![menu]));
        click(&mut ui, &mut drawn, top);
        drawn.update(&mut ui, &MenuUpdate { id, enabled: Some(false), ..Default::default() });
        assert!(ui.node(id).unwrap().state.disabled);
        assert_eq!((plain("&Ver && oír"), mnemonic("Sa&lir"), mnemonic("a && b")), ("Ver & oír".into(), Some('l'), None));
    }
}
