//! What a window would show, drawn without one: into an image of the device's own, which the program
//! then reads. A test draws one picture where it fails, seldom more: each opens Direct3D anew, and keeps
//! nothing.

use std::ffi::c_void;
use std::mem::ManuallyDrop;
use std::rc::Rc;

use uwui::display::DisplayList;
use uwui::text::Fonts;
use uwui_render::d3d12::{DrawContext, Target, TargetFormat};
use windows::Win32::Graphics::Direct3D12::{
    D3D12_CLEAR_VALUE, D3D12_CLEAR_VALUE_0, D3D12_HEAP_FLAG_NONE, D3D12_HEAP_PROPERTIES,
    D3D12_HEAP_TYPE, D3D12_HEAP_TYPE_DEFAULT, D3D12_HEAP_TYPE_READBACK,
    D3D12_PLACED_SUBRESOURCE_FOOTPRINT, D3D12_RANGE, D3D12_RESOURCE_DESC,
    D3D12_RESOURCE_DIMENSION_BUFFER, D3D12_RESOURCE_DIMENSION_TEXTURE2D,
    D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET, D3D12_RESOURCE_STATE_COPY_DEST,
    D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_RENDER_TARGET, D3D12_RESOURCE_STATES,
    D3D12_TEXTURE_COPY_LOCATION, D3D12_TEXTURE_COPY_LOCATION_0,
    D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT, D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
    D3D12_TEXTURE_LAYOUT_ROW_MAJOR, ID3D12Resource,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::core::{Interface, Result};

use super::super::{GpuError, LAST_PATIENCE, Preference, error};
use super::open::Open;
use super::{Device, Instance};

/// The bytes of a pixel.
const PIXEL: usize = 4;

/// Draws `list`, laid out with `fonts`, over a fresh image of `size`, then `person` over it: its pixels,
/// row after row from the top, each its red, green, blue and alpha, encoded as sRGB.
pub(in crate::gpu) fn picture(
    fonts: &Fonts,
    list: &DisplayList,
    person: Option<&DisplayList>,
    size: [u32; 2],
) -> std::result::Result<Vec<u8>, GpuError> {
    let mut device = Device::new(Instance::new()?, Preference::from_env(), false)?;
    let open = Rc::clone(&device.open);
    let paper = Paper::new(&open, size, cleared_with(list))
        .map_err(|cause| error("the picture's memory cannot be had", cause))?;
    let read = paper.draw(&mut device, fonts, list, person);
    if !open.done() {
        // A GPU that never answers may still use them, until the process ends.
        std::mem::forget(paper);
    }
    read
}

/// The color that the renderer clears a fresh image with to draw `list` ([`Target::fresh`]).
fn cleared_with(list: &DisplayList) -> [f32; 4] {
    list.window()
        .map_or([0.0, 0.0, 0.0, 1.0], |window| window.background.to_srgb())
}

/// An image to draw into, and the memory that the program reads its pixels from.
struct Paper {
    open: Rc<Open>,
    size: [u32; 2],
    image: ID3D12Resource,
    pixels: ID3D12Resource,
    /// Where the image's rows are in `pixels`: each starts at a multiple of 256 bytes.
    rows: D3D12_PLACED_SUBRESOURCE_FOOTPRINT,
}

impl Paper {
    fn new(open: &Rc<Open>, size: [u32; 2], cleared: [f32; 4]) -> Result<Self> {
        let one_sample = DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        };
        let described = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Width: u64::from(size[0]),
            Height: size[1],
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: one_sample,
            Flags: D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,
            ..D3D12_RESOURCE_DESC::default()
        };
        // Direct3D clears faster to a color that it was told as the image was made.
        let clear = D3D12_CLEAR_VALUE {
            Format: described.Format,
            Anonymous: D3D12_CLEAR_VALUE_0 { Color: cleared },
        };
        let image = made(
            open,
            D3D12_HEAP_TYPE_DEFAULT,
            &described,
            D3D12_RESOURCE_STATE_RENDER_TARGET,
            Some(&clear),
        )?;
        let mut rows = D3D12_PLACED_SUBRESOURCE_FOOTPRINT::default();
        let mut length = 0;
        // SAFETY: the device is live, the description is that of the image that it just made, and the two
        // results are written for the call.
        unsafe {
            open.device.GetCopyableFootprints(
                &described,
                0,
                1,
                0,
                Some(&mut rows),
                None,
                None,
                Some(&mut length),
            );
        }
        let described = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            Width: length,
            Height: 1,
            DepthOrArraySize: 1,
            MipLevels: 1,
            SampleDesc: one_sample,
            Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
            ..D3D12_RESOURCE_DESC::default()
        };
        let pixels = made(
            open,
            D3D12_HEAP_TYPE_READBACK,
            &described,
            D3D12_RESOURCE_STATE_COPY_DEST,
            None,
        )?;
        Ok(Self {
            open: Rc::clone(open),
            size,
            image,
            pixels,
            rows,
        })
    }

    /// Draws the lists in the device's next frame, waits for the GPU, and reads what it drew.
    fn draw(
        &self,
        device: &mut Device,
        fonts: &Fonts,
        list: &DisplayList,
        person: Option<&DisplayList>,
    ) -> std::result::Result<Vec<u8>, GpuError> {
        let open = &self.open;
        let failed = |cause: windows::core::Error| error("the picture cannot be drawn", cause);
        let late = || GpuError("the GPU did not draw the picture in time".to_owned());
        let frame = open.begin().map_err(failed)?.ok_or_else(late)?;
        let context = DrawContext {
            commands: open.commands.as_raw(),
            frame,
            finished: open.passed(),
        };
        for (list, fresh) in [(Some(list), true), (person, false)] {
            let Some(list) = list else { continue };
            let target = Target {
                resource: self.image.as_raw(),
                format: TargetFormat::Bgra8Unorm,
                fresh,
            };
            // SAFETY: the commands are the device's, being recorded, and submitted in this frame or never.
            // The image is the device's, of this format, made in the state of a target; it outlives the
            // frame, which `picture` waits for.
            unsafe {
                device
                    .renderer
                    .draw(&context, fonts, list, |_| None, &target)
            }
            .map_err(|cause| error("the picture cannot be drawn whole", cause))?;
        }
        self.copy();
        open.submit(frame, false).map_err(failed)?;
        if !open.reached(frame, LAST_PATIENCE).map_err(failed)? {
            return Err(late());
        }
        self.read().map_err(failed)
    }

    /// Records the copy of the image's pixels into the memory that the program reads.
    fn copy(&self) {
        let from = D3D12_TEXTURE_COPY_LOCATION {
            pResource: ManuallyDrop::new(Some(self.image.clone())),
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                SubresourceIndex: 0,
            },
        };
        let to = D3D12_TEXTURE_COPY_LOCATION {
            pResource: ManuallyDrop::new(Some(self.pixels.clone())),
            Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                PlacedFootprint: self.rows,
            },
        };
        // SAFETY: a frame is being recorded, and the image is in the state that the renderer left it in, a
        // target's. The buffer holds its rows, as the footprint says, and both outlive the frame.
        unsafe {
            self.open.turn(
                &self.image,
                D3D12_RESOURCE_STATE_RENDER_TARGET,
                D3D12_RESOURCE_STATE_COPY_SOURCE,
            );
            self.open
                .commands
                .CopyTextureRegion(&to, 0, 0, 0, &from, None);
        }
        for end in [from, to] {
            drop(ManuallyDrop::into_inner(end.pResource));
        }
    }

    /// The pixels, once the GPU has finished the frame that copied them.
    fn read(&self) -> Result<Vec<u8>> {
        let [width, height] = self.size.map(|side| side as usize);
        let apart = self.rows.Footprint.RowPitch as usize;
        let mut mapped: *mut c_void = std::ptr::null_mut();
        let mut pixels = Vec::with_capacity(width * height * PIXEL);
        // SAFETY: the buffer is of memory that the program reaches, and holds the image's rows, `apart`
        // bytes apart, which the GPU has written and writes no more. The program writes nothing there.
        unsafe {
            self.pixels.Map(0, None, Some(&mut mapped))?;
            for row in 0..height {
                let row = mapped.cast::<u8>().add(row * apart);
                pixels.extend_from_slice(std::slice::from_raw_parts(row, width * PIXEL));
            }
            self.pixels.Unmap(0, Some(&D3D12_RANGE::default()));
        }
        for pixel in pixels.as_chunks_mut::<PIXEL>().0 {
            pixel.swap(0, 2);
        }
        Ok(pixels)
    }
}

/// The resource that `described` says, on the device of `open`, in memory of the kind `kind`, in the
/// state `state`; `clear`, the color that a target is cleared to.
fn made(
    open: &Open,
    kind: D3D12_HEAP_TYPE,
    described: &D3D12_RESOURCE_DESC,
    state: D3D12_RESOURCE_STATES,
    clear: Option<&D3D12_CLEAR_VALUE>,
) -> Result<ID3D12Resource> {
    let memory = D3D12_HEAP_PROPERTIES {
        Type: kind,
        ..D3D12_HEAP_PROPERTIES::default()
    };
    let mut resource = None;
    // SAFETY: the device is live, the descriptions live for the call, and the resource goes to its one
    // owner.
    unsafe {
        open.device.CreateCommittedResource(
            &memory,
            D3D12_HEAP_FLAG_NONE,
            described,
            state,
            clear.map(std::ptr::from_ref),
            &mut resource,
        )
    }?;
    Ok(resource.expect("Direct3D gives what it says that it made"))
}
