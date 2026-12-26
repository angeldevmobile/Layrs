#[cfg(not(any(windows, target_os = "macos")))]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

#[cfg(not(any(windows, target_os = "macos")))]
pub use linux::{Native, pointer, repaint_under_menu};
#[cfg(target_os = "macos")]
pub use macos::{Native, pointer, repaint_under_menu};
#[cfg(windows)]
pub use windows::{Native, pointer, repaint_under_menu};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(any(windows, target_os = "macos"), allow(dead_code))]
pub enum Flow {
    Pass,
    Taken,
    Clicked(u64),
}
