//! What a window shows, as pixels.

use std::fs::File;
use std::io::{self, BufWriter};
use std::path::Path;

/// What a window showed at one frame, drawn as its host draws it.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Picture {
    /// Its width and its height, in pixels.
    pub size: [u32; 2],
    /// Its pixels, row after row from the top, each its red, green, blue and alpha, encoded as sRGB.
    pub pixels: Vec<u8>,
}

impl Picture {
    /// The picture of `size` whose pixels are `pixels`.
    ///
    /// # Panics
    ///
    /// Where they are not four bytes for each of its pixels.
    pub fn new(size: [u32; 2], pixels: Vec<u8>) -> Self {
        let [width, height] = size.map(|side| side as usize);
        assert_eq!(
            pixels.len(),
            width * height * 4,
            "a picture of {width} x {height} has four bytes a pixel"
        );
        Self { size, pixels }
    }

    /// Writes it at `path`, as a PNG.
    ///
    /// # Errors
    ///
    /// Where the file cannot be written.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let [width, height] = self.size;
        let mut encoder = png::Encoder::new(BufWriter::new(File::create(path)?), width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(&self.pixels)?;
        writer.finish()?;
        Ok(())
    }
}

impl std::fmt::Debug for Picture {
    /// Its size alone: its pixels would fill a failure's message.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Picture")
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}
