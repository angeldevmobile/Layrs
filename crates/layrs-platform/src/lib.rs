mod access;
mod dialogs;
#[cfg(not(any(target_os = "macos", all(windows, not(test)))))]
mod drawn;
mod ime;
mod menus;
mod native;
mod notify;
mod shell;

pub use dialogs::{FileDialog, FileRequest, file_dialog};
pub use menus::check_key;
pub use shell::{Image, MenuEntry, MenuUpdate, Shell};

use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use layrs_core::{Clipboard, Command, CursorShape, Event, Key, Mods, NodeId, ROOT, Ui, next_id};
use layrs_render::vello::util::{RenderContext, RenderSurface};
use layrs_render::vello::wgpu::{self, CurrentSurfaceTexture};
use layrs_render::CpuRenderer;
pub use layrs_render::{decode as decode_image, probe as probe_image};
use layrs_render::vello::{AaConfig, AaSupport, RenderParams, Renderer, RendererOptions, Scene};
use native::Flow;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{Key as WinitKey, ModifiersState, NamedKey};
use winit::window::{CursorIcon, Theme as WinitTheme, Window, WindowId};

#[derive(Debug)]
pub enum Outgoing {
    Event(Event),
    ImageError(u64, String),
    Closed,
}

#[derive(Clone, Debug)]
pub struct WindowConfig {
    pub title: String,
    pub width: f64,
    pub height: f64,
    pub reply_wait: std::time::Duration,
    pub render: Render,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Render {
    #[default]
    Auto,
    Cpu,
    Gpu,
}

pub(crate) const QUIT: u64 = u64::MAX;

pub fn spanish() -> bool {
    sys_locale::get_locale().is_some_and(|l| l.to_lowercase().starts_with("es"))
}

pub const CPU_MAX_PIXELS: u64 = 2560 * 1440;

impl Render {
    pub fn parse(name: &str) -> Option<Render> {
        match name {
            "auto" => Some(Render::Auto),
            "cpu" => Some(Render::Cpu),
            "gpu" => Some(Render::Gpu),
            _ => None,
        }
    }

    fn resolve(self, screen: Option<(u32, u32)>) -> Render {
        match self {
            Render::Auto => match screen {
                Some((w, h)) if w as u64 * h as u64 > CPU_MAX_PIXELS => Render::Gpu,
                _ => Render::Cpu,
            },
            chosen => chosen,
        }
    }
}

pub enum Wake {
    Inbox,
    Access(accesskit_winit::Event),
    Shell(u64),
    Frame,
}

impl From<accesskit_winit::Event> for Wake {
    fn from(event: accesskit_winit::Event) -> Self {
        Wake::Access(event)
    }
}

#[derive(Default)]
pub struct Inbox {
    queue: Mutex<Vec<Command>>,
    shell: Mutex<Vec<Shell>>,
    proxy: Mutex<Option<EventLoopProxy<Wake>>>,
}

impl Inbox {
    pub fn push(&self, batch: Vec<Command>) {
        self.queue.lock().unwrap().extend(batch);
        self.wake();
    }

    pub fn shell(&self, command: Shell) {
        self.shell.lock().unwrap().push(command);
        self.wake();
    }

    fn wake(&self) {
        if let Some(proxy) = self.proxy.lock().unwrap().as_ref() {
            let _ = proxy.send_event(Wake::Inbox);
        }
    }

