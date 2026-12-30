//! What a window would show, drawn without one: into an image of the device's own, which the program
//! then reads. A test draws one picture where it fails, seldom more: each opens Vulkan anew, and keeps
//! nothing.

use std::collections::VecDeque;
use std::rc::Rc;

use ash::vk::{self, Handle};
use uwui::display::DisplayList;
use uwui::text::Fonts;
use uwui_render::vulkan::{DrawContext, Target, TargetFormat, UiRenderer};

use super::super::{GpuError, LAST_PATIENCE, PATIENCE, Preference, error};
use super::choice::Candidate;
use super::instance::Instance;
use super::open::{Chosen, Open};
use super::validation::Heard;
use super::{ARRIVED, DRAWN, Gpu, Use, renderer, turn};

/// The picture's format: every GPU of Vulkan draws into it, and it is in the order of its bytes that is
/// given back.
const FORMAT: (vk::Format, TargetFormat) = (vk::Format::R8G8B8A8_UNORM, TargetFormat::Rgba8Unorm);

/// The bytes of a pixel.
const PIXEL: u64 = 4;

/// Drawn, and read from: a copy waits for what was drawn.
const COPIED: Use = Use {
    layout: vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
    access: vk::AccessFlags::TRANSFER_READ,
    stage: vk::PipelineStageFlags::TRANSFER,
};

/// Draws `list`, laid out with `fonts`, over a clear image of `size`, then `person` over it: its pixels,
/// row after row from the top, each its red, green, blue and alpha, encoded as sRGB.
pub(in crate::gpu) fn picture(
    fonts: &Fonts,
    list: &DisplayList,
    person: Option<&DisplayList>,
    size: [u32; 2],
) -> Result<Vec<u8>, GpuError> {
    drawn(Heard::default(), fonts, list, person, size)
}

/// As [`picture`], the validation layer counting its messages in `heard`.
pub(super) fn drawn(
    heard: Heard,
    fonts: &Fonts,
    list: &DisplayList,
    person: Option<&DisplayList>,
    size: [u32; 2],
) -> Result<Vec<u8>, GpuError> {
    let instance = Instance::windowless(heard)?;
    let open = Open::new(&instance, &chosen(&instance, size)?)?;
    let paper = Paper::new(&open, size)?;
    // SAFETY: the device is held here, and the renderer dropped below once the GPU has finished its one
    // frame, or never.
    let mut renderer = unsafe { renderer(&open, FORMAT.1) }?;
    let read = paper.draw(&mut renderer, fonts, list, person);
    if open.done_with(open.last(), &mut VecDeque::new()) {
        return read;
    }
    // A GPU that never answers may still use them, until the process ends.
    std::mem::forget((renderer, paper, open));
    read
}

/// The GPU that draws a picture of `size`: the first of those that the windows would prefer.
fn chosen(instance: &Rc<Instance>, size: [u32; 2]) -> Result<Chosen, GpuError> {
    let functions = &instance.functions;
    // SAFETY: the instance is live, and the call only reads what its GPUs are.
    let found = unsafe { functions.enumerate_physical_devices() }
        .map_err(|cause| error("the GPUs cannot be listed", cause))?;
    let gpus: Vec<_> = found
        .into_iter()
        .filter_map(|physical| Gpu::read(instance, physical))
        .collect();
    let candidates: Vec<_> = gpus
        .iter()
        .map(|gpu| Candidate {
            kind: gpu.kind,
            conformant: gpu.conformant,
        })
        .collect();
    let chosen = Preference::from_env().first(&candidates, |at| {
        let physical = gpus[at].physical;
        // SAFETY: the GPU is the instance's, and the calls only read what it is.
        let (families, limits) = unsafe {
            (
                functions.get_physical_device_queue_family_properties(physical),
                functions.get_physical_device_properties(physical).limits,
            )
        };
        if size
            .iter()
            .any(|&side| side > limits.max_image_dimension2_d)
        {
            return None;
        }
        let family = families
            .iter()
            .position(|each| each.queue_flags.contains(vk::QueueFlags::GRAPHICS))?;
        Some(Chosen {
            physical,
            family: u32::try_from(family).expect("a GPU has few families of queues"),
            maintained: false,
            shows: false,
        })
    });
    chosen.ok_or_else(|| {
        let [width, height] = size;
        GpuError(format!(
            "no GPU draws an image of {width} × {height} with Vulkan 1.1, of the {} found",
            gpus.len()
        ))
    })
}

