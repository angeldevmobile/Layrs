mod access;
mod dialogs;
#[cfg(not(any(target_os = "macos", all(windows, not(test)))))]
mod drawn;
mod icon;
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
    pub icon: Option<Image>,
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

struct Win {
    key: NodeId,
    config: WindowConfig,
    ui: Ui,
    gfx: Option<Gfx>,
    wanted: bool,
    closed: bool,
    defer_until: Option<Instant>,
    ime: ime::ImeState,
    native: native::Native,
    cursor: Option<(f32, f32)>,
    files_over: bool,
    files: Vec<String>,
    files_since: Option<Instant>,
}

impl Win {
    fn new(key: NodeId, config: WindowConfig, ui: Ui) -> Win {
        Win {
            key,
            config,
            ui,
            gfx: None,
            wanted: false,
            closed: false,
            defer_until: None,
            ime: Default::default(),
            native: Default::default(),
            cursor: None,
            files_over: false,
            files: Vec::new(),
            files_since: None,
        }
    }

    fn request_redraw(&self) {
        if let Some(gfx) = &self.gfx {
            gfx.window.request_redraw();
        }
    }

    fn drop_window(&mut self) {
        let Some(gfx) = self.gfx.take() else { return };
        let size = gfx.window.inner_size().to_logical::<f64>(gfx.window.scale_factor());
        (self.config.width, self.config.height) = (size.width, size.height);
        self.ime = Default::default();
        self.cursor = None;
        self.files_over = false;
        self.files.clear();
        self.ui.set_preedit("", None);
        self.ui.pointer_left();
        self.ui.files_left();
    }

    fn deliver_files(&mut self, now: Instant) -> Option<Instant> {
        const POLL: Duration = Duration::from_millis(50);
        const WAIT: Duration = Duration::from_millis(150);
        let gfx = self.gfx.as_ref()?;
        if !self.files_over && self.files.is_empty() {
            return None;
        }
        let at = native::pointer(&gfx.window).map(|(x, y)| (x as f32, y as f32)).or(self.cursor);
        if self.files.is_empty() {
            self.ui.files_moved(at);
            return Some(now + POLL);
        }
        let until = *self.files_since.get_or_insert(now) + WAIT;
        if at.is_none() && now < until {
            return Some(until);
        }
        self.files_since = None;
        self.ui.files_dropped(at, std::mem::take(&mut self.files));
        None
    }
}

struct EditMenu {
    window: NodeId,
    input: NodeId,
    range: std::ops::Range<usize>,
    keys: Vec<(u64, char)>,
}

struct App<'a> {
    win: Win,
    others: Vec<Win>,
    modifiers: ModifiersState,
    clipboard: SystemClipboard,
    inbox: &'a Inbox,
    out: Sender<Outgoing>,
    error: Option<String>,
    proxy: EventLoopProxy<Wake>,
    edit_menu: Option<EditMenu>,
    context: NodeId,
}

pub fn run(config: WindowConfig, inbox: &Inbox, out: Sender<Outgoing>) -> Result<(), String> {
    let win = Win::new(ROOT, config, Ui::new());
    let mut builder = EventLoop::<Wake>::with_user_event();
    win.native.hook(&mut builder);
    let event_loop = builder.build().map_err(|e| e.to_string())?;
    *inbox.proxy.lock().unwrap() = Some(event_loop.create_proxy());
    let proxy = event_loop.create_proxy();
    let mut app = App {
        win,
        others: Vec::new(),
        modifiers: ModifiersState::empty(),
        clipboard: SystemClipboard::default(),
        inbox,
        out,
        error: None,
        proxy,
        edit_menu: None,
        context: ROOT,
    };
    let result = event_loop.run_app(&mut app).map_err(|e| e.to_string());
    dialogs::set_parent(None);
    app.enter(ROOT);
    for win in &mut app.others {
        win.native.detach();
    }
    app.win.native.close();
    *inbox.proxy.lock().unwrap() = None;
    let _ = app.out.send(Outgoing::Closed);
    match app.error {
        Some(e) => Err(e),
        None => result,
    }
}