    pub fn drain(&self) -> Vec<Command> {
        std::mem::take(&mut *self.queue.lock().unwrap())
    }
}

struct Gfx {
    window: Arc<Window>,
    access: accesskit_winit::Adapter,
    backend: Backend,
    shown: bool,
    fitted: bool,
}

enum Backend {
    Gpu(Box<GpuGfx>),
    Cpu(Box<CpuGfx>),
}

struct GpuGfx {
    context: RenderContext,
    surface: RenderSurface<'static>,
    renderer: Renderer,
    scene: Scene,
}

struct CpuGfx {
    surface: softbuffer::Surface<Arc<Window>, Arc<Window>>,
    renderer: CpuRenderer,
    frame: Duration,
    next: Instant,
}

fn gpu_backend(window: &Arc<Window>, width: u32, height: u32) -> Result<Backend, String> {
    let mut context = RenderContext::new();
    let surface = pollster::block_on(context.create_surface(window.clone(), width, height, wgpu::PresentMode::AutoVsync))
        .map_err(|e| format!("could not create the graphics surface: {e}"))?;
    let device = &context.devices[surface.dev_id].device;
    let renderer = Renderer::new(device, RendererOptions { antialiasing_support: AaSupport::area_only(), ..Default::default() })
        .map_err(|e| format!("could not start the renderer: {e}"))?;
    Ok(Backend::Gpu(Box::new(GpuGfx { context, surface, renderer, scene: Scene::new() })))
}

fn cpu_backend(window: &Arc<Window>, width: u32, height: u32) -> Result<Backend, String> {
    let context = softbuffer::Context::new(window.clone()).map_err(|e| format!("could not open the display: {e}"))?;
    let mut surface =
        softbuffer::Surface::new(&context, window.clone()).map_err(|e| format!("could not create the surface: {e}"))?;
    resize_buffer(&mut surface, width, height);
    let hz = window.current_monitor().and_then(|m| m.refresh_rate_millihertz()).filter(|&hz| hz >= 24_000).unwrap_or(60_000);
    Ok(Backend::Cpu(Box::new(CpuGfx {
        surface,
        renderer: CpuRenderer::new(width as u16, height as u16),
        frame: Duration::from_nanos(1_000_000_000_000 / hz as u64),
        next: Instant::now(),
    })))
}

fn resize_buffer(surface: &mut softbuffer::Surface<Arc<Window>, Arc<Window>>, width: u32, height: u32) {
    if let (Some(w), Some(h)) = (std::num::NonZeroU32::new(width), std::num::NonZeroU32::new(height)) {
        let _ = surface.resize(w, h);
    }
}

#[derive(Default)]
struct SystemClipboard {
    system: Option<arboard::Clipboard>,
    #[cfg(not(any(windows, target_os = "macos")))]
    wayland: Option<smithay_clipboard::Clipboard>,
}

impl SystemClipboard {
    fn handle(&mut self) -> Option<&mut arboard::Clipboard> {
        if self.system.is_none() {
            self.system = arboard::Clipboard::new().ok();
        }
        self.system.as_mut()
    }

    #[cfg(not(any(windows, target_os = "macos")))]
    fn attach(&mut self, window: &Window) {
        use winit::raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
        if self.wayland.is_none()
            && let Ok(RawDisplayHandle::Wayland(display)) = window.display_handle().map(|h| h.as_raw())
        {
            self.wayland = Some(unsafe { smithay_clipboard::Clipboard::new(display.display.as_ptr()) });
        }
    }

    #[cfg(any(windows, target_os = "macos"))]
    fn attach(&mut self, _: &Window) {}
}

impl Clipboard for SystemClipboard {
    fn get(&mut self) -> Option<String> {
        #[cfg(not(any(windows, target_os = "macos")))]
        if let Some(clipboard) = &self.wayland {
            return clipboard.load().ok();
        }
        self.handle()?.get_text().ok()
    }

