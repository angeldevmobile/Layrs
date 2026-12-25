use layrs_render::vello::{
    AaConfig, AaSupport, RenderParams, Renderer, RendererOptions, Scene, wgpu,
};

#[cfg(windows)]
mod memory {
    #[repr(C)]
    #[derive(Default)]
    struct Pmc {
        cb: u32,
        faults: u32,
        peak_ws: usize,
        ws: usize,
        a: usize,
        b: usize,
        c: usize,
        d: usize,
        pagefile: usize,
        peak_pf: usize,
        private: usize,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn K32GetProcessMemoryInfo(h: isize, p: *mut Pmc, cb: u32) -> i32;
        fn GetCurrentProcess() -> isize;
    }
    pub fn mb() -> f64 {
        let mut p = Pmc {
            cb: std::mem::size_of::<Pmc>() as u32,
            ..Default::default()
        };
        unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut p, p.cb) };
        p.private as f64 / 1048576.0
    }
}
#[cfg(not(windows))]
mod memory {
    pub fn mb() -> f64 {
        let status = std::fs::read_to_string("/proc/self/statm").unwrap_or_default();
        status.split(' ').nth(1).and_then(|p| p.parse::<f64>().ok()).unwrap_or(0.0) * 4096.0 / 1048576.0
    }
}
use memory::mb;

fn main() {
    let mut last = mb();
    let mut t = std::time::Instant::now();
    let mut step = |name: &str| {
        let m = mb();
        println!(
            "{name:<24} {m:7.1} MB  (+{:.1})  {:6.0} ms",
            m - last,
            t.elapsed().as_secs_f64() * 1000.0
        );
        last = m;
        t = std::time::Instant::now();
    };
    step("inicio");
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY),
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    step("instancia");
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
    println!("{:?}", adapter.get_info().backend);
    let hints = if std::env::args().any(|a| a == "performance") {
        wgpu::MemoryHints::Performance
    } else {
        wgpu::MemoryHints::MemoryUsage
    };
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_features: adapter.features()
            & (wgpu::Features::CLEAR_TEXTURE | wgpu::Features::PIPELINE_CACHE),
        memory_hints: hints,
        ..Default::default()
    }))
    .unwrap();
    step("dispositivo");
    let (device, queue) = (&device, &queue);
    let mut r = Renderer::new(
        device,
        RendererOptions {
            antialiasing_support: AaSupport::area_only(),
            ..Default::default()
        },
    )
    .unwrap();
    step("renderer");
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: 450,
            height: 300,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
        format: wgpu::TextureFormat::Rgba8Unorm,
        view_formats: &[],
    });
    let view = tex.create_view(&Default::default());
    let scene = Scene::new();
    let p = RenderParams {
        base_color: layrs_render::vello::peniko::Color::WHITE,
        width: 450,
        height: 300,
        antialiasing_method: AaConfig::Area,
    };
    r.render_to_texture(device, queue, &scene, &view, &p)
        .unwrap();
    let _ = device.poll(wgpu::PollType::wait_indefinitely());
    step("primer frame");
    for _ in 0..30 {
        r.render_to_texture(device, queue, &scene, &view, &p)
            .unwrap();
    }
    let _ = device.poll(wgpu::PollType::wait_indefinitely());
    step("30 frames");
}
