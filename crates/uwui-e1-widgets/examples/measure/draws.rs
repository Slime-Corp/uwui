//! The renderer's part of a frame, into a target of the window's size.

use std::time::Duration;

use slime_app::{InterfaceImage, InterfaceRenderer};
use slime_gfx::{Gpu, RenderTarget, TextureFormat};
use uwui::display::DisplayList;
use uwui::tree::Ui;

use crate::timed;

const FORMAT: TextureFormat = TextureFormat::Rgba8UnormSrgb;

pub struct Draws {
    gpu: Gpu,
    renderer: InterfaceRenderer,
    target: RenderTarget,
}

impl Draws {
    pub fn new([width, height]: [u32; 2]) -> Self {
        let gpu = Gpu::new().expect("a GPU");
        let renderer = InterfaceRenderer::new(&gpu, FORMAT).expect("a renderer");
        let target = gpu
            .create_render_target("measured", width, height, FORMAT)
            .expect("a target");
        Self {
            gpu,
            renderer,
            target,
        }
    }

    /// Draws `list`, the GPU idle before; gives the CPU's time and the items that the canvas draws.
    pub fn draw(&mut self, ui: &Ui, list: &DisplayList) -> (Duration, usize) {
        let none = |_| None::<InterfaceImage<'_>>;
        let (drawn, took) = timed(|| {
            self.renderer
                .draw(&self.gpu, ui.fonts(), list, none, &self.target)
                .expect("drawn")
        });
        self.gpu.wait_idle().expect("the GPU's end");
        (took, drawn.canvas.items)
    }
}
