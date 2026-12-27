use std::time::{Duration, Instant};
use wgpu_cost_trial::*;
static PARTS: std::sync::Mutex<[Vec<f64>; 4]> = std::sync::Mutex::new([Vec::new(), Vec::new(), Vec::new(), Vec::new()]);
static EARLY: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
struct G { belt: Option<wgpu::util::StagingBelt>, device: wgpu::Device, queue: wgpu::Queue, target: wgpu::Texture, view: wgpu::TextureView, buffer: wgpu::Buffer, group: wgpu::BindGroup, pipeline: wgpu::RenderPipeline }
impl Gpu for G {
    fn frame(&mut self, items: &[f32]) -> Duration {
        let t = Instant::now();
        // SAFETY: `f32`s seen as bytes.
        let bytes = unsafe { std::slice::from_raw_parts(items.as_ptr().cast::<u8>(), BYTES) };
        if let Some(belt) = &mut self.belt { let _ = belt; } else { self.queue.write_buffer(&self.buffer, 0, bytes); }
        let written = t.elapsed();
        let mut encoder = self.device.create_command_encoder(&Default::default());
        if let Some(belt) = &mut self.belt {
            belt.write_buffer(&mut encoder, &self.buffer, 0, wgpu::BufferSize::new(BYTES as u64).unwrap()).copy_from_slice(bytes);
            belt.finish();
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &self.view, depth_slice: None, resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            let n = (ITEMS / DRAWS) as u32;
            for d in 0..DRAWS {
                let [x, y, w, h] = scissor(d);
                pass.set_bind_group(0, &self.group, &[]);
                pass.set_scissor_rect(x, y, w, h);
                pass.draw(0..4, d as u32 * n..(d as u32 + 1) * n);
            }
        }
        let encoded = t.elapsed();
        let commands = encoder.finish();
        let finished = t.elapsed();
        self.queue.submit([commands]);
        let submitted = t.elapsed();
        {
            let us = |a: Duration, b: Duration| (b - a).as_secs_f64() * 1e6;
            let mut p = PARTS.lock().unwrap();
            for (i, v) in [us(Duration::ZERO, written), us(written, encoded), us(encoded, finished), us(finished, submitted)].into_iter().enumerate() { p[i].push(v); }
        }
        // WAIT=max asks wgpu to wait with no limit; the default asks 5 s, and asks again.
        if std::env::var_os("WAITMAX").is_some() {
            self.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        } else {
            let mut early = 0;
            while self.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: Some(Duration::from_secs(5)) }).is_err() { early += 1; }
            if early > 0 { EARLY.fetch_add(early, std::sync::atomic::Ordering::Relaxed); }
        }
        if let Some(belt) = &mut self.belt { belt.recall(); let _ = self.device.poll(wgpu::PollType::Poll); }
        submitted
    }
    fn pixels(&mut self) -> Vec<u8> {
        let size = u64::from(W * H * 4);
        let out = self.device.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(self.target.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &out, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(W * 4), rows_per_image: None } }, self.target.size());
        self.queue.submit([encoder.finish()]);
        out.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
        self.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        out.slice(..).get_mapped_range().unwrap().to_vec()
    }
}
fn open() -> (Box<dyn Gpu>, String) {
    let mut d = wgpu::InstanceDescriptor::new_without_display_handle();
    d.backends = wgpu::Backends::VULKAN;
    d.flags = wgpu::InstanceFlags::from_build_config();
    let instance = wgpu::Instance::new(d);
    let high = std::env::var_os("LOW").is_none();
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: if high { wgpu::PowerPreference::HighPerformance } else { wgpu::PowerPreference::LowPower }, ..Default::default() })).unwrap();
    let hint = if std::env::var_os("PERF").is_some() { wgpu::MemoryHints::Performance } else { wgpu::MemoryHints::MemoryUsage };
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor { required_limits: adapter.limits(), memory_hints: hint, ..Default::default() })).unwrap();
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let target = device.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: W, height: H, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC, view_formats: &[] });
    let view = target.create_view(&Default::default());
    let buffer = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: BYTES as u64, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(include_str!("../shader.wgsl").into()) });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: None, layout: None,
        vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
        primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
        depth_stencil: None, multisample: Default::default(),
        fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs"), compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })] }),
        multiview_mask: None, cache: None,
    });
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &pipeline.get_bind_group_layout(0), entries: &[wgpu::BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() }] });
    let name = adapter.get_info().name;
    (Box::new(G { belt: std::env::var_os("BELT").map(|_| wgpu::util::StagingBelt::new(device.clone(), 1 << 20)), device, queue, target, view, buffer, group, pipeline }), name)
}
fn main() { run("wgpu", open); println!("  early={} median us: write, record, finish, submit = {:?}", EARLY.load(std::sync::atomic::Ordering::Relaxed),
        PARTS.lock().unwrap().iter().map(|v| { let mut v = v.clone(); v.sort_by(f64::total_cmp); v[v.len() / 2] as u32 }).collect::<Vec<_>>()); }