    fn set(&mut self, text: &str) {
        #[cfg(not(any(windows, target_os = "macos")))]
        if let Some(clipboard) = &self.wayland {
            return clipboard.store(text);
        }
        if let Some(clipboard) = self.handle() {
            let _ = clipboard.set_text(text);
        }
    }
}

#[cfg(windows)]
fn system_timings() -> (Option<f32>, Option<f32>) {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetCaretBlinkTime;
    let blink = unsafe { GetCaretBlinkTime() };
    let double = unsafe { GetDoubleClickTime() };
    let blink = match blink {
        0 => None,
        u32::MAX => Some(0.0),
        ms => Some(ms as f32),
    };
    (blink, (double > 0).then_some(double as f32))
}

#[cfg(not(windows))]
fn system_timings() -> (Option<f32>, Option<f32>) {
    (None, None)
}

fn on_wayland(display: &impl winit::raw_window_handle::HasDisplayHandle) -> bool {
    use winit::raw_window_handle::RawDisplayHandle;
    matches!(display.display_handle().map(|h| h.as_raw()), Ok(RawDisplayHandle::Wayland(_)))
}

fn fit_to_screen(wanted: (f64, f64), screen: (f64, f64)) -> (f64, f64) {
    if screen.0 <= 0.0 || screen.1 <= 0.0 {
        return wanted;
    }
    (wanted.0.min((screen.0 * 0.95).floor()), wanted.1.min((screen.1 * 0.88).floor()))
}

fn mods(state: ModifiersState) -> Mods {
    if cfg!(target_os = "macos") {
        Mods {
            shift: state.shift_key(),
            command: state.super_key(),
            word: state.alt_key(),
            control: state.super_key(),
            alt: state.alt_key(),
        }
    } else {
        Mods {
            shift: state.shift_key(),
            command: state.control_key() && !state.alt_key(),
            word: state.control_key(),
            control: state.control_key(),
            alt: state.alt_key(),
        }
    }
}

fn key(event: &KeyEvent) -> Option<Key> {
    Some(match &event.logical_key {
        WinitKey::Named(named) => match named {
            NamedKey::ArrowLeft => Key::Left,
            NamedKey::ArrowRight => Key::Right,
            NamedKey::ArrowUp => Key::Up,
            NamedKey::ArrowDown => Key::Down,
            NamedKey::Home => Key::Home,
            NamedKey::End => Key::End,
            NamedKey::Backspace => Key::Backspace,
            NamedKey::Delete => Key::Delete,
            NamedKey::Enter => Key::Enter,
            NamedKey::Tab => Key::Tab,
            NamedKey::Escape => Key::Escape,
            NamedKey::Space => Key::Space,
            NamedKey::PageUp => Key::PageUp,
            NamedKey::PageDown => Key::PageDown,
            NamedKey::Insert => Key::Insert,
            other => Key::F(format!("{other:?}").strip_prefix('F')?.parse().ok()?),
        },
        WinitKey::Character(text) => Key::Char(text.chars().next()?),
        _ => return None,
    })
}

struct EditMenu {
    input: NodeId,
    range: std::ops::Range<usize>,
    keys: [(u64, char); 6],
}

struct App<'a> {
    config: WindowConfig,
    ui: Ui,
    modifiers: ModifiersState,
    clipboard: SystemClipboard,
    inbox: &'a Inbox,
    out: Sender<Outgoing>,
    gfx: Option<Gfx>,
    closed: bool,
    error: Option<String>,
    defer_until: Option<Instant>,
    proxy: EventLoopProxy<Wake>,
    ime: ime::ImeState,
    native: native::Native,
    edit_menu: Option<EditMenu>,
    cursor: Option<(f32, f32)>,
}

pub fn run(config: WindowConfig, inbox: &Inbox, out: Sender<Outgoing>) -> Result<(), String> {
    let native = native::Native::default();
    let mut builder = EventLoop::<Wake>::with_user_event();
    native.hook(&mut builder);
    let event_loop = builder.build().map_err(|e| e.to_string())?;
    *inbox.proxy.lock().unwrap() = Some(event_loop.create_proxy());
    let proxy = event_loop.create_proxy();
    let mut app = App {
        config,
        ui: Ui::new(),
        modifiers: ModifiersState::empty(),
        clipboard: SystemClipboard::default(),
        inbox,
        out,
        gfx: None,
        closed: false,
        error: None,
        defer_until: None,
        proxy,
        ime: Default::default(),
        native,
        edit_menu: None,
        cursor: None,
    };
    let result = event_loop.run_app(&mut app).map_err(|e| e.to_string());
    dialogs::set_parent(None);
    app.native.close();
    *inbox.proxy.lock().unwrap() = None;
    let _ = app.out.send(Outgoing::Closed);
    match app.error {
        Some(e) => Err(e),
        None => result,
    }
}

