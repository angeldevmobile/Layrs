use winit::event_loop::EventLoopProxy;

use crate::Wake;

pub struct Notice {
    pub id: u64,
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    pub app: String,
    pub title: String,
    pub body: String,
}

pub fn show(notice: Notice, proxy: EventLoopProxy<Wake>) {
    std::thread::spawn(move || {
        if let Err(e) = system(notice, proxy) {
            eprintln!("layrs: no se pudo mostrar la notificación: {e}");
        }
    });
}

#[cfg(any(windows, test))]
fn app_id(app: &str) -> String {
    let name: String = app.chars().map(|c| if c.is_alphanumeric() { c } else { '.' }).take(100).collect();
    format!("Layrs.{name}")
}

#[cfg(windows)]
fn register(id: &str, app: &str) -> Result<(), String> {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegSetKeyValueW};
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (key, name, value) = (wide(&format!("Software\\Classes\\AppUserModelId\\{id}")), wide("DisplayName"), wide(app));
    let bytes = (value.len() * 2) as u32;
    let code = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_SZ, value.as_ptr().cast(), bytes) };
    if code == 0 { Ok(()) } else { Err(format!("no se pudo registrar la app (error {code})")) }
}

#[cfg(windows)]
fn system(notice: Notice, proxy: EventLoopProxy<Wake>) -> Result<(), String> {
    use tauri_winrt_notification::Toast;
    let id = app_id(&notice.app);
    register(&id, &notice.app)?;
    let mut toast = Toast::new(&id).title(&notice.title);
    if !notice.body.is_empty() {
        toast = toast.text1(&notice.body);
    }
    let clicked = notice.id;
    toast
        .on_activated(move |_| {
            let _ = proxy.send_event(Wake::Shell(clicked));
            Ok(())
        })
        .show()
        .map_err(|e| e.to_string())
}

#[cfg(target_os = "macos")]
fn system(notice: Notice, proxy: EventLoopProxy<Wake>) -> Result<(), String> {
    use mac_notification_sys::{Notification, NotificationResponse, set_application};
    static OWNER: std::sync::Once = std::sync::Once::new();
    OWNER.call_once(|| {
        let own = objc2_foundation::NSBundle::mainBundle().bundleIdentifier().map(|id| id.to_string());
        let _ = set_application(own.as_deref().unwrap_or("com.apple.Terminal"));
    });
    let response = Notification::new()
        .title(&notice.title)
        .message(&notice.body)
        .wait_for_click(true)
        .send()
        .map_err(|e| e.to_string())?;
    if matches!(response, NotificationResponse::Click) {
        let _ = proxy.send_event(Wake::Shell(notice.id));
    }
    Ok(())
}

#[cfg(not(any(windows, target_os = "macos")))]
fn system(notice: Notice, proxy: EventLoopProxy<Wake>) -> Result<(), String> {
    let open = if crate::spanish() { "Abrir" } else { "Open" };
    let handle = notify_rust::Notification::new()
        .appname(&notice.app)
        .summary(&notice.title)
        .body(&escape(&notice.body))
        .action("default", open)
        .show()
        .map_err(|e| e.to_string())?;
    handle.wait_for_action(|action| {
        if action == "default" {
            let _ = proxy.send_event(Wake::Shell(notice.id));
        }
    });
    Ok(())
}

#[cfg(any(test, not(any(windows, target_os = "macos"))))]
fn escape(body: &str) -> String {
    body.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_bodies_are_safe_for_the_system() {
        assert_eq!(app_id("Mis notas\\2"), "Layrs.Mis.notas.2");
        assert_eq!(escape("a < b & c"), "a &lt; b &amp; c");
    }
}
