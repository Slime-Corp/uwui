//! What a layout holds: the children of its splits and its floating panels.

use super::Node;

/// A child of a split, and its share of the split's length.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Share {
    /// Its share of the split's length, from 0 to 1.
    pub share: f32,
    /// What it holds.
    pub node: Node,
}

impl Share {
    /// `node`, on `share` of the split's length, from 0 to 1.
    pub fn new(share: f32, node: Node) -> Self {
        Self { share, node }
    }
}

/// A panel that floats over the window, in a layer of its own ([`Place::Floating`](crate::tree::Place::Floating)).
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Floating {
    /// Its key.
    pub panel: String,
    /// Where its top left corner stands, in logical pixels of the window.
    pub origin: [f32; 2],
    /// Its width and height, in logical pixels; `[0.0, 0.0]` for a panel yet to be placed, which
    /// the dock places as it builds it ([`Dock::build`](super::Dock::build)).
    pub size: [f32; 2],
}

impl Floating {
    /// `panel`, its top left corner at `origin`, of `size`, in logical pixels of the window.
    pub fn new(panel: impl Into<String>, origin: [f32; 2], size: [f32; 2]) -> Self {
        Self {
            panel: panel.into(),
            origin,
            size,
        }
    }
}
