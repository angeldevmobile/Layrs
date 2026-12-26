use std::cell::RefCell;
use std::ffi::c_void;
use std::sync::Arc;

use layrs_core::{Event, Ui};
use muda::{ContextMenu, Menu, MenuItem, PredefinedMenuItem, Submenu};
use winit::dpi::LogicalPosition;
use winit::event::KeyEvent;
use winit::event_loop::{EventLoopBuilder, EventLoopProxy};
use winit::keyboard::ModifiersState;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

use super::Flow;
use crate::menus::{self, Built, Tray, accelerator, build};
use crate::{MenuEntry, QUIT, Shell, Wake, spanish};

struct Popup {
    menu: Menu,
    at: LogicalPosition<f32>,
    window: Arc<Window>,
}

thread_local! {
    static POPUP: RefCell<Option<Popup>> = const { RefCell::new(None) };
}

pub fn repaint_under_menu() {}

pub fn pointer(window: &Window) -> Option<(f64, f64)> {
    let RawWindowHandle::AppKit(handle) = window.window_handle().ok()?.as_raw() else { return None };
    let view: &objc2_app_kit::NSView = unsafe { handle.ns_view.cast().as_ref() };
    let at = view.convertPoint_fromView(view.window()?.mouseLocationOutsideOfEventStream(), None);
    Some((at.x, at.y))
}

fn open_popup() {
    let Some(popup) = POPUP.take() else { return };
    if let Ok(RawWindowHandle::AppKit(handle)) = popup.window.window_handle().map(|h| h.as_raw()) {
        let view = handle.ns_view.as_ptr() as *const c_void;
        unsafe { popup.menu.show_context_menu_for_nsview(view, Some(popup.at.into())) };
    }
}

fn app_menu(title: &str) -> Result<Submenu, String> {
    let es = spanish();
    let pick = |spanish: &str, english: &str| if es { spanish.to_string() } else { english.to_string() };
    let quit = MenuItem::with_id(QUIT.to_string(), format!("{} {title}", pick("Salir de", "Quit")), true, Some(accelerator("Cmd+Q")?));
    let hide = PredefinedMenuItem::hide(Some(&format!("{} {title}", pick("Ocultar", "Hide"))));
    let others = PredefinedMenuItem::hide_others(Some(&pick("Ocultar otros", "Hide Others")));
    let all = PredefinedMenuItem::show_all(Some(&pick("Mostrar todo", "Show All")));
    Submenu::with_items(title, true, &[&hide, &others, &all, &PredefinedMenuItem::separator(), &quit])
        .map_err(|e| format!("could not create the menu: {e}"))
}

#[derive(Default)]
pub struct Native {
    window: Option<Arc<Window>>,
    bar: Option<Built>,
    tray: Tray,
}

impl Native {
    pub fn hook(&self, _: &mut EventLoopBuilder<Wake>) {}

    pub fn attach(&mut self, window: &Arc<Window>, proxy: EventLoopProxy<Wake>, main: bool) {
        self.window = Some(window.clone());
        menus::listen(proxy);
        if main && let Err(e) = self.set_bar(&[]) {
            eprintln!("layrs: {e}");
        }
    }

    fn set_bar(&mut self, entries: &[MenuEntry]) -> Result<(), String> {
        let title = self.window.as_ref().map(|w| w.title()).unwrap_or_default();
        let bar = build(entries)?;
        bar.menu.prepend(&app_menu(&title)?).map_err(|e| format!("could not show the menu: {e}"))?;
        bar.menu.init_for_nsapp();
        self.bar = Some(bar);
        Ok(())
    }

    pub fn sync(&mut self, _: &Ui) {}

    pub fn clicked(&self, id: u64) {
        for built in [self.bar.as_ref(), self.tray.menu.as_ref()].into_iter().flatten() {
            built.restore_check(id);
        }
    }

    pub fn close_to_tray(&self) -> bool {
        self.tray.close_to_tray()
    }

    pub fn intercept(&mut self, _: &mut Ui, _: &Event) -> Flow {
        Flow::Pass
    }

    pub fn key(&mut self, _: &mut Ui, _: &KeyEvent, _: ModifiersState) -> Flow {
        Flow::Pass
    }

    pub fn pointer_moved(&mut self, _: &mut Ui) {}

    pub fn dismiss(&mut self, _: &mut Ui) {}

    pub fn apply(&mut self, command: Shell, ui: &mut Ui) -> Result<(), String> {
        match command {
            Shell::MenuBar(entries) => self.set_bar(&entries.unwrap_or_default())?,
            Shell::Popup(entries) => {
                let (x, y) = ui.context_origin();
                if let Some(window) = self.window.clone() {
                    POPUP.set(Some(Popup { menu: build(&entries)?.menu, at: LogicalPosition::new(x, y), window }));
                    dispatch2::DispatchQueue::main().exec_async(open_popup);
                }
            }
            Shell::Update(update) => {
                if !self.bar.as_ref().is_some_and(|b| b.update(&update))
                    && let Some(menu) = &self.tray.menu
                {
                    menu.update(&update);
                }
            }
            other => self.tray.apply(other)?,
        }
        Ok(())
    }

    pub fn detach(&mut self) {
        self.window = None;
    }

    pub fn close(&mut self) {
        self.tray.clear();
        self.bar = None;
        self.window = None;
        POPUP.set(None);
        menus::unlisten();
    }
}
