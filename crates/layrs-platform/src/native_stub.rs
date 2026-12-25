use std::sync::Arc;

use layrs_core::Ui;
use winit::event_loop::{EventLoopBuilder, EventLoopProxy};
use winit::window::Window;

use crate::{Shell, Wake};

pub fn check_key(_: &str) -> Result<(), String> {
    Ok(())
}

pub fn repaint_under_menu() {}

#[derive(Default)]
pub struct Native {
    warned: bool,
}

impl Native {
    pub fn hook(&self, _: &mut EventLoopBuilder<Wake>) {}

    pub fn attach(&mut self, _: &Arc<Window>, _: EventLoopProxy<Wake>) {}

    pub fn sync(&mut self, _: &Ui) {}

    pub fn clicked(&self, _: u64) {}

    pub fn close_to_tray(&self) -> bool {
        false
    }

    pub fn apply(&mut self, _: Shell, _: &Ui) -> Result<(), String> {
        if std::mem::replace(&mut self.warned, true) {
            return Ok(());
        }
        Err("los menús nativos y la bandeja solo están disponibles en Windows por ahora".into())
    }

    pub fn close(&mut self) {}
}
