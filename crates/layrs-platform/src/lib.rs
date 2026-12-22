use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

use layrs_core::{Command, Event, ROOT, Ui};
use layrs_render::vello::util::{RenderContext, RenderSurface};
use layrs_render::vello::wgpu::{self, CurrentSurfaceTexture};
use layrs_render::vello::{AaConfig, AaSupport, RenderParams, Renderer, RendererOptions, Scene};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy};
use winit::window::{CursorIcon, Theme as WinitTheme, Window, WindowId};

#[derive(Debug)]
pub enum Outgoing {
    Event(Event),
    Closed,
}

#[derive(Clone, Debug)]
pub struct WindowConfig {
    pub title: String,
    pub width: f64,
    pub height: f64,
}

#[derive(Default)]
pub struct Inbox {
    queue: Mutex<Vec<Command>>,
    proxy: Mutex<Option<EventLoopProxy<()>>>,
}

impl Inbox {
    pub fn push(&self, batch: Vec<Command>) {
        if batch.is_empty() {
            return;
        }
        self.queue.lock().unwrap().extend(batch);
        if let Some(proxy) = self.proxy.lock().unwrap().as_ref() {
            let _ = proxy.send_event(());
        }
    }

    fn drain(&self) -> Vec<Command> {
        std::mem::take(&mut *self.queue.lock().unwrap())
    }
}

struct Gfx {
    window: Arc<Window>,
    context: RenderContext,
    surface: RenderSurface<'static>,
    renderer: Renderer,
    scene: Scene,
    shown: bool,
}

struct App<'a> {
    config: WindowConfig,
    ui: Ui,
    inbox: &'a Inbox,
    out: Sender<Outgoing>,
    gfx: Option<Gfx>,
    error: Option<String>,
}

pub fn run(config: WindowConfig, inbox: &Inbox, out: Sender<Outgoing>) -> Result<(), String> {
    let event_loop = EventLoop::<()>::with_user_event().build().map_err(|e| e.to_string())?;
    *inbox.proxy.lock().unwrap() = Some(event_loop.create_proxy());
    let mut app = App { config, ui: Ui::new(), inbox, out, gfx: None, error: None };
    let result = event_loop.run_app(&mut app).map_err(|e| e.to_string());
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
        if self.ui.needs_paint()
            && let Some(gfx) = &self.gfx
        {
            gfx.window.request_redraw();
        }
    }

    fn init(&mut self, event_loop: &ActiveEventLoop) -> Result<(), String> {
        let attrs = Window::default_attributes()
            .with_title(self.config.title.clone())
            .with_inner_size(LogicalSize::new(self.config.width, self.config.height))
            .with_visible(false);
        let window = Arc::new(event_loop.create_window(attrs).map_err(|e| e.to_string())?);
        let size = window.inner_size();
        let mut context = RenderContext::new();
        let surface = pollster::block_on(context.create_surface(
            window.clone(),
            size.width.clamp(1, 8192),
            size.height.clamp(1, 8192),
            wgpu::PresentMode::AutoVsync,
        ))
        .map_err(|e| format!("no se pudo crear la superficie gráfica: {e}"))?;
        let device = &context.devices[surface.dev_id].device;
        let renderer = Renderer::new(
            device,
            RendererOptions { antialiasing_support: AaSupport::area_only(), ..Default::default() },
        )
        .map_err(|e| format!("no se pudo iniciar el renderizador: {e}"))?;
        self.ui.set_system_dark(window.theme() == Some(WinitTheme::Dark));
        let logical = size.to_logical::<f32>(window.scale_factor());
        self.ui.resize(logical.width, logical.height);
        window.request_redraw();
        self.gfx = Some(Gfx { window, context, surface, renderer, scene: Scene::new(), shown: false });
        Ok(())
    }

    fn redraw(&mut self) {
        self.sync();
        self.ui.layout();
        let Some(gfx) = self.gfx.as_mut() else { return };
        let (width, height) = (gfx.surface.config.width, gfx.surface.config.height);
        if width == 0 || height == 0 {
            return;
        }
        gfx.scene.reset();
        layrs_render::paint(&self.ui, &mut gfx.scene, gfx.window.scale_factor());
        let base = self.ui.node(ROOT).map(|n| n.style.bg).unwrap_or_default();
        let handle = &gfx.context.devices[gfx.surface.dev_id];
        let params = RenderParams {
            base_color: layrs_render::peniko_color(base.with_alpha(1.0)),
            width,
            height,
            antialiasing_method: AaConfig::Area,
        };
        if let Err(e) =
            gfx.renderer.render_to_texture(&handle.device, &handle.queue, &gfx.scene, &gfx.surface.target_view, &params)
        {
            eprintln!("layrs: error de render: {e}");
            return;
        }
        if !gfx.shown {
            gfx.window.set_visible(true);
            gfx.shown = true;
        }
        let frame = match gfx.surface.surface.get_current_texture() {
            CurrentSurfaceTexture::Success(frame) | CurrentSurfaceTexture::Suboptimal(frame) => frame,
            CurrentSurfaceTexture::Outdated | CurrentSurfaceTexture::Lost => {
                gfx.context.configure_surface(&gfx.surface);
                gfx.window.request_redraw();
                return;
            }
            _ => return,
        };
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = handle.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        gfx.surface.blitter.copy(&handle.device, &mut encoder, &gfx.surface.target_view, &view);
        handle.queue.submit([encoder.finish()]);
        gfx.window.pre_present_notify();
        handle.queue.present(frame);
        self.ui.mark_painted();
    }

    fn after_input(&mut self) {
        if let Some(gfx) = &self.gfx {
            let icon = if self.ui.wants_pointer_cursor() { CursorIcon::Pointer } else { CursorIcon::Default };
            gfx.window.set_cursor(icon);
            if self.ui.needs_paint() {
                gfx.window.request_redraw();
            }
        }
    }
}

impl ApplicationHandler<()> for App<'_> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gfx.is_some() {
            return;
        }
        self.sync();
        match self.init(event_loop) {
            Ok(()) => self.redraw(),
            Err(e) => {
                self.error = Some(e);
                event_loop.exit();
            }
        }
    }

    fn user_event(&mut self, _: &ActiveEventLoop, _: ()) {
        self.sync();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let scale = match &self.gfx {
            Some(gfx) => gfx.window.scale_factor(),
            None => return,
        };
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                let gfx = self.gfx.as_mut().unwrap();
                if size.width > 0 && size.height > 0 {
                    let max = gfx.context.devices[gfx.surface.dev_id].device.limits().max_texture_dimension_2d;
                    gfx.context.resize_surface(&mut gfx.surface, size.width.min(max), size.height.min(max));
                }
                let logical = size.to_logical::<f32>(scale);
                self.ui.resize(logical.width, logical.height);
                gfx.window.request_redraw();
            }
            WindowEvent::ThemeChanged(theme) => {
                self.ui.set_system_dark(theme == WinitTheme::Dark);
                self.after_input();
            }
            WindowEvent::CursorMoved { position, .. } => {
                let p = position.to_logical::<f32>(scale);
                self.ui.pointer_moved(p.x, p.y);
                self.after_input();
            }
            WindowEvent::CursorLeft { .. } => {
                self.ui.pointer_left();
                self.after_input();
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                match state {
                    ElementState::Pressed => self.ui.pointer_down(),
                    ElementState::Released => {
                        if let Some(event) = self.ui.pointer_up() {
                            let _ = self.out.send(Outgoing::Event(event));
                        }
                    }
                }
                self.after_input();
            }
            WindowEvent::RedrawRequested => self.redraw(),
            _ => {}
        }
    }
}
