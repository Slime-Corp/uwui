//! The rectangle that the framework speaks in.

/// A rectangle: its top left corner and its size, y down, as `uwui-render`'s canvas and its image
/// parts give theirs (`docs/adr/0139-text-drawn-and-the-display-list.md`). In pixels of the screen,
/// unless what holds it says otherwise.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[allow(
    clippy::exhaustive_structs,
    reason = "a rectangle is a corner and a size"
)]
pub struct Rect {
    /// Its left edge.
    pub x: f32,
    /// Its top edge.
    pub y: f32,
    /// Its width.
    pub width: f32,
    /// Its height.
    pub height: f32,
}

impl Rect {
    /// The rectangle of `width` × `height` whose top left corner is (`x`, `y`).
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// It `along` and down from where it is.
    pub(crate) fn moved(self, [along, down]: [f32; 2]) -> Self {
        Self::new(self.x + along, self.y + down, self.width, self.height)
    }

    /// It in pixels of the screen at `scale` pixels a logical pixel, from logical pixels.
    pub(crate) fn scaled(self, scale: f32) -> Self {
        Self::new(
            self.x * scale,
            self.y * scale,
            self.width * scale,
            self.height * scale,
        )
    }
}
