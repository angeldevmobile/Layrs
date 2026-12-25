use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Arc;

use muda::accelerator::Accelerator;
use muda::{CheckMenuItem, ContextMenu, IsMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use winit::event_loop::EventLoopProxy;

use crate::{Image, MenuEntry, MenuUpdate, Shell, Wake};

pub fn accelerator(key: &str) -> Result<Accelerator, String> {
    let name = |part: &str| match part.trim().to_ascii_lowercase().as_str() {
        "ctrl" | "control" if cfg!(target_os = "macos") => "Cmd".to_string(),
        _ => part.to_string(),
    };
    key.split('+')
        .map(name)
        .collect::<Vec<_>>()
        .join("+")
        .parse()
        .map_err(|_| format!("atajo desconocido {key:?}: usa algo como \"Ctrl+O\", \"Ctrl+Shift+S\" o \"F5\""))
}

pub fn check_key(key: &str) -> Result<(), String> {
    accelerator(key).map(|_| ())
}

pub enum Item {
    Normal(MenuItem),
    Check(CheckMenuItem, Cell<bool>),
    Sub(Submenu),
}

pub struct Built {
    pub menu: Menu,
    pub items: HashMap<u64, Item>,
}

pub fn build(entries: &[MenuEntry]) -> Result<Built, String> {
    let menu = Menu::new();
    let mut items = HashMap::new();
    fill(entries, &mut items, &|item| menu.append(item))?;
    Ok(Built { menu, items })
}

fn fill(entries: &[MenuEntry], items: &mut HashMap<u64, Item>, append: &dyn Fn(&dyn IsMenuItem) -> muda::Result<()>) -> Result<(), String> {
    let add = |item: &dyn IsMenuItem| append(item).map_err(|e| format!("no se pudo crear el menú: {e}"));
    for entry in entries {
        match entry {
            MenuEntry::Separator => add(&PredefinedMenuItem::separator())?,
            MenuEntry::Item { id, label, key, enabled, checked } => {
                let key = key.as_deref().map(accelerator).transpose()?;
                let item = match checked {
                    Some(on) => {
                        let item = CheckMenuItem::with_id(id.to_string(), label, *enabled, *on, key);
                        add(&item)?;
                        Item::Check(item, Cell::new(*on))
                    }
                    None => {
                        let item = MenuItem::with_id(id.to_string(), label, *enabled, key);
                        add(&item)?;
                        Item::Normal(item)
                    }
                };
                items.insert(*id, item);
            }
            MenuEntry::Submenu { id, label, enabled, items: children } => {
                let sub = Submenu::with_id(id.to_string(), label, *enabled);
                fill(children, items, &|item| sub.append(item))?;
                add(&sub)?;
                items.insert(*id, Item::Sub(sub));
            }
        }
    }
    Ok(())
}

impl Built {
    pub fn update(&self, update: &MenuUpdate) -> bool {
        let Some(item) = self.items.get(&update.id) else { return false };
        if let Some(label) = &update.label {
            match item {
                Item::Normal(i) => i.set_text(label),
                Item::Check(i, _) => i.set_text(label),
                Item::Sub(i) => i.set_text(label),
            }
        }
        if let Some(on) = update.enabled {
            match item {
                Item::Normal(i) => i.set_enabled(on),
                Item::Check(i, _) => i.set_enabled(on),
                Item::Sub(i) => i.set_enabled(on),
            }
        }
        if let (Some(on), Item::Check(i, state)) = (update.checked, item) {
            state.set(on);
            i.set_checked(on);
        }
        true
    }

    pub fn restore_check(&self, id: u64) {
        if let Some(Item::Check(item, on)) = self.items.get(&id) {
            item.set_checked(on.get());
        }
    }
}

pub fn listen(proxy: EventLoopProxy<Wake>) {
    let clicks = proxy.clone();
    MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
        if let Ok(id) = event.id.0.parse() {
            let _ = clicks.send_event(Wake::Shell(id));
        }
    })));
    TrayIconEvent::set_event_handler(Some(move |event| {
        if let TrayIconEvent::Click { id, button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event
            && let Ok(id) = id.0.parse()
        {
            let _ = proxy.send_event(Wake::Shell(id));
        }
    }));
}

pub fn unlisten() {
    MenuEvent::set_event_handler(None);
    TrayIconEvent::set_event_handler(None::<fn(TrayIconEvent)>);
}

#[derive(Default)]
pub struct Tray {
    icon: Option<(TrayIcon, bool)>,
    pub menu: Option<Built>,
}

impl Tray {
    pub fn close_to_tray(&self) -> bool {
        self.icon.as_ref().is_some_and(|(_, close)| *close)
    }

    pub fn clear(&mut self) {
        self.icon = None;
        self.menu = None;
    }

    pub fn apply(&mut self, command: Shell) -> Result<(), String> {
        let failed = |e: tray_icon::Error| format!("no se pudo actualizar la bandeja: {e}");
        match (command, &self.icon) {
            (Shell::Tray { id, image, tooltip, close_to_tray }, _) => {
                self.clear();
                let tray = TrayIconBuilder::new()
                    .with_id(id.to_string())
                    .with_icon(icon(image)?)
                    .with_tooltip(tooltip)
                    .with_menu_on_left_click(cfg!(target_os = "macos"))
                    .build()
                    .map_err(|e| format!("no se pudo crear el icono de la bandeja: {e}"))?;
                self.icon = Some((tray, close_to_tray));
            }
            (Shell::TrayImage(image), Some((tray, _))) => tray.set_icon(Some(icon(image)?)).map_err(failed)?,
            (Shell::TrayTooltip(text), Some((tray, _))) => tray.set_tooltip(Some(text)).map_err(failed)?,
            (Shell::TrayMenu(entries), Some((tray, _))) => {
                let built = build(&entries)?;
                tray.set_menu((!entries.is_empty()).then(|| Box::new(built.menu.clone()) as Box<dyn ContextMenu>));
                self.menu = Some(built);
            }
            (Shell::RemoveTray, _) => self.clear(),
            _ => {}
        }
        Ok(())
    }
}

fn icon(image: Image) -> Result<tray_icon::Icon, String> {
    tray_icon::Icon::from_rgba(image.rgba, image.width, image.height).map_err(|e| format!("icono de bandeja inválido: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_parse() {
        for key in ["Ctrl+O", "Ctrl+Shift+S", "F5", "Delete", "Alt+Enter", "Ctrl+,"] {
            assert!(check_key(key).is_ok(), "{key}");
        }
        assert!(check_key("Ctrl+Nada").unwrap_err().contains("Ctrl+Nada"));
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn menus_keep_their_items_by_id() {
        let item = |id, checked| MenuEntry::Item { id, label: "x".into(), key: None, enabled: true, checked };
        let sub = MenuEntry::Submenu { id: 3, label: "más".into(), enabled: true, items: vec![item(4, None)] };
        let built = build(&[item(1, None), MenuEntry::Separator, item(2, Some(true)), sub]).unwrap();
        assert_eq!(built.menu.items().len(), 4);
        assert!(matches!(built.items[&2], Item::Check(..)) && matches!(built.items[&3], Item::Sub(_)) && built.items.contains_key(&4));
    }
}
