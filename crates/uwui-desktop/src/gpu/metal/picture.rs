//! What a window would show, drawn without one: into a texture of the device's own, which the program
//! then reads. A test draws one picture where it fails, seldom more: each opens Metal anew, and keeps
//! nothing.

use std::ptr::NonNull;
use std::rc::Rc;

use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTLBlitCommandEncoder, MTLBuffer, MTLCommandBuffer, MTLCommandEncoder, MTLCommandQueue,
    MTLDevice, MTLOrigin, MTLPixelFormat, MTLResourceOptions, MTLSize, MTLStorageMode, MTLTexture,
    MTLTextureDescriptor, MTLTextureUsage,
};
use uwui::display::DisplayList;
use uwui::text::Fonts;
use uwui_render::metal::{DrawContext, LentDevice, Target, TargetFormat, UiRenderer};

use super::super::{GpuError, Preference, error};
use super::open::{Frame, Open};
use super::preferred;

/// The bytes of a pixel.
const PIXEL: usize = 4;

/// The widest and the highest texture of every GPU that macOS 15 runs on: Metal ends a program that asks
/// for a greater one.
const GREATEST: u32 = 16384;

/// How long the GPU is waited for: longer than the system takes to end the work of one that hangs.
const LONGEST: std::time::Duration = std::time::Duration::from_secs(15);

/// Draws `list`, laid out with `fonts`, over a clear image of `size`, then `person` over it: its pixels,
/// row after row from the top, each its red, green, blue and alpha, encoded as sRGB.
pub(in crate::gpu) fn picture(
    fonts: &Fonts,
    list: &DisplayList,
    person: Option<&DisplayList>,
    size: [u32; 2],
) -> Result<Vec<u8>, GpuError> {
    if size.iter().any(|&side| side > GREATEST) {
        let [width, height] = size;
        return Err(GpuError(format!(
            "Metal draws no image of {width} × {height}"
        )));
    }
    autoreleasepool(|_| {
        let gpu = preferred(Preference::from_env())
            .ok_or_else(|| GpuError("no GPU of this Mac draws with Metal".to_owned()))?;
        let open = Open::new(gpu)?;
        let paper = Paper::new(&open, size)
            .ok_or_else(|| GpuError("the picture's memory cannot be had".to_owned()))?;
        paper.draw(&open, fonts, list, person)
    })
}

/// A texture to draw into, and the memory that the program reads its pixels from. The commands that name
/// them retain them until the GPU has ended them.
struct Paper {
    size: [u32; 2],
    texture: Retained<ProtocolObject<dyn MTLTexture>>,
    pixels: Retained<ProtocolObject<dyn MTLBuffer>>,
}

impl Paper {
    fn new(open: &Open, size: [u32; 2]) -> Option<Self> {
        let [width, height] = size.map(|side| side as usize);
        let described = MTLTextureDescriptor::new();
        described.setPixelFormat(MTLPixelFormat::BGRA8Unorm);
        // SAFETY: a size within what every device gives.
        unsafe {
            described.setWidth(width);
            described.setHeight(height);
        }
        described.setUsage(MTLTextureUsage::RenderTarget);
        described.setStorageMode(MTLStorageMode::Private);
        Some(Self {
            size,
            texture: open.device.newTextureWithDescriptor(&described)?,
            pixels: open.device.newBufferWithLength_options(
                width * height * PIXEL,
                MTLResourceOptions::StorageModeShared,
            )?,
        })
    }

    /// Draws the lists in the device's first frame, waits for the GPU, and reads what it drew.
    fn draw(
        &self,
        open: &Open,
        fonts: &Fonts,
        list: &DisplayList,
        person: Option<&DisplayList>,
    ) -> Result<Vec<u8>, GpuError> {
        let lent = LentDevice {
            device: NonNull::from(&*open.device).cast(),
        };
        // SAFETY: the device is live, held by `open`, which outlives the renderer. The one command buffer
        // retains what it uses.
        let mut renderer = unsafe { UiRenderer::new(&lent, TargetFormat::Bgra8Unorm) }
            .map_err(|cause| error("the interface's renderer cannot be made", cause))?;
        let commands = open
            .queue
            .commandBuffer()
            .ok_or_else(|| GpuError("Metal gives no commands for the picture".to_owned()))?;
        let frame = Frame {
            number: open.begin(),
            commands,
            failed: Rc::default(),
        };
        let context = DrawContext {
            commands: NonNull::from(&*frame.commands).cast(),
            frame: frame.number,
            finished: open.finished(),
        };
        for (list, fresh) in [(Some(list), true), (person, false)] {
            let Some(list) = list else { continue };
            let target = Target {
                texture: NonNull::from(&*self.texture).cast(),
                fresh,
            };
            // SAFETY: the command buffer is of the device's queue, not committed, without an encoder open,
            // and is committed below or never. The texture is the device's, of the renderer's format, made
            // to be drawn into; the command buffer retains it.
            unsafe { renderer.draw(&context, fonts, list, |_| None, &target) }
                .map_err(|cause| error("the picture cannot be drawn whole", cause))?;
        }
        self.copy(&frame.commands)?;
        let failed = Rc::clone(&frame.failed);
        open.commit(frame);
        if !open.falls_to(0, LONGEST) || failed.get() {
            return Err(GpuError("the GPU did not draw the picture".to_owned()));
        }
        Ok(self.read())
    }

    /// Records the copy of the texture's pixels into the memory that the program reads.
    fn copy(&self, commands: &ProtocolObject<dyn MTLCommandBuffer>) -> Result<(), GpuError> {
        let [width, height] = self.size.map(|side| side as usize);
        let copy = commands
            .blitCommandEncoder()
            .ok_or_else(|| GpuError("Metal gives no copy of the picture".to_owned()))?;
        // SAFETY: the texture is of that size, and the buffer holds its pixels, row after row; the command
        // buffer retains both.
        unsafe {
            copy.copyFromTexture_sourceSlice_sourceLevel_sourceOrigin_sourceSize_toBuffer_destinationOffset_destinationBytesPerRow_destinationBytesPerImage(
                &self.texture,
                0,
                0,
                MTLOrigin { x: 0, y: 0, z: 0 },
                MTLSize {
                    width,
                    height,
                    depth: 1,
                },
                &self.pixels,
                0,
                width * PIXEL,
                width * height * PIXEL,
            );
        }
        copy.endEncoding();
        Ok(())
    }

    /// The pixels, once the GPU has ended the commands that copied them.
    fn read(&self) -> Vec<u8> {
        let [width, height] = self.size.map(|side| side as usize);
        let held = self.pixels.contents().cast::<u8>().as_ptr();
        // SAFETY: the buffer holds that many bytes, all written by the GPU, which has ended; nothing else
        // reaches them.
        let held = unsafe { std::slice::from_raw_parts(held, width * height * PIXEL) };
        let mut pixels = held.to_vec();
        for pixel in pixels.as_chunks_mut::<PIXEL>().0 {
            pixel.swap(0, 2);
        }
        pixels
    }
}
