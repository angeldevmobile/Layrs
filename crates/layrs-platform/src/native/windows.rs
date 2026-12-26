use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use layrs_core::{Event, Kind, Ui};
use muda::{ContextMenu, Menu, MenuTheme};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{RDW_INTERNALPAINT, RDW_UPDATENOW, RedrawWindow, ScreenToClient};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_F1, VK_F24, VK_MENU};
use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, DrawMenuBar, GetCursorPos, KillTimer, MSG, PostMessageW, SetTimer, TranslateAcceleratorW, WM_APP, WM_ENTERMENULOOP,
    WM_EXITMENULOOP, WM_KEYDOWN, WM_MENUCHAR, WM_SYSKEYDOWN, WM_TIMER,
};
use winit::dpi::LogicalPosition;
use winit::event::KeyEvent;
use winit::event_loop::{EventLoopBuilder, EventLoopProxy};
use winit::keyboard::ModifiersState;
use winit::platform::windows::EventLoopBuilderExtWindows;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

use super::Flow;
use crate::menus::{self, Built, Tray, build};
use crate::{Shell, Wake};

const OPEN_POPUP: u32 = WM_APP + 0x4c;
const SUBCLASS: usize = 0x4c59;
const TIMER: usize = 0x4c59;
const FRAME_MS: u32 = 15;

thread_local! {
    static POPUP: RefCell<Option<(Menu, LogicalPosition<f32>)>> = const { RefCell::new(None) };
    static REPAINT: Cell<bool> = const { Cell::new(false) };
    static PROXY: RefCell<Option<EventLoopProxy<Wake>>> = const { RefCell::new(None) };
}

pub fn pointer(window: &Window) -> Option<(f64, f64)> {
    let RawWindowHandle::Win32(handle) = window.window_handle().ok()?.as_raw() else { return None };
    let mut at = POINT { x: 0, y: 0 };
    let found = unsafe { GetCursorPos(&mut at) != 0 && ScreenToClient(handle.hwnd.get() as HWND, &mut at) != 0 };
    let scale = window.scale_factor();
    found.then(|| (at.x as f64 / scale, at.y as f64 / scale))
}

pub fn repaint_under_menu() {
    REPAINT.set(true);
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
    tray: Tray,
    dark: Option<bool>,
    used: bool,
}

impl Native {
    pub fn hook(&self, builder: &mut EventLoopBuilder<Wake>) {
        let shared = self.shared.clone();
        builder.with_msg_hook(move |msg| shared.translate(unsafe { &*(msg as *const MSG) }));
    }

    pub fn attach(&mut self, window: &Arc<Window>, proxy: EventLoopProxy<Wake>, _: bool) {
        let Ok(RawWindowHandle::Win32(handle)) = window.window_handle().map(|h| h.as_raw()) else { return };
        self.shared.hwnd.set(handle.hwnd.get());
        unsafe { SetWindowSubclass(handle.hwnd.get() as HWND, Some(window_proc), SUBCLASS, 0) };
        PROXY.set(Some(proxy.clone()));
        menus::listen(proxy);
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
        for built in [self.shared.bar.borrow().as_ref(), self.tray.menu.as_ref()].into_iter().flatten() {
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

    fn set_bar(&mut self, bar: Option<Built>) -> Result<(), String> {
        let hwnd = self.shared.hwnd.get();
        if let Some(old) = self.shared.bar.take() {
            let _ = unsafe { old.menu.remove_for_hwnd(hwnd) };
        }
        if let Some(bar) = bar {
            unsafe { bar.menu.init_for_hwnd(hwnd) }.map_err(|e| format!("could not show the menu: {e}"))?;
            self.shared.bar.replace(Some(bar));
            self.theme_bar();
        }
        Ok(())
    }

    pub fn apply(&mut self, command: Shell, ui: &mut Ui) -> Result<(), String> {
        self.used = true;
        self.sync(ui);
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
                if self.shared.bar.borrow().as_ref().is_some_and(|b| b.update(&update)) {
                    unsafe { DrawMenuBar(self.shared.hwnd.get() as HWND) };
                } else if let Some(menu) = &self.tray.menu {
                    menu.update(&update);
                }
            }
            other => self.tray.apply(other)?,
        }
        Ok(())
    }

    pub fn close(&mut self) {
        self.tray.clear();
        let _ = self.set_bar(None);
        POPUP.set(None);
        PROXY.set(None);
        menus::unlisten();
        self.detach();
    }

    pub fn detach(&mut self) {
        unsafe { RemoveWindowSubclass(self.shared.hwnd.get() as HWND, Some(window_proc), SUBCLASS) };
        self.shared.hwnd.set(0);
    }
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
    fn shortcuts_leave_text_editing_alone() {
        assert!(edits_text(0x2e, false, false), "Delete");
        assert!(edits_text(b'C' as u16, true, false) && edits_text(b'O' as u16, false, false));
        assert!(!edits_text(b'O' as u16, true, false) && !edits_text(VK_F1, false, false));
    }
}
