use layrs_core::{Rect, Ui};
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::event::Ime;
use winit::window::Window;

#[derive(Default)]
pub struct ImeState {
    allowed: bool,
    area: Option<(Rect, f64)>,
    composing: bool,
    cancelled: bool,
}

impl ImeState {
    pub fn event(&mut self, ui: &mut Ui, event: Ime) {
        match event {
            Ime::Enabled => {
                self.cancelled = false;
                self.area = None;
            }
            Ime::Preedit(text, cursor) if !self.cancelled => {
                ui.set_preedit(&text, cursor);
                self.composing = !text.is_empty();
            }
            Ime::Commit(text) if !self.cancelled => {
                ui.commit_text(&text);
                self.composing = false;
            }
            Ime::Disabled => {
                ui.set_preedit("", None);
                self.composing = false;
                self.cancelled = false;
            }
            _ => {}
        }
    }

    fn ended_by_ui(&mut self, ui: &Ui) -> bool {
        let ended = self.composing && !ui.composing();
        if ended {
            self.composing = false;
            self.cancelled = true;
        }
        ended
    }

    pub fn sync(&mut self, ui: &Ui, window: &Window) {
        if self.ended_by_ui(ui) {
            cancel(window);
        }
        let area = ui.ime_area().map(|r| (r, window.scale_factor()));
        if self.allowed != area.is_some() {
            self.allowed = area.is_some();
            self.area = None;
            window.set_ime_allowed(self.allowed);
        }
        if let Some((r, _)) = area.filter(|_| area != self.area) {
            window.set_ime_cursor_area(LogicalPosition::new(r.x, r.y), LogicalSize::new(r.w, r.h));
            self.area = area;
        }
    }
}

#[cfg(windows)]
fn cancel(window: &Window) {
    use windows_sys::Win32::UI::Input::Ime::{CPS_CANCEL, ImmGetContext, ImmNotifyIME, ImmReleaseContext, NI_COMPOSITIONSTR};
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let Ok(RawWindowHandle::Win32(handle)) = window.window_handle().map(|h| h.as_raw()) else { return };
    let hwnd = handle.hwnd.get() as _;
    unsafe {
        let context = ImmGetContext(hwnd);
        if !context.is_null() {
            ImmNotifyIME(context, NI_COMPOSITIONSTR, CPS_CANCEL, 0);
            ImmReleaseContext(hwnd, context);
        }
    }
}

#[cfg(not(windows))]
fn cancel(window: &Window) {
    window.set_ime_allowed(false);
    window.set_ime_allowed(true);
}

#[cfg(test)]
mod tests {
    use super::*;
    use layrs_core::{Command, Kind, ROOT, next_id};

    #[test]
    fn text_from_a_composition_ended_by_the_ui_is_not_inserted_twice() {
        let mut ui = Ui::new();
        let id = next_id();
        let (parent, text) = (Some(ROOT), Some(String::new()));
        ui.apply(Command::Create { id, parent, index: None, kind: Kind::Input, decl: Default::default(), text, clickable: false });
        ui.layout();
        ui.focus(Some(id));
        let mut ime = ImeState::default();
        ime.event(&mut ui, Ime::Enabled);
        ime.event(&mut ui, Ime::Preedit("に".into(), Some((3, 3))));
        assert!(!ime.ended_by_ui(&ui));
        ui.focus(None);
        ui.focus(Some(id));
        assert!(ime.ended_by_ui(&ui));
        ime.event(&mut ui, Ime::Commit("に".into()));
        assert_eq!(ui.node(id).unwrap().text.as_deref(), Some("に"));
        ime.event(&mut ui, Ime::Disabled);
        ime.event(&mut ui, Ime::Enabled);
        ime.event(&mut ui, Ime::Commit("x".into()));
        assert_eq!(ui.node(id).unwrap().text.as_deref(), Some("x"));
    }
}
