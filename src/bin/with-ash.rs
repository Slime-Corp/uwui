//! The same in Vulkan alone. A trial: what it opens is let go by the process's end.
// SAFETY, for the whole file: one thread, one frame in flight, each waited for before the next.
use ash::vk;
use std::time::{Duration, Instant};
use wgpu_cost_trial::*;
static EARLY: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
struct G { tl: Option<(ash::khr::timeline_semaphore::Device, vk::Semaphore, std::cell::Cell<u64>)>, _entry: ash::Entry, _instance: ash::Instance, d: ash::Device, queue: vk::Queue, image: vk::Image, pass: vk::RenderPass, fb: vk::Framebuffer, layout: vk::PipelineLayout, pipeline: vk::Pipeline, set: vk::DescriptorSet, mapped: *mut u8, out: vk::Buffer, out_mapped: *mut u8, pool: vk::CommandPool, cmd: vk::CommandBuffer, fence: vk::Fence }
impl G {
    unsafe fn begin(&self) { unsafe {
        self.d.reset_command_pool(self.pool, Default::default()).unwrap();
        self.d.begin_command_buffer(self.cmd, &vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT)).unwrap();
    } }
    unsafe fn submit(&self) { unsafe {
        self.d.end_command_buffer(self.cmd).unwrap();
        if let Some((_, sem, v)) = &self.tl {
            v.set(v.get() + 1);
            let (values, sems, cmds) = ([v.get()], [*sem], [self.cmd]);
            let mut t = vk::TimelineSemaphoreSubmitInfo::default().signal_semaphore_values(&values);
            self.d.queue_submit(self.queue, &[vk::SubmitInfo::default().command_buffers(&cmds).signal_semaphores(&sems).push_next(&mut t)], vk::Fence::null()).unwrap();
            return;
        }
        self.d.queue_submit(self.queue, &[vk::SubmitInfo::default().command_buffers(&[self.cmd])], self.fence).unwrap();
    } }
    unsafe fn wait(&self) { unsafe {
        if let Some((ext, sem, v)) = &self.tl {
            let (values, sems) = ([v.get()], [*sem]);
            while ext.wait_semaphores(&vk::SemaphoreWaitInfo::default().semaphores(&sems).values(&values), 5_000_000_000).is_err() { EARLY.fetch_add(1, std::sync::atomic::Ordering::Relaxed); }
            return;
        }
        self.d.wait_for_fences(&[self.fence], true, u64::MAX).unwrap();
        self.d.reset_fences(&[self.fence]).unwrap();
    } }
}
impl Gpu for G {
    fn frame(&mut self, items: &[f32]) -> Duration { unsafe {
        let t = Instant::now();
        std::ptr::copy_nonoverlapping(items.as_ptr().cast::<u8>(), self.mapped, BYTES);
        self.begin();
        let area = vk::Rect2D { offset: Default::default(), extent: vk::Extent2D { width: W, height: H } };
        let clear = [vk::ClearValue { color: vk::ClearColorValue { float32: [0.0, 0.0, 0.0, 1.0] } }];
        self.d.cmd_begin_render_pass(self.cmd, &vk::RenderPassBeginInfo::default().render_pass(self.pass).framebuffer(self.fb).render_area(area).clear_values(&clear), vk::SubpassContents::INLINE);
        self.d.cmd_bind_pipeline(self.cmd, vk::PipelineBindPoint::GRAPHICS, self.pipeline);
        let n = (ITEMS / DRAWS) as u32;
        for i in 0..DRAWS {
            let [x, y, w, h] = scissor(i);
            self.d.cmd_bind_descriptor_sets(self.cmd, vk::PipelineBindPoint::GRAPHICS, self.layout, 0, &[self.set], &[]);
            self.d.cmd_set_scissor(self.cmd, 0, &[vk::Rect2D { offset: vk::Offset2D { x: x as i32, y: y as i32 }, extent: vk::Extent2D { width: w, height: h } }]);
            self.d.cmd_draw(self.cmd, 4, n, 0, i as u32 * n);
        }
        self.d.cmd_end_render_pass(self.cmd);
        self.submit();
        let submitted = t.elapsed();
        self.wait();
        submitted
    } }
    fn pixels(&mut self) -> Vec<u8> { unsafe {
        self.begin();
        let region = vk::BufferImageCopy::default().image_subresource(vk::ImageSubresourceLayers { aspect_mask: vk::ImageAspectFlags::COLOR, mip_level: 0, base_array_layer: 0, layer_count: 1 }).image_extent(vk::Extent3D { width: W, height: H, depth: 1 });
        self.d.cmd_copy_image_to_buffer(self.cmd, self.image, vk::ImageLayout::TRANSFER_SRC_OPTIMAL, self.out, &[region]);
        self.submit();
        self.wait();
        std::slice::from_raw_parts(self.out_mapped, (W * H * 4) as usize).to_vec()
    } }
}
fn open() -> (Box<dyn Gpu>, String) { unsafe {
    let entry = ash::Entry::load().unwrap();
    let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_1);
    let instance = entry.create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None).unwrap();
    let want = if std::env::var_os("LOW").is_none() { vk::PhysicalDeviceType::DISCRETE_GPU } else { vk::PhysicalDeviceType::INTEGRATED_GPU };
    let all = instance.enumerate_physical_devices().unwrap();
    let physical = *all.iter().find(|p| instance.get_physical_device_properties(**p).device_type == want).unwrap_or(&all[0]);
    let name = instance.get_physical_device_properties(physical).device_name_as_c_str().unwrap().to_string_lossy().into_owned();
    let family = instance.get_physical_device_queue_family_properties(physical).iter().position(|f| f.queue_flags.contains(vk::QueueFlags::GRAPHICS)).unwrap() as u32;
    let queues = [vk::DeviceQueueCreateInfo::default().queue_family_index(family).queue_priorities(&[1.0])];
    let timeline = std::env::args().any(|a| a == "timeline") || std::env::var_os("TL").is_some();
    let names = [ash::khr::timeline_semaphore::NAME.as_ptr()];
    let mut feature = vk::PhysicalDeviceTimelineSemaphoreFeatures::default().timeline_semaphore(true);
    let mut info = vk::DeviceCreateInfo::default().queue_create_infos(&queues);
    if timeline { info = info.enabled_extension_names(&names).push_next(&mut feature); }
    let d = instance.create_device(physical, &info, None).unwrap();
    let queue = d.get_device_queue(family, 0);
    if let Some(kind) = std::env::args().skip_while(|a| a != "timeline").nth(1) {
        // The driver alone: does a wait on a timeline semaphore end before its time?
        let ns = if kind == "max" { u64::MAX } else { 5_000_000_000 };
        let ext = ash::khr::timeline_semaphore::Device::new(&instance, &d);
        let mut kind_info = vk::SemaphoreTypeCreateInfo::default().semaphore_type(vk::SemaphoreType::TIMELINE);
        let sem = d.create_semaphore(&vk::SemaphoreCreateInfo::default().push_next(&mut kind_info), None).unwrap();
        let (mut early, mut shortest) = (0, f64::MAX);
        for v in 1..=200u64 {
            let values = [v];
            let sems = [sem];
            let mut t = vk::TimelineSemaphoreSubmitInfo::default().signal_semaphore_values(&values);
            // Signalled 2 ms later by the processor, so that the wait must last.
            let s = ext.clone();
            let _ = &mut t;
            let h = std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(2)); s.signal_semaphore(&vk::SemaphoreSignalInfo::default().semaphore(sem).value(v)).unwrap(); });
            let from = Instant::now();
            let r = ext.wait_semaphores(&vk::SemaphoreWaitInfo::default().semaphores(&sems).values(&values), ns);
            if r.is_err() { early += 1; shortest = shortest.min(from.elapsed().as_secs_f64() * 1e3); }
            h.join().unwrap();
        }
        println!("timeline {kind}: {early} of 200 waits ended early{}", if early > 0 { format!(", the soonest after {shortest:.3} ms") } else { String::new() });
        std::process::exit(0);
    }
    let memory = instance.get_physical_device_memory_properties(physical);
    let alloc = |need: vk::MemoryRequirements, flags: vk::MemoryPropertyFlags| {
        let kind = |f: vk::MemoryPropertyFlags| (0..memory.memory_type_count).find(|i| need.memory_type_bits & (1 << i) != 0 && memory.memory_types[*i as usize].property_flags.contains(f));
        let i = kind(flags | vk::MemoryPropertyFlags::DEVICE_LOCAL).or(kind(flags)).unwrap();
        d.allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(need.size).memory_type_index(i), None).unwrap()
    };
    let format = vk::Format::R8G8B8A8_UNORM;
    let image = d.create_image(&vk::ImageCreateInfo::default().image_type(vk::ImageType::TYPE_2D).format(format).extent(vk::Extent3D { width: W, height: H, depth: 1 }).mip_levels(1).array_layers(1).samples(vk::SampleCountFlags::TYPE_1).usage(vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_SRC), None).unwrap();
    d.bind_image_memory(image, alloc(d.get_image_memory_requirements(image), vk::MemoryPropertyFlags::DEVICE_LOCAL), 0).unwrap();
    let range = vk::ImageSubresourceRange { aspect_mask: vk::ImageAspectFlags::COLOR, base_mip_level: 0, level_count: 1, base_array_layer: 0, layer_count: 1 };
    let view = d.create_image_view(&vk::ImageViewCreateInfo::default().image(image).view_type(vk::ImageViewType::TYPE_2D).format(format).subresource_range(range), None).unwrap();
    let host = vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
    let buffer = |size: u64, usage, flags| {
        let b = d.create_buffer(&vk::BufferCreateInfo::default().size(size).usage(usage), None).unwrap();
        let m = alloc(d.get_buffer_memory_requirements(b), flags);
        d.bind_buffer_memory(b, m, 0).unwrap();
        (b, d.map_memory(m, 0, vk::WHOLE_SIZE, Default::default()).unwrap().cast::<u8>())
    };
    let (items, mapped) = buffer(BYTES as u64, vk::BufferUsageFlags::STORAGE_BUFFER, host);
    let image_asked = std::env::args().any(|a| a == "image");
    let (out, out_mapped) = buffer(if image_asked { u64::from(W * H * 4) } else { 4 }, vk::BufferUsageFlags::TRANSFER_DST, host);
    let attachments = [vk::AttachmentDescription::default().format(format).samples(vk::SampleCountFlags::TYPE_1).load_op(vk::AttachmentLoadOp::CLEAR).store_op(vk::AttachmentStoreOp::STORE).final_layout(vk::ImageLayout::TRANSFER_SRC_OPTIMAL)];
    let refs = [vk::AttachmentReference { attachment: 0, layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL }];
    let subpasses = [vk::SubpassDescription::default().color_attachments(&refs)];
    let pass = d.create_render_pass(&vk::RenderPassCreateInfo::default().attachments(&attachments).subpasses(&subpasses), None).unwrap();
    let views = [view];
    let fb = d.create_framebuffer(&vk::FramebufferCreateInfo::default().render_pass(pass).attachments(&views).width(W).height(H).layers(1), None).unwrap();
    let bindings = [vk::DescriptorSetLayoutBinding::default().binding(0).descriptor_type(vk::DescriptorType::STORAGE_BUFFER).descriptor_count(1).stage_flags(vk::ShaderStageFlags::VERTEX)];
    let sets = [d.create_descriptor_set_layout(&vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings), None).unwrap()];
    let layout = d.create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default().set_layouts(&sets), None).unwrap();
    let sizes = [vk::DescriptorPoolSize { ty: vk::DescriptorType::STORAGE_BUFFER, descriptor_count: 1 }];
    let dpool = d.create_descriptor_pool(&vk::DescriptorPoolCreateInfo::default().max_sets(1).pool_sizes(&sizes), None).unwrap();
    let set = d.allocate_descriptor_sets(&vk::DescriptorSetAllocateInfo::default().descriptor_pool(dpool).set_layouts(&sets)).unwrap()[0];
    let info = [vk::DescriptorBufferInfo { buffer: items, offset: 0, range: vk::WHOLE_SIZE }];
    d.update_descriptor_sets(&[vk::WriteDescriptorSet::default().dst_set(set).dst_binding(0).descriptor_type(vk::DescriptorType::STORAGE_BUFFER).buffer_info(&info)], &[]);
    let words = ash::util::read_spv(&mut std::io::Cursor::new(include_bytes!(concat!(env!("OUT_DIR"), "/shader.spv")))).unwrap();
    let module = d.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&words), None).unwrap();
    let stages = [vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::VERTEX).module(module).name(c"vs"), vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::FRAGMENT).module(module).name(c"fs")];
    let vertex = vk::PipelineVertexInputStateCreateInfo::default();
    let assembly = vk::PipelineInputAssemblyStateCreateInfo::default().topology(vk::PrimitiveTopology::TRIANGLE_STRIP);
    let viewports = [vk::Viewport { x: 0.0, y: 0.0, width: W as f32, height: H as f32, min_depth: 0.0, max_depth: 1.0 }];
    let viewport = vk::PipelineViewportStateCreateInfo::default().viewports(&viewports).scissor_count(1);
    let raster = vk::PipelineRasterizationStateCreateInfo::default().line_width(1.0);
    let samples = vk::PipelineMultisampleStateCreateInfo::default().rasterization_samples(vk::SampleCountFlags::TYPE_1);
    let (one, inv) = (vk::BlendFactor::ONE, vk::BlendFactor::ONE_MINUS_SRC_ALPHA);
    let blends = [vk::PipelineColorBlendAttachmentState::default().blend_enable(true).src_color_blend_factor(one).dst_color_blend_factor(inv).src_alpha_blend_factor(one).dst_alpha_blend_factor(inv).color_write_mask(vk::ColorComponentFlags::RGBA)];
    let blend = vk::PipelineColorBlendStateCreateInfo::default().attachments(&blends);
    let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&[vk::DynamicState::SCISSOR]);
    let pipeline = d.create_graphics_pipelines(vk::PipelineCache::null(), &[vk::GraphicsPipelineCreateInfo::default().stages(&stages).vertex_input_state(&vertex).input_assembly_state(&assembly).viewport_state(&viewport).rasterization_state(&raster).multisample_state(&samples).color_blend_state(&blend).dynamic_state(&dynamic).layout(layout).render_pass(pass)], None).unwrap()[0];
    let pool = d.create_command_pool(&vk::CommandPoolCreateInfo::default().queue_family_index(family), None).unwrap();
    let cmd = d.allocate_command_buffers(&vk::CommandBufferAllocateInfo::default().command_pool(pool).command_buffer_count(1)).unwrap()[0];
    let fence = d.create_fence(&Default::default(), None).unwrap();
    let tl = std::env::var_os("TL").map(|_| {
        let ext = ash::khr::timeline_semaphore::Device::new(&instance, &d);
        let mut kind = vk::SemaphoreTypeCreateInfo::default().semaphore_type(vk::SemaphoreType::TIMELINE);
        (ext, d.create_semaphore(&vk::SemaphoreCreateInfo::default().push_next(&mut kind), None).unwrap(), std::cell::Cell::new(0))
    });
    (Box::new(G { tl, _entry: entry, _instance: instance, d, queue, image, pass, fb, layout, pipeline, set, mapped, out, out_mapped, pool, cmd, fence }), name)
} }
fn main() { run("vulkan", open); println!("  early={}", EARLY.load(std::sync::atomic::Ordering::Relaxed)); }
