use std::sync::Arc;

use layrs_core::{Event, Ui};
use winit::event::KeyEvent;
use winit::event_loop::{EventLoopBuilder, EventLoopProxy};
use winit::keyboard::ModifiersState;
use winit::window::Window;

use super::Flow;
use crate::drawn::Drawn;
use crate::menus::{self, Tray};
use crate::{Shell, Wake};

pub fn repaint_under_menu() {}

pub fn pointer(_: &Window) -> Option<(f64, f64)> {
    None
}

#[derive(Default)]
pub struct Native {
    drawn: Drawn,
    tray: Tray,
}

fn tray_host_running() -> bool {
    let ask = || -> zbus::Result<bool> {
        let bus = zbus::blocking::Connection::session()?;
        let name = "org.kde.StatusNotifierWatcher";
        let path = "/StatusNotifierWatcher";
        let watcher = zbus::blocking::Proxy::new(&bus, name, path, name)?;
        watcher.get_property("IsStatusNotifierHostRegistered")
    };
    ask().unwrap_or(false)
}

impl Native {
    pub fn hook(&self, _: &mut EventLoopBuilder<Wake>) {}

    pub fn attach(&mut self, _: &Arc<Window>, proxy: EventLoopProxy<Wake>, _: bool) {
        menus::listen(proxy);
    }

    pub fn sync(&mut self, _: &Ui) {}

    pub fn clicked(&self, id: u64) {
        if let Some(menu) = &self.tray.menu {
            menu.restore_check(id);
        }
    }

    pub fn close_to_tray(&self) -> bool {
        self.tray.close_to_tray() && tray_host_running()
    }

    pub fn intercept(&mut self, ui: &mut Ui, event: &Event) -> Flow {
        self.drawn.intercept(ui, event)
    }

    pub fn key(&mut self, ui: &mut Ui, event: &KeyEvent, modifiers: ModifiersState) -> Flow {
        self.drawn.key(ui, &event.logical_key, event.physical_key, modifiers)
    }

    pub fn pointer_moved(&mut self, ui: &mut Ui) {
        self.drawn.pointer_moved(ui);
    }

    pub fn dismiss(&mut self, ui: &mut Ui) {
        self.drawn.close(ui);
    }

    pub fn apply(&mut self, command: Shell, ui: &mut Ui) -> Result<(), String> {
        match command {
            Shell::MenuBar(entries) => self.drawn.set_bar(ui, entries),
            Shell::Popup(entries) => self.drawn.open(ui, entries),
            Shell::Update(update) => {
                self.drawn.update(ui, &update);
                if let Some(menu) = &self.tray.menu {
                    menu.update(&update);
                }
            }
            other => self.tray.apply(other)?,
        }
        Ok(())
    }

    pub fn detach(&mut self) {}

    pub fn close(&mut self) {
        self.tray.clear();
        menus::unlisten();
    }
}
