//! The elements that show an image of the program's: an image, and a surface that it draws.

use super::{Element, Kind};
use crate::Rect;
use crate::color::{Color, ColorDescription};
use crate::display::{ImageKey, ImageKind};

impl Element {
    /// The whole of an image of colors, drawn as it is.
    pub fn image(image: ImageKey) -> Self {
        let kind = Kind::Image {
            image,
            part: Rect::new(0.0, 0.0, 1.0, 1.0),
            kind: ImageKind::Color,
            color: Color::WHITE,
            description: ColorDescription::SRGB,
        };
        Self::of(kind)
    }

    /// A surface that the program draws into `image` and moves through with the pointer
    /// ([`Kind::Surface`]).
    pub fn surface(image: ImageKey) -> Self {
        Self::of(Kind::Surface {
            image,
            description: ColorDescription::SRGB,
        })
    }

    /// The element, an image or a surface, the numbers of whose image mean what `description` says;
    /// sRGB's ([`ColorDescription::SRGB`]) without it. A renderer that cannot show another one yet
    /// draws it as sRGB's, and says so. Nothing changes for another element.
    #[must_use]
    pub fn described(mut self, description: ColorDescription) -> Self {
        if let Kind::Image {
            description: held, ..
        }
        | Kind::Surface {
            description: held, ..
        } = &mut self.kind
        {
            *held = description;
        }
        self
    }
}