/// An image to draw into, and the memory that the program reads its pixels from.
struct Paper {
    open: Rc<Open>,
    size: [u32; 2],
    image: vk::Image,
    image_memory: vk::DeviceMemory,
    pixels: vk::Buffer,
    pixels_memory: vk::DeviceMemory,
}

impl Paper {
    fn new(open: &Rc<Open>, size: [u32; 2]) -> Result<Self, GpuError> {
        // What is made before a failure is destroyed as this value is dropped.
        let mut paper = Self {
            open: Rc::clone(open),
            size,
            image: vk::Image::null(),
            image_memory: vk::DeviceMemory::null(),
            pixels: vk::Buffer::null(),
            pixels_memory: vk::DeviceMemory::null(),
        };
        paper
            .make()
            .map_err(|cause| error("the picture's memory cannot be had", cause))?;
        Ok(paper)
    }

    fn make(&mut self) -> Result<(), vk::Result> {
        let functions = &self.open.functions;
        let [width, height] = self.size;
        let image = vk::ImageCreateInfo::default()
            .image_type(vk::ImageType::TYPE_2D)
            .format(FORMAT.0)
            .extent(vk::Extent3D {
                width,
                height,
                depth: 1,
            })
            .mip_levels(1)
            .array_layers(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_SRC);
        let pixels = vk::BufferCreateInfo::default()
            .size(self.bytes())
            .usage(vk::BufferUsageFlags::TRANSFER_DST);
        let reached =
            vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
        // SAFETY: the device is live, and every one makes such an image, no larger than its GPU's
        // greatest, and such a buffer. Each is given memory of its own, once, of a size and a type that it
        // asks for.
        unsafe {
            self.image = functions.create_image(&image, None)?;
            let needs = functions.get_image_memory_requirements(self.image);
            self.image_memory = self.memory(needs, vk::MemoryPropertyFlags::empty())?;
            functions.bind_image_memory(self.image, self.image_memory, 0)?;
            self.pixels = functions.create_buffer(&pixels, None)?;
            let needs = functions.get_buffer_memory_requirements(self.pixels);
            self.pixels_memory = self.memory(needs, reached)?;
            functions.bind_buffer_memory(self.pixels, self.pixels_memory, 0)
        }
    }

    /// Memory that `needs` asks for, of the first type that has `properties`.
    fn memory(
        &self,
        needs: vk::MemoryRequirements,
        properties: vk::MemoryPropertyFlags,
    ) -> Result<vk::DeviceMemory, vk::Result> {
        let open = &self.open;
        // SAFETY: the GPU is the instance's, and the call only reads what it is.
        let offered = unsafe {
            open.instance
                .functions
                .get_physical_device_memory_properties(open.physical)
        };
        let place = offered
            .memory_types_as_slice()
            .iter()
            .enumerate()
            .position(|(place, each)| {
                needs.memory_type_bits & (1 << place) != 0
                    && each.property_flags.contains(properties)
            })
            .ok_or(vk::Result::ERROR_FEATURE_NOT_PRESENT)?;
        let info = vk::MemoryAllocateInfo::default()
            .allocation_size(needs.size)
            .memory_type_index(
                u32::try_from(place).expect("Vulkan has 32 types of memory at most"),
            );
        // SAFETY: the device is live, and the type is one of its GPU's.
        unsafe { open.functions.allocate_memory(&info, None) }
    }

    /// The bytes of its pixels.
    fn bytes(&self) -> u64 {
        let [width, height] = self.size.map(u64::from);
        width * height * PIXEL
    }

