use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use layrs_core::{Kind, Ui};
use muda::accelerator::Accelerator;
use muda::{CheckMenuItem, ContextMenu, IsMenuItem, Menu, MenuEvent, MenuItem, MenuTheme, PredefinedMenuItem, Submenu};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{RDW_INTERNALPAINT, RDW_UPDATENOW, RedrawWindow};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_F1, VK_F24, VK_MENU};
use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, KillTimer, MSG, PostMessageW, SetTimer, TranslateAcceleratorW, WM_APP, WM_ENTERMENULOOP,
    WM_EXITMENULOOP, WM_KEYDOWN, WM_MENUCHAR, WM_SYSKEYDOWN, WM_TIMER,
};
use winit::dpi::LogicalPosition;
use winit::event_loop::{EventLoopBuilder, EventLoopProxy};
use winit::platform::windows::EventLoopBuilderExtWindows;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

use crate::{Image, MenuEntry, Shell, Wake};

const OPEN_POPUP: u32 = WM_APP + 0x4c;
const SUBCLASS: usize = 0x4c59;
const TIMER: usize = 0x4c59;
const FRAME_MS: u32 = 15;

thread_local! {
    static POPUP: RefCell<Option<(Menu, LogicalPosition<f32>)>> = const { RefCell::new(None) };
    static REPAINT: Cell<bool> = const { Cell::new(false) };
    static PROXY: RefCell<Option<EventLoopProxy<Wake>>> = const { RefCell::new(None) };
}

fn accelerator(key: &str) -> Result<Accelerator, String> {
    key.parse().map_err(|_| format!("atajo desconocido {key:?}: usa algo como \"Ctrl+O\", \"Ctrl+Shift+S\" o \"F5\""))
}

pub fn repaint_under_menu() {
    REPAINT.set(true);
}

pub fn check_key(key: &str) -> Result<(), String> {
    accelerator(key).map(|_| ())
}

enum Item {
    Normal(MenuItem),
    Check(CheckMenuItem, Cell<bool>),
    Sub(Submenu),
}

struct Built {
    menu: Menu,
    items: HashMap<u64, Item>,
}

