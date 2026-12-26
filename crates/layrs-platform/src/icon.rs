use winit::window::{Icon, Window};

use crate::Image;

fn fit(image: &Image, side: u32) -> Vec<u8> {
    let longest = image.width.max(image.height) as f32;
    let left = (longest - image.width as f32) / 2.0;
    let top = (longest - image.height as f32) / 2.0;
    let step = longest / side as f32;
    let spans = |at: u32, start: f32, len: u32| -> Vec<(usize, f32)> {
        let (from, to) = (at as f32 * step - start, (at + 1) as f32 * step - start);
        (from.floor().max(0.0) as u32..(to.ceil().max(0.0) as u32).min(len))
            .map(|i| (i as usize, (to.min(i as f32 + 1.0) - from.max(i as f32)).max(0.0)))
            .collect()
    };
    let columns: Vec<_> = (0..side).map(|x| spans(x, left, image.width)).collect();
    let mut out = Vec::with_capacity((side * side * 4) as usize);
    for y in 0..side {
        let rows = spans(y, top, image.height);
        for column in &columns {
            let mut sum = [0.0f32; 4];
            for (row, tall) in &rows {
                for (col, wide) in column {
                    let at = (row * image.width as usize + col) * 4;
                    let p = &image.rgba[at..at + 4];
                    let alpha = p[3] as f32 * tall * wide;
                    for c in 0..3 {
                        sum[c] += p[c] as f32 * alpha;
                    }
                    sum[3] += alpha;
                }
            }
            let channel = |c: usize| if sum[3] > 0.0 { (sum[c] / sum[3]).round() as u8 } else { 0 };
            out.extend([channel(0), channel(1), channel(2), (sum[3] / (step * step)).round().min(255.0) as u8]);
        }
    }
    out
}

fn sized(image: &Image, side: u32) -> Option<Icon> {
    Icon::from_rgba(fit(image, side), side, side).ok()
}

#[cfg(windows)]
pub fn set(window: &Window, image: Option<&Image>) {
    use winit::platform::windows::WindowExtWindows;

    let scale = window.scale_factor();
    let (small, big) = ((16.0 * scale).round() as u32, (32.0 * scale).round() as u32);
    match image {
        Some(image) => {
            window.set_window_icon(sized(image, small));
            window.set_taskbar_icon(sized(image, big));
        }
        None => from_program(window, small, big),
    }
}

#[cfg(windows)]
fn from_program(window: &Window, small: u32, big: u32) {
    use std::os::windows::ffi::OsStrExt;
    use std::sync::OnceLock;

    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{ICON_BIG, ICON_SMALL, PrivateExtractIconsW, SendMessageW, WM_SETICON};
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

    static ICONS: OnceLock<[isize; 2]> = OnceLock::new();

    let Ok(program) = std::env::current_exe() else { return };
    if program.file_stem().is_none_or(|name| name.to_string_lossy().to_lowercase().starts_with("python")) {
        return;
    }
    let icons = ICONS.get_or_init(|| {
        let mut path = [0u16; 260];
        let name: Vec<u16> = program.as_os_str().encode_wide().collect();
        if name.len() >= path.len() {
            return [0; 2];
        }
        path[..name.len()].copy_from_slice(&name);
        [small, big].map(|side| {
            let mut icon = std::ptr::null_mut();
            let found = unsafe { PrivateExtractIconsW(path.as_ptr(), 0, side as i32, side as i32, &mut icon, std::ptr::null_mut(), 1, 0) };
            if found == 1 { icon as isize } else { 0 }
        })
    });
    let Ok(RawWindowHandle::Win32(handle)) = window.window_handle().map(|h| h.as_raw()) else { return };
    for (kind, icon) in [ICON_SMALL, ICON_BIG].into_iter().zip(icons) {
        if *icon != 0 {
            unsafe { SendMessageW(handle.hwnd.get() as HWND, WM_SETICON, kind as usize, *icon) };
        }
    }
}

#[cfg(not(windows))]
pub fn set(window: &Window, image: Option<&Image>) {
    if let Some(image) = image {
        window.set_window_icon(sized(image, image.width.max(image.height).clamp(1, 128)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(width: u32, height: u32, pixel: impl Fn(u32, u32) -> [u8; 4]) -> Image {
        let rgba = (0..height).flat_map(|y| (0..width).map(move |x| (x, y))).flat_map(|(x, y)| pixel(x, y)).collect();
        Image { rgba, width, height }
    }

    #[test]
    fn icons_shrink_and_grow_without_changing_their_color() {
        for (from, to) in [(256, 20), (100, 16), (16, 40), (32, 32)] {
            let out = fit(&image(from, from, |_, _| [224, 16, 127, 255]), to);
            assert_eq!(out.len(), (to * to * 4) as usize);
            assert!(out.chunks(4).all(|p| p == [224, 16, 127, 255]), "{from} to {to}");
        }
    }

    #[test]
    fn transparent_pixels_do_not_darken_the_edges() {
        let out = fit(&image(4, 4, |x, _| if x == 0 { [255, 0, 0, 255] } else { [0, 0, 0, 0] }), 2);
        assert_eq!(out[..4], [255, 0, 0, 128]);
        assert_eq!(out[4..8], [0, 0, 0, 0]);
    }

    #[test]
    fn a_wide_picture_stays_centered() {
        let out = fit(&image(40, 20, |_, _| [9, 9, 9, 255]), 20);
        let alpha = |x: usize, y: usize| out[(y * 20 + x) * 4 + 3];
        assert_eq!((alpha(10, 0), alpha(10, 10), alpha(0, 10), alpha(10, 19)), (0, 255, 255, 0));
    }
}