    /// Draws the lists in the device's next frame, waits for the GPU, and reads what it drew.
    fn draw(
        &self,
        renderer: &mut UiRenderer,
        fonts: &Fonts,
        list: &DisplayList,
        person: Option<&DisplayList>,
    ) -> Result<Vec<u8>, GpuError> {
        let open = &self.open;
        let failed = |cause: vk::Result| error("the picture cannot be drawn", cause);
        let late = || GpuError("the GPU did not draw the picture in time".to_owned());
        let slot = open.next(PATIENCE).map_err(failed)?.ok_or_else(late)?;
        let (frame, commands) = (open.begin(), slot.commands);
        slot.record(&open.functions).map_err(failed)?;
        turn(&open.functions, commands, self.image, ARRIVED, DRAWN);
        let [width, height] = self.size;
        let context = DrawContext {
            commands: commands.as_raw(),
            frame,
            finished: open.finished(),
        };
        for (list, fresh) in [(Some(list), true), (person, false)] {
            let Some(list) = list else { continue };
            let target = Target {
                image: self.image.as_raw(),
                format: FORMAT.1,
                width,
                height,
                samples: 1,
                fresh,
            };
            // SAFETY: the commands are the device's, being recorded outside a pass, and submitted in this
            // frame or never. The image is the device's, made with this format, this size and one sample
            // as an attachment of color, in the layout of one; it outlives the frame, which `drawn` waits
            // for.
            unsafe { renderer.draw(&context, fonts, list, |_| None, &target) }
                .map_err(|cause| error("the picture cannot be drawn whole", cause))?;
        }
        turn(&open.functions, commands, self.image, DRAWN, COPIED);
        self.copy(commands);
        // SAFETY: the command buffer is being recorded, outside a pass.
        unsafe { open.functions.end_command_buffer(commands) }.map_err(failed)?;
        open.submit(frame, None, None, false).map_err(failed)?;
        if !open.finish(frame, LAST_PATIENCE).map_err(failed)? {
            return Err(late());
        }
        self.read().map_err(failed)
    }

    /// Records the copy of the image's pixels into the memory that the program reads.
    fn copy(&self, commands: vk::CommandBuffer) {
        let functions = &self.open.functions;
        let [width, height] = self.size;
        let whole = [vk::BufferImageCopy::default()
            .image_subresource(vk::ImageSubresourceLayers {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                mip_level: 0,
                base_array_layer: 0,
                layer_count: 1,
            })
            .image_extent(vk::Extent3D {
                width,
                height,
                depth: 1,
            })];
        let to_the_program = [vk::MemoryBarrier::default()
            .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
            .dst_access_mask(vk::AccessFlags::HOST_READ)];
        // SAFETY: the command buffer is being recorded, outside a pass. The image is in the layout named,
        // the buffer holds its pixels, and both outlive the frame.
        unsafe {
            functions.cmd_copy_image_to_buffer(
                commands,
                self.image,
                COPIED.layout,
                self.pixels,
                &whole,
            );
            functions.cmd_pipeline_barrier(
                commands,
                vk::PipelineStageFlags::TRANSFER,
                vk::PipelineStageFlags::HOST,
                vk::DependencyFlags::empty(),
                &to_the_program,
                &[],
                &[],
            );
        }
    }

    /// The pixels, once the GPU has finished the frame that copied them.
    fn read(&self) -> Result<Vec<u8>, vk::Result> {
        let functions = &self.open.functions;
        let length =
            usize::try_from(self.bytes()).map_err(|_| vk::Result::ERROR_OUT_OF_HOST_MEMORY)?;
        // SAFETY: the memory is one that the program reaches, not mapped yet, and holds that many bytes,
        // which the GPU has written, made visible to the program and writes no more.
        unsafe {
            let mapped = functions.map_memory(
                self.pixels_memory,
                0,
                vk::WHOLE_SIZE,
                vk::MemoryMapFlags::empty(),
            )?;
            let pixels = std::slice::from_raw_parts(mapped.cast::<u8>(), length).to_vec();
            functions.unmap_memory(self.pixels_memory);
            Ok(pixels)
        }
    }
}

impl Drop for Paper {
    fn drop(&mut self) {
        let functions = &self.open.functions;
        // SAFETY: the GPU uses them no more, or `drawn` keeps this value from being dropped. Each is
        // destroyed once, and those never made are null, which Vulkan ignores.
        unsafe {
            functions.destroy_image(self.image, None);
            functions.free_memory(self.image_memory, None);
            functions.destroy_buffer(self.pixels, None);
            functions.free_memory(self.pixels_memory, None);
        }
    }
}