fn build(entries: &[MenuEntry]) -> Result<Built, String> {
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

#[derive(Default)]
struct Shared {
    hwnd: Cell<isize>,
    bar: RefCell<Option<Built>>,
    typing: Cell<bool>,
    modal: Cell<bool>,
}

fn edits_text(vk: u16, ctrl: bool, alt: bool) -> bool {
    const BACKSPACE: u16 = 0x08;
    const PAGE_UP_TO_DOWN: std::ops::RangeInclusive<u16> = 0x21..=0x28;
    const DELETE: u16 = 0x2e;
    if alt || (VK_F1..=VK_F24).contains(&vk) {
        return false;
    }
    !ctrl || vk == BACKSPACE || vk == DELETE || PAGE_UP_TO_DOWN.contains(&vk) || matches!(vk as u8, b'A' | b'C' | b'V' | b'X')
}

impl Shared {
    fn translate(&self, msg: &MSG) -> bool {
        if !matches!(msg.message, WM_KEYDOWN | WM_SYSKEYDOWN) || msg.hwnd as isize != self.hwnd.get() || self.modal.get() {
            return false;
        }
        let down = |vk: u16| unsafe { GetKeyState(vk as i32) } < 0;
        if self.typing.get() && edits_text(msg.wParam as u16, down(VK_CONTROL), down(VK_MENU)) {
            return false;
        }
        let table = self.bar.borrow().as_ref().map_or(0, |b| b.menu.haccel());
        table != 0 && unsafe { TranslateAcceleratorW(msg.hwnd, table as _, msg) } != 0
    }
}

#[derive(Default)]
pub struct Native {
    shared: Rc<Shared>,
    tray: Option<(TrayIcon, bool)>,
    tray_menu: Option<Built>,
    dark: Option<bool>,
    used: bool,
}

impl Native {
    pub fn hook(&self, builder: &mut EventLoopBuilder<Wake>) {
        let shared = self.shared.clone();
        builder.with_msg_hook(move |msg| shared.translate(unsafe { &*(msg as *const MSG) }));
    }

    pub fn attach(&mut self, window: &Arc<Window>, proxy: EventLoopProxy<Wake>) {
        let Ok(RawWindowHandle::Win32(handle)) = window.window_handle().map(|h| h.as_raw()) else { return };
        self.shared.hwnd.set(handle.hwnd.get());
        unsafe { SetWindowSubclass(handle.hwnd.get() as HWND, Some(window_proc), SUBCLASS, 0) };
        PROXY.set(Some(proxy.clone()));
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

    pub fn sync(&mut self, ui: &Ui) {
        self.shared.typing.set(ui.focused().and_then(|id| ui.node(id)).is_some_and(|n| n.kind == Kind::Input));
        self.shared.modal.set(ui.modal().is_some());
        if self.used && self.dark != Some(ui.is_dark()) {
            self.dark = Some(ui.is_dark());
            set_menu_theme(ui.is_dark());
            self.theme_bar();
        }
    }

    fn theme_bar(&self) {
        if let Some(bar) = self.shared.bar.borrow().as_ref() {
            let theme = if self.dark == Some(true) { MenuTheme::Dark } else { MenuTheme::Light };
            let _ = unsafe { bar.menu.set_theme_for_hwnd(self.shared.hwnd.get(), theme) };
        }
    }

    pub fn clicked(&self, id: u64) {
        let restore = |built: Option<&Built>| {
            if let Some(Item::Check(item, on)) = built.and_then(|b| b.items.get(&id)) {
                item.set_checked(on.get());
            }
        };
        restore(self.shared.bar.borrow().as_ref());
        restore(self.tray_menu.as_ref());
    }

    pub fn close_to_tray(&self) -> bool {
        self.tray.as_ref().is_some_and(|(_, close)| *close)
    }

    fn set_bar(&mut self, bar: Option<Built>) -> Result<(), String> {
        let hwnd = self.shared.hwnd.get();
        if let Some(old) = self.shared.bar.take() {
            let _ = unsafe { old.menu.remove_for_hwnd(hwnd) };
        }
        if let Some(bar) = bar {
            unsafe { bar.menu.init_for_hwnd(hwnd) }.map_err(|e| format!("no se pudo mostrar el menú: {e}"))?;
            self.shared.bar.replace(Some(bar));
            self.theme_bar();
        }
        Ok(())
    }

    pub fn apply(&mut self, command: Shell, ui: &Ui) -> Result<(), String> {
        self.used = true;
        self.sync(ui);
        let tray_error = |e: tray_icon::Error| format!("no se pudo actualizar la bandeja: {e}");
        match command {
            Shell::MenuBar(entries) => {
                let bar = entries.map(|e| build(&e)).transpose()?;
                self.set_bar(bar)?;
            }
            Shell::Popup(entries) => {
                let (x, y) = ui.context_origin();
                POPUP.set(Some((build(&entries)?.menu, LogicalPosition::new(x, y))));
                unsafe { PostMessageW(self.shared.hwnd.get() as HWND, OPEN_POPUP, 0, 0) };
            }
            Shell::Update(update) => {
                let bar = self.shared.bar.borrow();
                let built = [bar.as_ref(), self.tray_menu.as_ref()].into_iter().flatten();
                let Some(item) = built.filter_map(|b| b.items.get(&update.id)).next() else { return Ok(()) };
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
                if bar.as_ref().is_some_and(|b| b.items.contains_key(&update.id)) {
                    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::DrawMenuBar(self.shared.hwnd.get() as HWND) };
                }
            }
            Shell::Tray { id, image, tooltip, close_to_tray } => {
                self.tray = None;
                self.tray_menu = None;
                let tray = TrayIconBuilder::new()
                    .with_id(id.to_string())
                    .with_icon(icon(image)?)
                    .with_tooltip(tooltip)
                    .with_menu_on_left_click(false)
                    .build()
                    .map_err(|e| format!("no se pudo crear el icono de la bandeja: {e}"))?;
                self.tray = Some((tray, close_to_tray));
            }
            Shell::TrayImage(image) => {
                if let Some((tray, _)) = &self.tray {
                    tray.set_icon(Some(icon(image)?)).map_err(tray_error)?;
                }
            }
            Shell::TrayTooltip(text) => {
                if let Some((tray, _)) = &self.tray {
                    tray.set_tooltip(Some(text)).map_err(tray_error)?;
                }
            }
            Shell::TrayMenu(entries) => {
                if let Some((tray, _)) = &self.tray {
                    let built = build(&entries)?;
                    tray.set_menu((!entries.is_empty()).then(|| Box::new(built.menu.clone()) as Box<dyn ContextMenu>));
                    self.tray_menu = Some(built);
                }
            }
            Shell::RemoveTray => {
                self.tray = None;
                self.tray_menu = None;
            }
            Shell::Show | Shell::Hide | Shell::Quit => {}
        }
        Ok(())
    }

    pub fn close(&mut self) {
        self.tray = None;
        self.tray_menu = None;
        let _ = self.set_bar(None);
        POPUP.set(None);
        PROXY.set(None);
        MenuEvent::set_event_handler(None);
        TrayIconEvent::set_event_handler(None::<fn(TrayIconEvent)>);
        unsafe { RemoveWindowSubclass(self.shared.hwnd.get() as HWND, Some(window_proc), SUBCLASS) };
        self.shared.hwnd.set(0);
    }
}

fn icon(image: Image) -> Result<tray_icon::Icon, String> {
    tray_icon::Icon::from_rgba(image.rgba, image.width, image.height).map_err(|e| format!("icono de bandeja inválido: {e}"))
}

fn set_menu_theme(dark: bool) {
    const SET_PREFERRED_APP_MODE: usize = 135;
    const FLUSH_MENU_THEMES: usize = 136;
    const FORCE_DARK: i32 = 2;
    const FORCE_LIGHT: i32 = 3;
    let name: Vec<u16> = "uxtheme.dll\0".encode_utf16().collect();
    unsafe {
        let library = LoadLibraryW(name.as_ptr());
        if library.is_null() {
            return;
        }
        if let (Some(set), Some(flush)) =
            (GetProcAddress(library, SET_PREFERRED_APP_MODE as _), GetProcAddress(library, FLUSH_MENU_THEMES as _))
        {
            let set: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(set);
            let flush: unsafe extern "system" fn() = std::mem::transmute(flush);
            set(if dark { FORCE_DARK } else { FORCE_LIGHT });
            flush();
        }
    }
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
    unsafe {
        match msg {
            OPEN_POPUP => {
                if let Some((menu, at)) = POPUP.take() {
                    menu.show_context_menu_for_hwnd(hwnd as isize, Some(at.into()));
                }
                return 0;
            }
            WM_MENUCHAR => return DefWindowProcW(hwnd, msg, w, l),
            WM_ENTERMENULOOP => {
                SetTimer(hwnd, TIMER, FRAME_MS, None);
            }
            WM_EXITMENULOOP => {
                KillTimer(hwnd, TIMER);
            }
            WM_TIMER if w == TIMER => {
                if REPAINT.replace(false) {
                    RedrawWindow(hwnd, std::ptr::null(), std::ptr::null_mut(), RDW_INTERNALPAINT | RDW_UPDATENOW);
                }
                PROXY.with_borrow(|p| p.as_ref().map(|p| p.send_event(Wake::Frame)));
                return 0;
            }
            _ => {}
        }
        DefSubclassProc(hwnd, msg, w, l)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_parse_and_leave_text_editing_alone() {
        for key in ["Ctrl+O", "Ctrl+Shift+S", "F5", "Delete", "Alt+Enter", "Ctrl+,"] {
            assert!(check_key(key).is_ok(), "{key}");
        }
        assert!(check_key("Ctrl+Nada").unwrap_err().contains("Ctrl+Nada"));
        assert!(edits_text(0x2e, false, false), "Delete");
        assert!(edits_text(b'C' as u16, true, false) && edits_text(b'O' as u16, false, false));
        assert!(!edits_text(b'O' as u16, true, false) && !edits_text(VK_F1, false, false));
    }

    #[test]
    fn menus_keep_their_items_by_id() {
        let item = |id, checked| MenuEntry::Item { id, label: "x".into(), key: None, enabled: true, checked };
        let sub = MenuEntry::Submenu { id: 3, label: "más".into(), enabled: true, items: vec![item(4, None)] };
        let built = build(&[item(1, None), MenuEntry::Separator, item(2, Some(true)), sub]).unwrap();
        assert_eq!(built.menu.items().len(), 4);
        assert!(matches!(built.items[&2], Item::Check(..)) && matches!(built.items[&3], Item::Sub(_)) && built.items.contains_key(&4));
    }
}