impl App<'_> {
    fn sync(&mut self) {
        for command in self.inbox.drain() {
            self.ui.apply(command);
        }
        self.send_events();
        if self.ui.needs_paint()
            && let Some(gfx) = &self.gfx
        {
            gfx.window.request_redraw();
        }
    }

    fn init(&mut self, event_loop: &ActiveEventLoop) -> Result<(), String> {
        let (width, height) = match event_loop.primary_monitor().or_else(|| event_loop.available_monitors().next()) {
            Some(monitor) => {
                // Wayland rounds the monitor scale up; the real one arrives in ScaleFactorChanged.
                let scale = if on_wayland(event_loop) { 1.0 } else { monitor.scale_factor() };
                let screen = monitor.size().to_logical::<f64>(scale);
                fit_to_screen((self.config.width, self.config.height), (screen.width, screen.height))
            }
            None => (self.config.width, self.config.height),
        };
        let attrs = Window::default_attributes()
            .with_title(self.config.title.clone())
            .with_inner_size(LogicalSize::new(width, height))
            .with_visible(false);
        let window = Arc::new(event_loop.create_window(attrs).map_err(|e| e.to_string())?);
        if let Some(monitor) = window.current_monitor() {
            let (screen, origin, outer) = (monitor.size(), monitor.position(), window.outer_size());
            let x = origin.x + (screen.width as i32 - outer.width as i32) / 2;
            let y = origin.y + ((screen.height as i32 - outer.height as i32) / 2).max(0);
            window.set_outer_position(winit::dpi::PhysicalPosition::new(x.max(origin.x), y));
        }
        let size = window.inner_size();
        let (width, height) = (size.width.clamp(1, 8192), size.height.clamp(1, 8192));
        let wanted = std::env::var("LAYRS_RENDER").ok().and_then(|v| Render::parse(&v)).unwrap_or(self.config.render);
        let screen = window.current_monitor().map(|m| (m.size().width, m.size().height));
        let backend = match wanted.resolve(screen) {
            Render::Gpu => match gpu_backend(&window, width, height) {
                Ok(backend) => backend,
                Err(_) if wanted == Render::Auto => cpu_backend(&window, width, height)?,
                Err(e) => return Err(e),
            },
            _ => cpu_backend(&window, width, height)?,
        };
        self.ui.set_system_dark(window.theme() == Some(WinitTheme::Dark));
        let (caret_blink, double_click) = system_timings();
        self.ui.apply(Command::SetSystemTimings { caret_blink, double_click });
        let logical = size.to_logical::<f32>(window.scale_factor());
        self.ui.resize(logical.width, logical.height);
        window.request_redraw();
        let access = accesskit_winit::Adapter::with_event_loop_proxy(event_loop, &window, self.proxy.clone());
        self.clipboard.attach(&window);
        dialogs::set_parent(Some(window.clone()));
        self.native.attach(&window, self.proxy.clone());
        self.gfx = Some(Gfx { window, access, backend, shown: false, fitted: false });
        Ok(())
    }

    fn first_paint(&mut self, event_loop: &ActiveEventLoop) {
        // On Wayland winit must draw the title bar first, or GNOME takes its height from the content.
        if !on_wayland(event_loop) {
            self.redraw();
        }
    }

    fn redraw(&mut self) {
        self.sync();
        let changed = self.ui.needs_paint();
        self.ui.layout();
        self.update_ime();
        self.native.sync(&self.ui);
        self.send_events();
        if changed {
            self.update_access();
        }
        if self.ui.awaiting_reply() && self.gfx.as_ref().is_some_and(|g| g.shown) {
            let wait = self.config.reply_wait;
            let until = *self.defer_until.get_or_insert_with(|| Instant::now() + wait);
            if Instant::now() < until {
                return;
            }
            self.ui.reply_received();
        }
        self.defer_until = None;
        let Some(gfx) = self.gfx.as_mut() else { return };
        let base = self.ui.node(ROOT).map(|n| n.style.bg).unwrap_or_default().with_alpha(1.0);
        let scale = gfx.window.scale_factor();
        match &mut gfx.backend {
            Backend::Gpu(g) => {
                let (width, height) = (g.surface.config.width, g.surface.config.height);
                if width == 0 || height == 0 {
                    return;
                }
                g.scene.reset();
                layrs_render::paint(&self.ui, &mut g.scene, scale);
                let handle = &g.context.devices[g.surface.dev_id];
                let params =
                    RenderParams { base_color: layrs_render::peniko_color(base), width, height, antialiasing_method: AaConfig::Area };
                if let Err(e) = g.renderer.render_to_texture(&handle.device, &handle.queue, &g.scene, &g.surface.target_view, &params) {
                    eprintln!("layrs: render error: {e}");
                    return;
                }
                if !gfx.shown {
                    gfx.window.set_visible(true);
                    gfx.shown = true;
                }
                let frame = match g.surface.surface.get_current_texture() {
                    CurrentSurfaceTexture::Success(frame) | CurrentSurfaceTexture::Suboptimal(frame) => frame,
                    CurrentSurfaceTexture::Outdated | CurrentSurfaceTexture::Lost => {
                        g.context.configure_surface(&g.surface);
                        gfx.window.request_redraw();
                        return;
                    }
                    _ => return,
                };
                let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
                let mut encoder = handle.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
                g.surface.blitter.copy(&handle.device, &mut encoder, &g.surface.target_view, &view);
                handle.queue.submit([encoder.finish()]);
                gfx.window.pre_present_notify();
                handle.queue.present(frame);
            }
            Backend::Cpu(c) => {
                let Ok(mut buffer) = c.surface.buffer_mut() else { return };
                let now = Instant::now();
                c.next = now + c.frame;
                let fresh = buffer.age() != 1;
                let rects = c.renderer.render(&self.ui, scale, layrs_render::peniko_color(base), &mut buffer, fresh, now);
                if !gfx.shown {
                    gfx.window.set_visible(true);
                    gfx.shown = true;
                }
                let damage: Vec<softbuffer::Rect> = rects
                    .iter()
                    .filter_map(|r| {
                        Some(softbuffer::Rect {
                            x: r.x0 as u32,
                            y: r.y0 as u32,
                            width: std::num::NonZeroU32::new(r.width() as u32)?,
                            height: std::num::NonZeroU32::new(r.height() as u32)?,
                        })
                    })
                    .collect();
                if cfg!(not(any(windows, target_os = "macos"))) {
                    gfx.window.pre_present_notify();
                    let _ = buffer.present();
                } else if !damage.is_empty() {
                    gfx.window.pre_present_notify();
                    let _ = buffer.present_with_damage(&damage);
                }
            }
        }
        self.ui.mark_painted();
    }

    fn update_access(&mut self) {
        let Some(gfx) = self.gfx.as_mut() else { return };
        let (ui, title, scale) = (&self.ui, &self.config.title, gfx.window.scale_factor());
        gfx.access.update_if_active(|| access::tree(ui, title, scale));
    }

    fn send_events(&mut self) {
        loop {
            let events = self.ui.take_events();
            if events.is_empty() {
                return;
            }
            for event in events {
                match (self.native.intercept(&mut self.ui, &event), event) {
                    (Flow::Clicked(id), _) => self.shell_click(id),
                    (Flow::Taken, _) => {}
                    (Flow::Pass, Event::EditMenu(id)) => self.open_edit_menu(id),
                    (Flow::Pass, event) => {
                        let _ = self.out.send(Outgoing::Event(event));
                    }
                }
            }
        }
    }

    fn open_edit_menu(&mut self, input: NodeId) {
        let Some((id, range)) = self.ui.selection().filter(|(id, _)| *id == input) else { return };
        let Some(node) = self.ui.node(id) else { return };
        let empty = node.text.as_deref().unwrap_or("").is_empty();
        let copies = !range.is_empty() && node.edit.as_ref().is_some_and(|e| e.mask.is_none());
        let pastes = !cfg!(any(windows, target_os = "macos")) || self.clipboard.get().is_some_and(|t| !t.is_empty());
        let labels =
            if spanish() { ["Deshacer", "Rehacer", "Cortar", "Copiar", "Pegar", "Seleccionar todo"] }
            else { ["Undo", "Redo", "Cut", "Copy", "Paste", "Select All"] };
        let keys = ['z', 'y', 'x', 'c', 'v', 'a'].map(|key| (next_id(), key));
        let mut entries: Vec<MenuEntry> = std::iter::zip(keys, labels)
            .zip([self.ui.can_undo(id, false), self.ui.can_undo(id, true), copies, copies, pastes, !empty])
            .map(|(((id, _), label), enabled)| MenuEntry::Item { id, label: label.into(), key: None, enabled, checked: None })
            .collect();
        entries.insert(5, MenuEntry::Separator);
        entries.insert(2, MenuEntry::Separator);
        self.edit_menu = Some(EditMenu { input, range, keys });
        if let Err(e) = self.native.apply(Shell::Popup(entries), &mut self.ui) {
            eprintln!("layrs: {e}");
        }
    }

    fn shell_click(&mut self, id: u64) {
        if id == QUIT {
            self.inbox.shell(Shell::Quit);
            return;
        }
        let edit = self.edit_menu.as_ref().and_then(|m| Some((m.input, m.range.clone(), m.keys.iter().find(|k| k.0 == id)?.1)));
        if let Some((input, range, key)) = edit {
            self.edit_menu = None;
            self.ui.select(input, range);
            if self.ui.focused() == Some(input) {
                self.ui.key_down(Key::Char(key), Mods { command: true, ..Default::default() }, &mut self.clipboard);
            }
            return;
        }
        self.native.clicked(id);
        let _ = self.out.send(Outgoing::Event(Event::Click(id)));
    }

    fn update_ime(&mut self) {
        if let Some(gfx) = &self.gfx {
            self.ime.sync(&self.ui, &gfx.window);
        }
    }

    fn run_shell(&mut self, event_loop: &ActiveEventLoop) {
        if self.gfx.is_none() && !self.closed {
            return;
        }
        let commands = std::mem::take(&mut *self.inbox.shell.lock().unwrap());
        for command in commands {
            match command {
                Shell::Quit => event_loop.exit(),
                Shell::Show => self.show(event_loop),
                Shell::Hide => self.hide(),
                Shell::Notify { id, title, body } => {
                    let app = self.config.title.clone();
                    notify::show(notify::Notice { id, app, title, body }, self.proxy.clone());
                }
                other => {
                    if let Err(e) = self.native.apply(other, &mut self.ui) {
                        eprintln!("layrs: {e}");
                    }
                }
            }
        }
    }

    fn show(&mut self, event_loop: &ActiveEventLoop) {
        if std::mem::take(&mut self.closed) {
            match self.init(event_loop) {
                Ok(()) => self.first_paint(event_loop),
                Err(e) => {
                    self.error = Some(e);
                    event_loop.exit();
                }
            }
            return;
        }
        let Some(gfx) = self.gfx.as_mut() else { return };
        if let Backend::Cpu(c) = &mut gfx.backend {
            let (width, height) = c.renderer.size();
            c.renderer = CpuRenderer::new(width, height);
        }
        gfx.shown = true;
        gfx.window.set_visible(true);
        gfx.window.set_minimized(false);
        gfx.window.focus_window();
        gfx.window.request_redraw();
    }

    fn hide(&mut self) {
        let Some(gfx) = self.gfx.as_mut() else { return };
        if !on_wayland(&gfx.window) {
            gfx.shown = true;
            gfx.window.set_visible(false);
            return;
        }
        let size = gfx.window.inner_size().to_logical::<f64>(gfx.window.scale_factor());
        (self.config.width, self.config.height) = (size.width, size.height);
        dialogs::set_parent(None);
        self.gfx = None;
        self.closed = true;
        self.ime = Default::default();
        self.modifiers = ModifiersState::empty();
        self.cursor = None;
        self.ui.set_preedit("", None);
        self.ui.pointer_left();
    }

    fn after_input(&mut self) {
        self.update_ime();
        self.native.sync(&self.ui);
        self.send_events();
        if let Some(gfx) = &self.gfx {
            let icon = match self.ui.cursor_shape() {
                CursorShape::Default => CursorIcon::Default,
                CursorShape::Pointer => CursorIcon::Pointer,
                CursorShape::Text => CursorIcon::Text,
                CursorShape::Columns => CursorIcon::ColResize,
            };
            gfx.window.set_cursor(icon);
            if self.ui.needs_paint() {
                gfx.window.request_redraw();
            }
        }
    }
}

