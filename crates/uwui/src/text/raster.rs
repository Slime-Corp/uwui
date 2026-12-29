//! Glyphs rasterized into images.

use swash::scale::image::{Content, Image};
use swash::scale::outline::Outline;
use swash::scale::{Render, ScaleContext, Source, StrikeWith};
use swash::zeno::{Format, Mask, Origin, Scratch, Vector};

use super::fonts::{FontId, Fonts};

/// How many positions between two pixels a glyph's origin is rasterized at, across the line: a
/// glyph whose origin falls at 10.3 pixels is drawn from pixel 10 with the image of the second
/// position, a quarter of a pixel in. More positions space glyphs more evenly, and hold more
/// images of each glyph.
pub const SUBPIXEL_POSITIONS: u8 = 4;

/// What a glyph's image holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Representation {
    /// How much of each pixel the glyph covers, one byte per pixel, drawn in the text's color.
    Coverage,
    /// The glyph's own colors, four bytes per pixel, as an emoji has them.
    Color,
}

/// What names a glyph's image: its face, its index there, its size, the position between two
/// pixels that its origin falls at, and its representation. Two glyphs with the same key have the
/// same image, which the renderer keeps once.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GlyphKey {
    font: FontId,
    glyph: u16,
    /// The size's bits: sizes that differ by any amount are other keys.
    size: u32,
    subpixel: u8,
    representation: Representation,
}

impl GlyphKey {
    /// The key of the glyph `glyph` of `font` at `size` pixels, whose origin falls at `x`, and the
    /// whole pixel that holds the origin.
    pub(crate) fn at(
        font: FontId,
        glyph: u32,
        size: f32,
        x: f32,
        representation: Representation,
    ) -> (Self, i32) {
        let whole = x.floor();
        let steps = f32::from(SUBPIXEL_POSITIONS);
        // A fraction that rounds to a whole pixel falls on the next one.
        let mut subpixel = ((x - whole) * steps).round();
        let mut pixel = whole as i32;
        if subpixel >= steps {
            subpixel = 0.0;
            pixel += 1;
        }
        let key = Self {
            font,
            // OpenType numbers glyphs in 16 bits.
            glyph: u16::try_from(glyph).unwrap_or(0),
            size: size.to_bits(),
            subpixel: subpixel as u8,
            representation,
        };
        (key, pixel)
    }

    /// The glyph's face.
    pub fn font(&self) -> FontId {
        self.font
    }

    /// The glyph's index in its face.
    pub fn glyph(&self) -> u16 {
        self.glyph
    }

    /// The size, in pixels.
    pub fn size(&self) -> f32 {
        f32::from_bits(self.size)
    }

    /// The position between two pixels that the origin falls at, from 0, on the pixel, to
    /// [`SUBPIXEL_POSITIONS`] − 1.
    pub fn subpixel(&self) -> u8 {
        self.subpixel
    }

    /// What its image holds.
    pub fn representation(&self) -> Representation {
        self.representation
    }
}

/// A glyph's image: its pixels, and where they go from the glyph's origin on its baseline, the
/// pixel that [`PlacedGlyph`](super::PlacedGlyph) gives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GlyphImage {
    /// The columns from the origin to the image's left edge, negative to its left.
    pub left: i32,
    /// The rows from the baseline up to the image's top edge.
    pub top: i32,
    /// The width in pixels.
    pub width: u32,
    /// The height in pixels.
    pub height: u32,
    /// The pixels, row by row from the top.
    pub pixels: GlyphPixels,
}

/// The pixels of a glyph's image.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum GlyphPixels {
    /// A byte of coverage per pixel, 0 for none to 255 for whole.
    Coverage(Vec<u8>),
    /// Four bytes per pixel: red, green, blue and alpha, the colors not multiplied by the alpha.
    Color(Vec<u8>),
}

/// A glyph whose image would be larger than its caller holds: of a text of a great size, or of a
/// font whose bytes are damaged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlyphTooLarge;

impl std::fmt::Display for GlyphTooLarge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the glyph's image is larger than what holds it")
    }
}

impl std::error::Error for GlyphTooLarge {}

/// Rasterizes glyphs into images, without hinting: their outlines filled with antialiasing, or
/// their color bitmaps and layers. It keeps what it learns of each face from one glyph to the next.
pub struct GlyphRasterizer {
    context: ScaleContext,
    outline: Outline,
    scratch: Scratch,
}

