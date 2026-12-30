//! The words of a window: its sides, its edges, the margins of its frame, and what a point of it is.
//! The interface that draws a window's frame and the layer that opens windows on a platform speak of
//! them alike.

/// The whole logical pixels on each side of a window between its edge and its image's: the
/// margins of a frame that uwui draws, which hold its shadow and the edges that resize it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[allow(clippy::exhaustive_structs, reason = "a window has four sides")]
pub struct Margins {
    /// Above the window.
    pub top: u32,
    /// Below it.
    pub bottom: u32,
    /// On its left.
    pub left: u32,
    /// On its right.
    pub right: u32,
}

/// The sides of a window that touch another window or its display's side, by a tiling of the
/// compositor's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[allow(clippy::exhaustive_structs, reason = "a window has four sides")]
pub struct Tiled {
    /// The top side.
    pub top: bool,
    /// The bottom side.
    pub bottom: bool,
    /// The left side.
    pub left: bool,
    /// The right side.
    pub right: bool,
}

/// An edge of a window, a side or a corner, by which a press resizes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[allow(
    clippy::exhaustive_enums,
    reason = "a rectangle has four sides and four corners"
)]
pub enum Edge {
    /// The top side.
    Top,
    /// The bottom side.
    Bottom,
    /// The left side.
    Left,
    /// The right side.
    Right,
    /// The top left corner.
    TopLeft,
    /// The top right corner.
    TopRight,
    /// The bottom left corner.
    BottomLeft,
    /// The bottom right corner.
    BottomRight,
}

/// A button of a window's bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum WindowButton {
    /// Minimizes the window.
    Minimize,
    /// Maximizes the window, or restores it while it is maximized.
    Maximize,
    /// Asks the window closed.
    Close,
}

/// The buttons of a window's bar and their places: those at the start of its line, the left where the interface reads from left
/// to right, then those at its end, each side in its order along the line. A button that neither side holds is not shown. The
/// default is uwui's own order: minimize, maximize, then close, at the end.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct WindowButtons {
    start: Vec<WindowButton>,
    end: Vec<WindowButton>,
}

impl WindowButtons {
    /// `start` at the bar's start and `end` at its end. A button given twice keeps its first place.
    pub fn new(
        start: impl IntoIterator<Item = WindowButton>,
        end: impl IntoIterator<Item = WindowButton>,
    ) -> Self {
        let mut buttons = Self {
            start: Vec::new(),
            end: Vec::new(),
        };
        for button in start {
            if !buttons.start.contains(&button) {
                buttons.start.push(button);
            }
        }
        for button in end {
            if !buttons.start.contains(&button) && !buttons.end.contains(&button) {
                buttons.end.push(button);
            }
        }
        buttons
    }

    /// Those at the start of the bar's line.
    #[must_use]
    pub fn start(&self) -> &[WindowButton] {
        &self.start
    }

    /// Those at its end.
    #[must_use]
    pub fn end(&self) -> &[WindowButton] {
        &self.end
    }
}

impl Default for WindowButtons {
    fn default() -> Self {
        use WindowButton::{Close, Maximize, Minimize};
        Self::new([], [Minimize, Maximize, Close])
    }
}

/// What a point of a window is, for the platform: the interface's, which a press there reaches, or
/// a part of the window's frame, which the platform acts on, or neither, which the host lets through
/// (`uwui::tree::Ui::point_kind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PointKind {
    /// Not the interface's: a click there goes to what lies beneath a window that lets it, or a
    /// drop.
    Through,
    /// The interface's: what it draws there, or what takes the pointer there.
    Interface,
    /// The bar's caption, where no element takes the pointer: a drag moves the window.
    Caption,
    /// A button of the bar: the interface's, which draws it and asks what it does, but named to the
    /// platform, which shows its own help there, as Windows its Snap Layouts on the button of
    /// maximizing.
    Button(WindowButton),
    /// An edge of the frame, which resizes the window.
    Edge(Edge),
}

#[cfg(test)]
mod tests {
    use super::WindowButton::{Close, Maximize, Minimize};
    use super::WindowButtons;

    #[test]
    fn a_button_has_one_place_its_first() {
        let buttons = WindowButtons::new([Close, Close], [Minimize, Close, Minimize, Maximize]);
        assert_eq!(buttons.start(), [Close]);
        assert_eq!(buttons.end(), [Minimize, Maximize]);
    }
}
