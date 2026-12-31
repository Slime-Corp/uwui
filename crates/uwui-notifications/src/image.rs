//! The image that a notification shows.

use std::fmt;
use std::sync::Arc;

/// The longest side that every system takes, and more than any shows.
const LONGEST: u32 = 256;

/// The image that a notification shows beside its text: who writes, or what it is about. Its clones share its pixels.
#[derive(Clone, PartialEq, Eq)]
pub struct Image {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) pixels: Arc<[u8]>,
}

impl Image {
    /// An image of `width` by `height` pixels, 256 a side at most, from `pixels`: row by row from the top, four bytes for each, its
    /// red, green and blue in sRGB, then its opacity, by which the colours are not multiplied.
    ///
    /// # Errors
    ///
    /// When a side is none or too long, or `pixels` are not as many as the sides say.
    pub fn new(width: u32, height: u32, pixels: impl Into<Arc<[u8]>>) -> Result<Self, ImageError> {
        let pixels = pixels.into();
        let sides = 1..=LONGEST;
        if !sides.contains(&width) || !sides.contains(&height) {
            return Err(ImageError::Side { width, height });
        }
        let bytes = width as usize * height as usize * 4;
        if pixels.len() != bytes {
            return Err(ImageError::Length {
                given: pixels.len(),
                bytes,
            });
        }
        Ok(Self {
            width,
            height,
            pixels,
        })
    }
}

impl fmt::Debug for Image {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Image({} by {})", self.width, self.height)
    }
}

/// Pixels that make no [`Image`].
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ImageError {
    /// A side is none, or longer than a system takes.
    #[error("an image of {width} by {height} pixels: a notification's has 1 to {LONGEST} a side")]
    #[non_exhaustive]
    Side {
        /// The pixels of a row.
        width: u32,
        /// The rows.
        height: u32,
    },
    /// The pixels are not as many as the sides say.
    #[error("{given} bytes for an image of {bytes}: each pixel has four")]
    #[non_exhaustive]
    Length {
        /// The bytes given.
        given: usize,
        /// The bytes that its sides ask.
        bytes: usize,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_image_that_no_system_takes_is_refused() {
        assert!(Image::new(1, 1, [0; 4]).is_ok());
        assert!(Image::new(256, 256, vec![0; 256 * 256 * 4]).is_ok());
        for (width, height) in [(0, 1), (1, 0), (257, 1), (1, u32::MAX)] {
            let refused = Image::new(width, height, [0; 4]);
            assert_eq!(refused, Err(ImageError::Side { width, height }));
        }
        for given in [0, 4, 11, 13] {
            let refused = Image::new(3, 1, vec![0; given]);
            assert_eq!(refused, Err(ImageError::Length { given, bytes: 12 }));
        }
    }
}