impl ApplicationHandler<Wake> for App<'_> {
    fn exiting(&mut self, _: &ActiveEventLoop) {
        self.clipboard = Default::default();
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gfx.is_some() || self.closed {
            return;
        }
        self.sync();
        match self.init(event_loop) {
            Ok(()) => {
                self.run_shell(event_loop);
                self.first_paint(event_loop);
            }
            Err(e) => {
                self.error = Some(e);
                event_loop.exit();
            }
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, wake: Wake) {
        match wake {
            Wake::Inbox => {
                self.ui.reply_received();
                self.sync();
                self.run_shell(event_loop);
                self.sync();
            }
            Wake::Shell(id) => {
                self.shell_click(id);
                self.after_input();
            }
            Wake::Frame => {
                if self.ui.needs_paint() || self.ui.animating(Instant::now()) {
                    native::repaint_under_menu();
                }
            }
            Wake::Access(event) => match event.window_event {
                accesskit_winit::WindowEvent::InitialTreeRequested => {
                    self.ui.layout();
                    self.update_access();
                }
                accesskit_winit::WindowEvent::ActionRequested(request) => {
                    access::act(&mut self.ui, request);
                    self.after_input();
                }
                accesskit_winit::WindowEvent::AccessibilityDeactivated => {}
            },
        }
    }

    fn new_events(&mut self, _: &ActiveEventLoop, cause: StartCause) {
        if let (StartCause::ResumeTimeReached { .. }, Some(gfx)) = (cause, &self.gfx) {
            gfx.window.request_redraw();
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        let mut frame = None;
        let dirty = self.ui.needs_paint();
        let tip = self.ui.tick(now);
        if let Some(gfx) = &self.gfx
            && self.ui.needs_paint() != dirty
        {
            gfx.window.request_redraw();
        }
        if let Some(gfx) = &self.gfx
            && self.ui.animating(now)
        {
            match &gfx.backend {
                Backend::Cpu(c) if c.next > now => frame = Some(c.next),
                _ => gfx.window.request_redraw(),
            }
        }
        let wake = [self.ui.next_blink(now), self.ui.next_picture_frame(now), self.defer_until, frame, tip].into_iter().flatten().min();
        event_loop.set_control_flow(wake.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let scale = match &mut self.gfx {
            Some(gfx) => {
                gfx.access.process_event(&gfx.window, &event);
                gfx.window.scale_factor()
            }
            None => return,
        };
        if let (WindowEvent::MouseInput { .. }, None, Some((x, y))) = (&event, self.ui.pointer(), self.cursor) {
            self.ui.pointer_moved(x, y);
        }
        match event {
            WindowEvent::CloseRequested if self.native.close_to_tray() => self.hide(),
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                let gfx = self.gfx.as_mut().unwrap();
                if size.width > 0 && size.height > 0 {
                    match &mut gfx.backend {
                        Backend::Gpu(g) => {
                            let max = g.context.devices[g.surface.dev_id].device.limits().max_texture_dimension_2d;
                            g.context.resize_surface(&mut g.surface, size.width.min(max), size.height.min(max));
                        }
                        Backend::Cpu(c) => {
                            let (w, h) = (size.width.min(u16::MAX as u32), size.height.min(u16::MAX as u32));
                            resize_buffer(&mut c.surface, w, h);
                            c.renderer = CpuRenderer::new(w as u16, h as u16);
                        }
                    }
                }
                let logical = size.to_logical::<f32>(scale);
                self.ui.resize(logical.width, logical.height);
                gfx.window.request_redraw();
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                let gfx = self.gfx.as_mut().unwrap();
                if on_wayland(&gfx.window)
                    && !std::mem::replace(&mut gfx.fitted, true)
                    && let Some(monitor) = gfx.window.current_monitor().or_else(|| event_loop.available_monitors().next())
                {
                    let screen = monitor.size().to_logical::<f64>(scale_factor);
                    let wanted = (self.config.width, self.config.height);
                    let (width, height) = fit_to_screen(wanted, (screen.width, screen.height));
                    if (width, height) != wanted {
                        let _ = gfx.window.request_inner_size(LogicalSize::new(width, height));
                    }
                }
            }
            WindowEvent::ThemeChanged(theme) => {
                self.ui.set_system_dark(theme == WinitTheme::Dark);
                self.after_input();
            }
            WindowEvent::CursorMoved { position, .. } => {
                let p = position.to_logical::<f32>(scale);
                self.cursor = Some((p.x, p.y));
                self.ui.pointer_moved(p.x, p.y);
                self.native.pointer_moved(&mut self.ui);
                self.after_input();
            }
            WindowEvent::CursorLeft { .. } => {
                self.ui.pointer_left();
                self.after_input();
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. }
                if cfg!(target_os = "macos") && self.modifiers.control_key() =>
            {
                if state == ElementState::Released {
                    self.ui.context_click();
                    self.after_input();
                }
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                match state {
                    ElementState::Pressed => self.ui.pointer_down(self.modifiers.shift_key()),
                    ElementState::Released => self.ui.pointer_up(),
                }
                self.after_input();
            }
            WindowEvent::MouseInput { state: ElementState::Released, button: MouseButton::Right, .. } => {
                self.native.dismiss(&mut self.ui);
                self.ui.context_click();
                self.after_input();
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let line = self.ui.theme().scroll_step;
                let (dx, dy) = match delta {
                    MouseScrollDelta::LineDelta(x, y) => (x * line, y * line),
                    MouseScrollDelta::PixelDelta(p) => {
                        let p = p.to_logical::<f32>(scale);
                        (p.x, p.y)
                    }
                };
                let (dx, dy) = if self.modifiers.shift_key() && dx == 0.0 { (dy, 0.0) } else { (dx, dy) };
                self.ui.scroll_by(-dx, -dy);
                self.after_input();
            }
            WindowEvent::ModifiersChanged(m) => self.modifiers = m.state(),
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                match self.native.key(&mut self.ui, &event, self.modifiers) {
                    Flow::Pass => {}
                    flow => {
                        if let Flow::Clicked(id) = flow {
                            self.shell_click(id);
                        }
                        self.after_input();
                        return;
                    }
                }
                if event.logical_key == WinitKey::Named(NamedKey::ContextMenu)
                    || event.logical_key == WinitKey::Named(NamedKey::F10) && self.modifiers.shift_key()
                {
                    self.ui.context_from_keyboard();
                    self.after_input();
                    return;
                }
                let mods = mods(self.modifiers);
                let handled = key(&event).is_some_and(|k| self.ui.key_down(k, mods, &mut self.clipboard));
                if !handled
                    && !mods.command
                    && (cfg!(target_os = "macos") || self.modifiers.control_key() || !self.modifiers.alt_key())
                    && let Some(text) = &event.text
                {
                    self.ui.insert_text(text);
                }
                self.after_input();
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let Some(k) = key(&event) {
                    self.ui.key_up(k);
                    self.after_input();
                }
            }
            WindowEvent::Ime(event) => {
                self.ime.event(&mut self.ui, event);
                self.after_input();
            }
            WindowEvent::Focused(false) => self.modifiers = ModifiersState::empty(),
            WindowEvent::RedrawRequested => self.redraw(),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Render, fit_to_screen};

    #[test]
    fn initial_size_fits_the_screen() {
        assert_eq!(fit_to_screen((1180.0, 720.0), (1536.0, 864.0)), (1180.0, 760.0_f64.min(720.0)));
        assert_eq!(fit_to_screen((1180.0, 900.0), (1536.0, 864.0)), (1180.0, 760.0));
        assert_eq!(fit_to_screen((2000.0, 600.0), (1536.0, 864.0)), (1459.0, 600.0));
        assert_eq!(fit_to_screen((800.0, 600.0), (0.0, 0.0)), (800.0, 600.0));
    }

    #[test]
    fn auto_render_uses_cpu_up_to_1440p() {
        assert_eq!(Render::Auto.resolve(Some((1920, 1080))), Render::Cpu);
        assert_eq!(Render::Auto.resolve(Some((2560, 1440))), Render::Cpu);
        assert_eq!(Render::Auto.resolve(Some((3840, 2160))), Render::Gpu);
        assert_eq!(Render::Auto.resolve(None), Render::Cpu);
        assert_eq!(Render::Gpu.resolve(Some((1280, 720))), Render::Gpu);
        assert_eq!(Render::Cpu.resolve(Some((3840, 2160))), Render::Cpu);
        assert_eq!(Render::parse("nada"), None);
    }
}
