//! Text in every writing system, without a GPU (`docs/adr/0136-the-interfaces-text.md`): fonts
//! loaded from their bytes and named in stacks, text shaped, put in order and broken
//! into lines, cut with an ellipsis to its box, hit at a point, its carets and selections; glyphs
//! rasterized by swash; laid-out text kept within a budget. What a text for a person is, a message or a
//! literal ([`Text`]), and the [`Locale`] that it is written by.
//!
//! A text is laid out with [`Fonts::lay_out`], in a [`TextStyle`] and a [`TextBounds`], at a scale
//! of the screen. The [`TextLayout`] gives its lines and its glyph runs, each glyph placed at a
//! whole pixel with a [`GlyphKey`] that names its image, which a [`GlyphRasterizer`] draws.
//!
//! ```
//! use uwui::text::{Fonts, GlyphRasterizer, StyledText, TextBounds, TextStyle};
//!
//! let mut fonts = Fonts::new();
//! let families = fonts.register(std::fs::read("tests/fonts/NotoSans.ttf")?)?;
//! let style = TextStyle::new(families, 14.0);
//! // A label of one line, 100 logical pixels wide, on a screen of scale 2.
//! let text = StyledText::new("Every panel can be docked", &style);
//! let label = fonts.lay_out(text, 2.0, TextBounds::line(100.0));
//! assert!(label.shown().ends_with('…'));
//! assert!(label.width() <= 200.0);
//!
//! let mut rasterizer = GlyphRasterizer::new();
//! for glyph in label.runs().flat_map(|run| run.placed()) {
//!     // The image goes at (glyph.x + image.left, glyph.y - image.top).
//!     let _image = rasterizer.rasterize(&fonts, glyph.key, 1024)?;
//! }
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

mod cache;
mod caret;
mod fake;
mod fonts;
mod layout;
mod locale;
mod message;
mod paragraph;
mod raster;
mod selection;
mod shaping;
mod style;

pub(crate) use cache::ShownText;
pub use cache::{TEXT_CACHE_BUDGET, TextCache};
#[doc(hidden)]
pub use fake::is_message as is_message_of_tests;
pub(crate) use fonts::FontBytes;
pub use fonts::{FontError, FontId, Fonts};
pub use layout::{Glyph, GlyphRun, PlacedGlyph, TextLayout, TextLine, TextParagraph};
pub(crate) use locale::{Decimal, widened};
pub use locale::{Locale, LocaleError};
#[doc(hidden)]
pub use message::Source;
pub use message::{Argument, Text, literal};
pub use raster::{
    GlyphImage, GlyphKey, GlyphPixels, GlyphRasterizer, GlyphTooLarge, Representation,
    SUBPIXEL_POSITIONS,
};
pub use selection::{Affinity, TextMove, TextPiece, TextPosition, TextSelection};
pub use style::{Alignment, Direction, StyledText, TextBounds, TextStyle};
pub(crate) use style::{NotFinite, TextStyleDeclaration};