impl GlyphRasterizer {
    /// A rasterizer that knows no face yet.
    pub fn new() -> Self {
        Self {
            context: ScaleContext::new(),
            outline: Outline::new(),
            scratch: Scratch::new(),
        }
    }

    /// The image of the glyph that `key` names, a face of `fonts`, of at most `longest` pixels a
    /// side. None for a glyph that draws nothing, as a space or any of a size of zero or below, or
    /// that its face cannot draw as the key asks. A glyph of a color face that has no colors of its
    /// own is drawn as coverage, even when the key asks for color.
    ///
    /// # Errors
    ///
    /// [`GlyphTooLarge`] if its image would pass `longest`, known before an outline is filled: a
    /// damaged font can ask for one that takes minutes to fill.
    ///
    /// # Panics
    ///
    /// If the key's face was not given by `fonts`.
    pub fn rasterize(
        &mut self,
        fonts: &Fonts,
        key: GlyphKey,
        longest: u32,
    ) -> Result<Option<GlyphImage>, GlyphTooLarge> {
        // Of zero, swash would take the font's own units, some hundreds of pixels.
        if key.size() <= 0.0 {
            return Ok(None);
        }
        let face = fonts.face(key.font);
        let Some(font) = swash::FontRef::from_index(face.data.data(), face.index as usize) else {
            return Ok(None);
        };
        let mut scaler = self
            .context
            // Keyed by the font's bytes and index, unique across fonts, so that swash finds what it
            // learnt of the face: a `FontRef` made again takes a new key each time.
            .builder_with_id(font, [face.data.id(), u64::from(face.index)])
            .size(key.size())
            .hint(false)
            .normalized_coords(face.coords.iter())
            .build();
        let subpixel = f32::from(key.subpixel) / f32::from(SUBPIXEL_POSITIONS);
        let offset = Vector::new(subpixel, 0.0);
        // What is not a number is not within either.
        let fits = |width: f32, height: f32| width <= longest as f32 && height <= longest as f32;
        let outline = &mut self.outline;
        let mut image = Image::new();
        let of_colors = key.representation == Representation::Color;
        let drawn = if of_colors && scaler.scale_color_outline_into(key.glyph, outline) {
            let bounds = outline.bounds();
            if !fits(bounds.width(), bounds.height()) {
                return Err(GlyphTooLarge);
            }
            Render::new(&[Source::ColorOutline(0)])
                .format(Format::Alpha)
                .offset(offset)
                .render_into(&mut scaler, key.glyph, &mut image)
        } else {
            false
        };
        // swash does not say a bitmap's size before it decodes it (docs/debt.md).
        let drawn = drawn
            || of_colors
                && scaler.scale_color_bitmap_into(key.glyph, StrikeWith::BestFit, &mut image);
        if !drawn {
            if !scaler.scale_outline_into(key.glyph, outline) {
                return Ok(None);
            }
            let bounds = outline.bounds();
            if !fits(bounds.width(), bounds.height()) {
                return Err(GlyphTooLarge);
            }
            image.clear();
            image.placement = Mask::with_scratch(outline.path(), &mut self.scratch)
                .format(Format::Alpha)
                .origin(Origin::BottomLeft)
                .offset(offset)
                .render_offset(offset)
                .inspect(|format, width, height| {
                    image.data.resize(format.buffer_size(width, height), 0);
                })
                .render_into(&mut image.data, None);
            image.content = Content::Mask;
        }
        let (width, height) = (image.placement.width, image.placement.height);
        if width == 0 || height == 0 {
            return Ok(None);
        }
        // The pixels that its edges touch may be one more than its outline is wide.
        if width > longest || height > longest {
            return Err(GlyphTooLarge);
        }
        let pixels = match image.content {
            Content::Mask => GlyphPixels::Coverage(image.data),
            Content::Color => GlyphPixels::Color(image.data),
            // Not asked for: `Format::Alpha` gives no subpixel masks.
            Content::SubpixelMask => return Ok(None),
        };
        Ok(Some(GlyphImage {
            left: image.placement.left,
            top: image.placement.top,
            width,
            height,
            pixels,
        }))
    }
}

impl Default for GlyphRasterizer {
    fn default() -> Self {
        Self::new()
    }
}