impl App<'_> {
    fn enter(&mut self, key: NodeId) -> bool {
        if self.win.key == key {
            return true;
        }
        match self.others.iter_mut().find(|w| w.key == key) {
            Some(other) => {
                std::mem::swap(&mut self.win, other);
                true
            }
            None => false,
        }
    }

    fn each(&mut self, mut act: impl FnMut(&mut Self)) {
        let back = self.win.key;
        let keys: Vec<NodeId> = std::iter::once(back).chain(self.others.iter().map(|w| w.key)).collect();
        for key in keys {
            if self.enter(key) {
                act(self);
            }
        }
        if !self.enter(back) {
            self.enter(ROOT);
        }
    }

    fn within(&mut self, key: NodeId, act: impl FnOnce(&mut Self)) {
        let back = self.win.key;
        if self.enter(key) {
            act(self);
            self.enter(back);
        }
    }

    fn windows(&mut self) -> impl Iterator<Item = &mut Win> {
        std::iter::once(&mut self.win).chain(&mut self.others)
    }

    fn route(&mut self, command: Command) {
        match command {
            Command::AddWindow { id, title, size: [width, height] } => {
                let config = WindowConfig { title, width, height, ..self.win.config.clone() };
                self.others.push(Win::new(id, config, self.win.ui.sibling()));
            }
            Command::TitleWindow { id, title } => {
                if let Some(win) = self.windows().find(|w| w.key == id) {
                    if let Some(gfx) = &win.gfx {
                        gfx.window.set_title(&title);
                    }
                    win.config.title = title;
                }
            }
            Command::ShowWindow { id, on } => {
                if let Some(win) = self.windows().find(|w| w.key == id) {
                    win.wanted = on;
                }
            }
            Command::Remove { id } if id != ROOT && self.windows().any(|w| w.key == id) => {
                self.within(id, Self::shut);
                if self.win.key == id {
                    self.enter(ROOT);
                }
                self.others.retain(|w| w.key != id);
            }
            command => match command.target() {
                None => self.windows().for_each(|w| w.ui.apply(command.clone())),
                Some(id) => {
                    let owner = self.windows().find(|w| w.key == id || id != ROOT && w.ui.node(id).is_some()).map(|w| w.key);
                    let owner = owner.unwrap_or(ROOT);
                    if let Some(win) = self.windows().find(|w| w.key == owner) {
                        win.ui.apply(command.inside(owner));
                    }
                }
            },
        }
    }

    fn enter_window(&mut self, id: WindowId) -> bool {
        let found = self.windows().find(|w| w.gfx.as_ref().is_some_and(|g| g.window.id() == id)).map(|w| w.key);
        found.is_some_and(|key| self.enter(key))
    }

    fn sync(&mut self) {
        for command in self.inbox.drain() {
            self.route(command);
        }
        self.each(|app| {
            app.send_events();
            if app.win.ui.needs_paint() {
                app.win.request_redraw();
            }
        });
    }

    fn shut(&mut self) {
        self.win.native.detach();
        self.win.drop_window();
        let main = self.windows().find(|w| w.key == ROOT).and_then(|w| w.gfx.as_ref()).map(|g| g.window.clone());
        dialogs::set_parent(main);
    }

    fn open_windows(&mut self, event_loop: &ActiveEventLoop) {
        if self.windows().find(|w| w.key == ROOT).is_some_and(|w| w.gfx.is_none() && !w.closed) {
            return;
        }
        self.each(|app| {
            if app.win.key == ROOT || app.win.wanted == app.win.gfx.is_some() {
                return;
            }
            if !app.win.wanted {
                return app.shut();
            }
            match app.init(event_loop) {
                Ok(()) => app.first_paint(event_loop),
                Err(e) => {
                    eprintln!("layrs: could not open the window: {e}");
                    app.win.wanted = false;
                }
            }
        });
    }

    fn init(&mut self, event_loop: &ActiveEventLoop) -> Result<(), String> {
        let (width, height) = match event_loop.primary_monitor().or_else(|| event_loop.available_monitors().next()) {
            Some(monitor) => {
                // Wayland rounds the monitor scale up; the real one arrives in ScaleFactorChanged.
                let scale = if on_wayland(event_loop) { 1.0 } else { monitor.scale_factor() };
                let screen = monitor.size().to_logical::<f64>(scale);
                fit_to_screen((self.win.config.width, self.win.config.height), (screen.width, screen.height))
            }
            None => (self.win.config.width, self.win.config.height),
        };
        let attrs = Window::default_attributes()
            .with_title(self.win.config.title.clone())
            .with_inner_size(LogicalSize::new(width, height))
            .with_visible(false);
        let window = Arc::new(event_loop.create_window(attrs).map_err(|e| e.to_string())?);
        icon::set(&window, self.win.config.icon.as_ref());
        let main = self.others.iter().find(|w| w.key == ROOT).and_then(|w| w.gfx.as_ref()).map(|g| g.window.clone());
        let over = main.and_then(|w| Some((w.outer_size(), w.outer_position().ok()?)));
        let center = over.or_else(|| window.current_monitor().map(|m| (m.size(), m.position())));
        if let Some((around, origin)) = center {
            let outer = window.outer_size();
            let x = origin.x + (around.width as i32 - outer.width as i32) / 2;
            let y = origin.y + ((around.height as i32 - outer.height as i32) / 2).max(0);
            window.set_outer_position(winit::dpi::PhysicalPosition::new(if self.win.key == ROOT { x.max(origin.x) } else { x }, y));
        }
        let size = window.inner_size();
        let (width, height) = (size.width.clamp(1, 8192), size.height.clamp(1, 8192));
        let wanted = std::env::var("LAYRS_RENDER").ok().and_then(|v| Render::parse(&v)).unwrap_or(self.win.config.render);
        let screen = window.current_monitor().map(|m| (m.size().width, m.size().height));
        let backend = match wanted.resolve(screen) {
            Render::Gpu => match gpu_backend(&window, width, height) {
                Ok(backend) => backend,
                Err(_) if wanted == Render::Auto => cpu_backend(&window, width, height)?,
                Err(e) => return Err(e),
            },
            _ => cpu_backend(&window, width, height)?,
        };
        self.win.ui.set_system_dark(window.theme() == Some(WinitTheme::Dark));
        let (caret_blink, double_click) = system_timings();
        self.win.ui.apply(Command::SetSystemTimings { caret_blink, double_click });
        let logical = size.to_logical::<f32>(window.scale_factor());
        self.win.ui.resize(logical.width, logical.height);
        window.request_redraw();
        let access = accesskit_winit::Adapter::with_event_loop_proxy(event_loop, &window, self.proxy.clone());
        self.clipboard.attach(&window);
        dialogs::set_parent(Some(window.clone()));
        self.win.native.attach(&window, self.proxy.clone(), self.win.key == ROOT);
        self.win.gfx = Some(Gfx { window, access, backend, shown: false, fitted: false });
        Ok(())
    }

    fn first_paint(&mut self, event_loop: &ActiveEventLoop) {
        // On Wayland winit must draw the title bar first, or GNOME takes its height from the content.
        if !on_wayland(event_loop) {
            self.redraw();
        }
    }

    fn redraw(&mut self) {
        let key = self.win.key;
        self.sync();
        if self.win.key != key {
            return;
        }
        let changed = self.win.ui.needs_paint();
        self.win.ui.layout();
        self.update_ime();
        self.win.native.sync(&self.win.ui);
        self.send_events();
        if changed {
            self.update_access();
        }
        if self.win.ui.awaiting_reply() && self.win.gfx.as_ref().is_some_and(|g| g.shown) {
            let wait = self.win.config.reply_wait;
            let until = *self.win.defer_until.get_or_insert_with(|| Instant::now() + wait);
            if Instant::now() < until {
                return;
            }
            self.win.ui.reply_received();
        }
        self.win.defer_until = None;
        let Some(gfx) = self.win.gfx.as_mut() else { return };
        let base = self.win.ui.node(ROOT).map(|n| n.style.bg).unwrap_or_default().with_alpha(1.0);
        let scale = gfx.window.scale_factor();
        match &mut gfx.backend {
            Backend::Gpu(g) => {
                let (width, height) = (g.surface.config.width, g.surface.config.height);
                if width == 0 || height == 0 {
                    return;
                }
                g.scene.reset();
                layrs_render::paint(&self.win.ui, &mut g.scene, scale);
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
                let rects = c.renderer.render(&self.win.ui, scale, layrs_render::peniko_color(base), &mut buffer, fresh, now);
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
        self.win.ui.mark_painted();
    }

    fn update_access(&mut self) {
        let Some(gfx) = self.win.gfx.as_mut() else { return };
        let (ui, title, scale) = (&self.win.ui, &self.win.config.title, gfx.window.scale_factor());
        gfx.access.update_if_active(|| access::tree(ui, title, scale));
    }

    fn send_events(&mut self) {
        loop {
            let events = self.win.ui.take_events();
            if events.is_empty() {
                return;
            }
            for event in events {
                match (self.win.native.intercept(&mut self.win.ui, &event), event) {
                    (Flow::Clicked(id), _) => self.shell_click(id),
                    (Flow::Taken, _) => {}
                    (Flow::Pass, Event::EditMenu(id)) => self.open_edit_menu(id),
                    (Flow::Pass, event) => {
                        if matches!(event, Event::Context(_)) {
                            self.context = self.win.key;
                        }
                        let _ = self.out.send(Outgoing::Event(event));
                    }
                }
            }
        }
    }

    fn open_edit_menu(&mut self, input: NodeId) {
        if self.win.ui.node(input).is_some_and(|n| n.edit.is_none()) {
            return self.open_text_menu(input);
        }
        let Some((id, range)) = self.win.ui.selection().filter(|(id, _)| *id == input) else { return };
        let Some(node) = self.win.ui.node(id) else { return };
        let empty = node.text.as_deref().unwrap_or("").is_empty();
        let copies = !range.is_empty() && node.edit.as_ref().is_some_and(|e| e.mask.is_none());
        let pastes = !cfg!(any(windows, target_os = "macos")) || self.clipboard.get().is_some_and(|t| !t.is_empty());
        let labels =
            if spanish() { ["Deshacer", "Rehacer", "Cortar", "Copiar", "Pegar", "Seleccionar todo"] }
            else { ["Undo", "Redo", "Cut", "Copy", "Paste", "Select All"] };
        let keys = ['z', 'y', 'x', 'c', 'v', 'a'].map(|key| (next_id(), key));
        let mut entries: Vec<MenuEntry> = std::iter::zip(keys, labels)
            .zip([self.win.ui.can_undo(id, false), self.win.ui.can_undo(id, true), copies, copies, pastes, !empty])
            .map(|(((id, _), label), enabled)| MenuEntry::Item { id, label: label.into(), key: None, enabled, checked: None })
            .collect();
        entries.insert(5, MenuEntry::Separator);
        entries.insert(2, MenuEntry::Separator);
        self.edit_menu = Some(EditMenu { window: self.win.key, input, range, keys: keys.to_vec() });
        if let Err(e) = self.win.native.apply(Shell::Popup(entries), &mut self.win.ui) {
            eprintln!("layrs: {e}");
        }
    }

    fn open_text_menu(&mut self, id: NodeId) {
        let labels = if spanish() { ["Copiar", "Seleccionar todo"] } else { ["Copy", "Select All"] };
        let keys = ['c', 'a'].map(|key| (next_id(), key));
        let enabled = [self.win.ui.marked(id).is_some(), true];
        let entries = std::iter::zip(keys, labels)
            .zip(enabled)
            .map(|(((id, _), label), enabled)| MenuEntry::Item { id, label: label.into(), key: None, enabled, checked: None })
            .collect();
        self.edit_menu = Some(EditMenu { window: self.win.key, input: id, range: 0..0, keys: keys.to_vec() });
        if let Err(e) = self.win.native.apply(Shell::Popup(entries), &mut self.win.ui) {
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
            self.enter(self.edit_menu.as_ref().map_or(ROOT, |m| m.window));
            self.edit_menu = None;
            if self.win.ui.node(input).is_some_and(|n| n.edit.is_none()) {
                match (key, self.win.ui.marked_text()) {
                    ('a', _) => self.win.ui.mark_all(input),
                    (_, Some(text)) => self.clipboard.set(&text),
                    _ => {}
                }
                return;
            }
            self.win.ui.select(input, range);
            if self.win.ui.focused() == Some(input) {
                self.win.ui.key_down(Key::Char(key), Mods { command: true, ..Default::default() }, &mut self.clipboard);
            }
            return;
        }
        self.within(ROOT, |app| app.win.native.clicked(id));
        let _ = self.out.send(Outgoing::Event(Event::Click(id)));
    }

    fn update_ime(&mut self) {
        if let Some(gfx) = &self.win.gfx {
            self.win.ime.sync(&self.win.ui, &gfx.window);
        }
    }

    fn run_shell(&mut self, event_loop: &ActiveEventLoop) {
        if self.windows().find(|w| w.key == ROOT).is_some_and(|w| w.gfx.is_none() && !w.closed) {
            return;
        }
        let back = self.win.key;
        let commands = std::mem::take(&mut *self.inbox.shell.lock().unwrap());
        for command in commands {
            let popup = matches!(command, Shell::Popup(_)) && self.enter(self.context);
            if !popup {
                self.enter(ROOT);
            }
            match command {
                Shell::Quit => event_loop.exit(),
                Shell::Show => self.show(event_loop),
                Shell::Hide => self.hide(),
                Shell::Notify { id, title, body } => {
                    let app = self.win.config.title.clone();
                    notify::show(notify::Notice { id, app, title, body }, self.proxy.clone());
                }
                other => {
                    if let Err(e) = self.win.native.apply(other, &mut self.win.ui) {
                        eprintln!("layrs: {e}");
                    }
                }
            }
        }
        self.enter(back);
    }

    fn show(&mut self, event_loop: &ActiveEventLoop) {
        if std::mem::take(&mut self.win.closed) {
            match self.init(event_loop) {
                Ok(()) => self.first_paint(event_loop),
                Err(e) => {
                    self.error = Some(e);
                    event_loop.exit();
                }
            }
            return;
        }
        let Some(gfx) = self.win.gfx.as_mut() else { return };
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
        let Some(gfx) = self.win.gfx.as_mut() else { return };
        if !on_wayland(&gfx.window) {
            gfx.shown = true;
            gfx.window.set_visible(false);
            return;
        }
        dialogs::set_parent(None);
        self.win.drop_window();
        self.win.closed = true;
        self.modifiers = ModifiersState::empty();
    }

    fn after_input(&mut self) {
        self.update_ime();
        self.win.native.sync(&self.win.ui);
        self.send_events();
        if let Some(gfx) = &self.win.gfx {
            let icon = match self.win.ui.cursor_shape() {
                CursorShape::Default => CursorIcon::Default,
                CursorShape::Pointer => CursorIcon::Pointer,
                CursorShape::Text => CursorIcon::Text,
                CursorShape::Columns => CursorIcon::ColResize,
                CursorShape::Grabbing => CursorIcon::Grabbing,
            };
            gfx.window.set_cursor(icon);
            if self.win.ui.needs_paint() {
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
        if self.win.gfx.is_some() || self.win.closed {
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
                self.windows().for_each(|w| w.ui.reply_received());
                self.sync();
                self.run_shell(event_loop);
                self.sync();
            }
            Wake::Shell(id) => {
                self.shell_click(id);
                self.after_input();
            }
            Wake::Frame => {
                if self.windows().any(|w| w.ui.needs_paint() || w.ui.animating(Instant::now())) {
                    native::repaint_under_menu();
                }
            }
            Wake::Access(event) if !self.enter_window(event.window_id) => {}
            Wake::Access(event) => match event.window_event {
                accesskit_winit::WindowEvent::InitialTreeRequested => {
                    self.win.ui.layout();
                    self.update_access();
                }
                accesskit_winit::WindowEvent::ActionRequested(request) => {
                    access::act(&mut self.win.ui, request);
                    self.after_input();
                }
                accesskit_winit::WindowEvent::AccessibilityDeactivated => {}
            },
        }
    }

    fn new_events(&mut self, _: &ActiveEventLoop, cause: StartCause) {
        if matches!(cause, StartCause::ResumeTimeReached { .. }) {
            self.windows().for_each(|w| w.request_redraw());
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.open_windows(event_loop);
        let now = Instant::now();
        let mut wake: Option<Instant> = None;
        self.each(|app| {
            let dirty = app.win.ui.needs_paint();
            let files = app.win.deliver_files(now);
            app.send_events();
            let (win, mut frame) = (&mut app.win, None);
            let tip = win.ui.tick(now);
            if win.ui.needs_paint() != dirty {
                win.request_redraw();
            }
            if let Some(gfx) = &win.gfx
                && win.ui.animating(now)
            {
                match &gfx.backend {
                    Backend::Cpu(c) if c.next > now => frame = Some(c.next),
                    _ => gfx.window.request_redraw(),
                }
            }
            let next = [win.ui.next_blink(now), win.ui.next_picture_frame(now), win.defer_until, frame, tip, files];
            if win.gfx.is_some() {
                wake = next.into_iter().chain([wake]).flatten().min();
            }
        });
        event_loop.set_control_flow(wake.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if !self.enter_window(id) {
            return;
        }
        let scale = match &mut self.win.gfx {
            Some(gfx) => {
                gfx.access.process_event(&gfx.window, &event);
                gfx.window.scale_factor()
            }
            None => return,
        };
        if let (WindowEvent::MouseInput { .. }, None, Some((x, y))) = (&event, self.win.ui.pointer(), self.win.cursor) {
            self.win.ui.pointer_moved(x, y);
        }
        match event {
            WindowEvent::CloseRequested if self.win.key != ROOT => {
                let _ = self.out.send(Outgoing::Event(Event::Dismiss(self.win.key)));
            }
            WindowEvent::CloseRequested if self.win.native.close_to_tray() => self.hide(),
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                let gfx = self.win.gfx.as_mut().unwrap();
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
                self.win.ui.resize(logical.width, logical.height);
                gfx.window.request_redraw();
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                let gfx = self.win.gfx.as_mut().unwrap();
                if on_wayland(&gfx.window)
                    && !std::mem::replace(&mut gfx.fitted, true)
                    && let Some(monitor) = gfx.window.current_monitor().or_else(|| event_loop.available_monitors().next())
                {
                    let screen = monitor.size().to_logical::<f64>(scale_factor);
                    let wanted = (self.win.config.width, self.win.config.height);
                    let (width, height) = fit_to_screen(wanted, (screen.width, screen.height));
                    if (width, height) != wanted {
                        let _ = gfx.window.request_inner_size(LogicalSize::new(width, height));
                    }
                }
            }
            WindowEvent::ThemeChanged(theme) => {
                self.win.ui.set_system_dark(theme == WinitTheme::Dark);
                self.after_input();
            }
            WindowEvent::CursorMoved { position, .. } => {
                let p = position.to_logical::<f32>(scale);
                self.win.cursor = Some((p.x, p.y));
                self.win.ui.pointer_moved(p.x, p.y);
                self.win.native.pointer_moved(&mut self.win.ui);
                self.after_input();
            }
            WindowEvent::CursorLeft { .. } => {
                self.win.ui.pointer_left();
                self.after_input();
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. }
                if cfg!(target_os = "macos") && self.modifiers.control_key() =>
            {
                if state == ElementState::Released {
                    self.win.ui.context_click();
                    self.after_input();
                }
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                match state {
                    ElementState::Pressed => self.win.ui.pointer_down(self.modifiers.shift_key()),
                    ElementState::Released => self.win.ui.pointer_up(),
                }
                self.after_input();
            }
            WindowEvent::MouseInput { state: ElementState::Released, button: MouseButton::Right, .. } => {
                self.win.native.dismiss(&mut self.win.ui);
                self.win.ui.context_click();
                self.after_input();
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let line = self.win.ui.theme().scroll_step;
                let (dx, dy) = match delta {
                    MouseScrollDelta::LineDelta(x, y) => (x * line, y * line),
                    MouseScrollDelta::PixelDelta(p) => {
                        let p = p.to_logical::<f32>(scale);
                        (p.x, p.y)
                    }
                };
                let (dx, dy) = if self.modifiers.shift_key() && dx == 0.0 { (dy, 0.0) } else { (dx, dy) };
                self.win.ui.scroll_by(-dx, -dy);
                self.after_input();
            }
            WindowEvent::ModifiersChanged(m) => self.modifiers = m.state(),
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                match self.win.native.key(&mut self.win.ui, &event, self.modifiers) {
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
                    self.win.ui.context_from_keyboard();
                    self.after_input();
                    return;
                }
                let mods = mods(self.modifiers);
                let handled = key(&event).is_some_and(|k| self.win.ui.key_down(k, mods, &mut self.clipboard));
                if !handled
                    && !mods.command
                    && (cfg!(target_os = "macos") || self.modifiers.control_key() || !self.modifiers.alt_key())
                    && let Some(text) = &event.text
                {
                    self.win.ui.insert_text(text);
                }
                self.after_input();
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let Some(k) = key(&event) {
                    self.win.ui.key_up(k);
                    self.after_input();
                }
            }
            WindowEvent::Ime(event) => {
                self.win.ime.event(&mut self.win.ui, event);
                self.after_input();
            }
            WindowEvent::HoveredFile(_) => {
                self.win.files_over = true;
                self.win.cursor = None;
            }
            WindowEvent::HoveredFileCancelled => {
                self.win.files_over = false;
                self.win.ui.files_left();
                self.after_input();
            }
            WindowEvent::DroppedFile(path) => {
                self.win.files_over = false;
                self.win.files.push(path.to_string_lossy().into_owned());
            }
            WindowEvent::Focused(true) => dialogs::set_parent(self.win.gfx.as_ref().map(|g| g.window.clone())),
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
