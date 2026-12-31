//! The images that the host makes and the guest draws into.

use uwui_types::color::ColorDescription;

/// A size in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Size {
    /// The width.
    pub width: u32,
    /// The height.
    pub height: u32,
}

/// The format of an image, whose numbers are written as they are: no conversion is Vulkan's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Format {
    /// `VK_FORMAT_R8G8B8A8_UNORM`.
    Rgba8,
    /// `VK_FORMAT_B8G8R8A8_UNORM`.
    Bgra8,
}

/// What a color was when it was multiplied by its alpha.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Alpha {
    /// Encoded by its curve, *then* multiplied: version 1's.
    MultipliesEncoded,
    /// In proportion to light, then multiplied, then encoded.
    MultipliesLinear,
}

/// What the guest's images are made with, for one [`Format`]: Vulkan's own numbers, which the host adds
/// to what it needs itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageNeeds {
    /// `VkImageUsageFlags`.
    pub usage: u32,
    /// `VkImageCreateFlags`.
    pub flags: u32,
    /// Each `VkFormat` in which the guest sees the image, for `VkImageFormatListCreateInfo`.
    pub view_formats: Vec<i32>,
}

/// The two or three images that a target's frames go round, by a number above those of the target's sets
/// before. A new size, a new scale or a new device is a new set. Once a frame is drawn into a new set,
/// those of the set before that do not show yet never do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ImageSet(pub u64);

/// What an image holds when it is handed over, which is its layout too.
///
/// The guest gives it back in `VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL`, whatever it was handed in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[expect(
    clippy::exhaustive_enums,
    reason = "an image holds what the guest last drew, or nothing"
)]
pub enum Contents {
    /// Nothing, in `VK_IMAGE_LAYOUT_UNDEFINED`: the first time, and the first after any fault.
    Undefined,
    /// The last frame that the guest drew into this very image, in
    /// `VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL`.
    Kept,
}

/// An image that the host hands over for one frame: of two dimensions, one level, one layer and one
/// sample, read by nothing any more, and owned by the queue family lent.
#[derive(Clone, Debug, PartialEq)]
pub struct LentImage {
    /// The `VkImage`.
    pub image: u64,
    /// The set that it is of.
    pub set: ImageSet,
    /// Its size.
    pub size: Size,
    /// How many of its pixels make a logical one, each way.
    pub scale: f64,
    /// Its format.
    pub format: Format,
    /// What its numbers mean: sRGB's in version 1.
    pub color: ColorDescription,
    /// How its colors are multiplied: [`Alpha::MultipliesEncoded`] in version 1.
    pub alpha: Alpha,
    /// What it holds.
    pub contents: Contents,
}
