use layrs_render::vello::kurbo::{Affine, Circle, RoundedRect, Stroke};
use layrs_render::vello::peniko::{Color, Fill};
use layrs_render::vello::{
    AaConfig, AaSupport, BufferLimits, RenderParams, Renderer, RendererOptions, Scene, wgpu,
};

const W: u32 = 1600;
const H: u32 = 1000;

fn scene(n: usize) -> Scene {
    let mut s = Scene::new();
    for i in 0..n {
        let x = (i * 37 % W as usize) as f64;
        let y = (i * 91 % H as usize) as f64;
        let c = Color::from_rgba8((i * 13) as u8, (i * 7) as u8, (i * 3) as u8, 200);
        s.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            c,
            None,
            &RoundedRect::new(x, y, x + 300.0, y + 200.0, 12.0),
        );
        s.stroke(
            &Stroke::new(1.5),
            Affine::IDENTITY,
            Color::BLACK,
            None,
            &Circle::new((x + 20.0, y + 20.0), 15.0),
        );
    }
    s
}

fn render(r: &mut Renderer, device: &wgpu::Device, queue: &wgpu::Queue, s: &Scene) -> Vec<u8> {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: W,
            height: H,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::COPY_SRC,
        format: wgpu::TextureFormat::Rgba8Unorm,
        view_formats: &[],
    });
    let view = tex.create_view(&Default::default());
    let p = RenderParams {
        base_color: Color::WHITE,
        width: W,
        height: H,
        antialiasing_method: AaConfig::Area,
    };
    r.render_to_texture(device, queue, s, &view, &p).unwrap();
    let buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: (W * H * 4) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = device.create_command_encoder(&Default::default());
    enc.copy_texture_to_buffer(
        tex.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buf,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(W * 4),
                rows_per_image: None,
            },
        },
        tex.size(),
    );
    queue.submit([enc.finish()]);
    buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    buf.slice(..).get_mapped_range().unwrap().to_vec()
}

fn main() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY),
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        memory_hints: wgpu::MemoryHints::MemoryUsage,
        ..Default::default()
    }))
    .unwrap();
    let opts = || RendererOptions {
        antialiasing_support: AaSupport::area_only(),
        ..Default::default()
    };
    let mut small = Renderer::new(&device, opts()).unwrap();
    let mut big = Renderer::new(&device, opts()).unwrap();
    big.set_buffer_limits(BufferLimits::default());
    for n in [10, 10, 500, 10, 3000, 1000, 8000, 10] {
        let s = scene(n);
        let t = std::time::Instant::now();
        let a = render(&mut small, &device, &queue, &s);
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        let b = render(&mut big, &device, &queue, &s);
        let diff = a.iter().zip(&b).filter(|(x, y)| x != y).count();
        let white = a.chunks(4).filter(|p| p == &[255, 255, 255, 255]).count();
        println!(
            "n={n:5}  {ms:6.1} ms  bytes distintos={diff}  blancos={white}  {:?}",
            small.buffer_limits()
        );
    }
}
