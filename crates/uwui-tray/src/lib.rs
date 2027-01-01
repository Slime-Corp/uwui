#![doc = include_str!("../README.md")]
// A public enumeration may gain cases, and a public structure fields, without breaking a program.
#![warn(clippy::exhaustive_enums, clippy::exhaustive_structs)]

#[cfg(target_os = "linux")]
mod linux;
#[cfg(not(any(target_os = "linux", windows)))]
mod none;
#[cfg_attr(
    not(any(target_os = "linux", windows)),
    allow(dead_code, reason = "this crate shows nothing there")
)]
mod shown;
#[cfg(windows)]
mod windows;

use std::cell::Cell;
use std::rc::Rc;

#[cfg(target_os = "linux")]
use linux as platform;
#[cfg(not(any(target_os = "linux", windows)))]
use none as platform;
use uwui_system::{ActivationToken, System, plain};
#[cfg(windows)]
use windows as platform;

pub use uwui_system::{Image, ImageError};

/// The most images of an icon: what the densities of a person's displays ask for, and together less than a message of the bus holds.
const IMAGES: usize = 8;

/// The most lines of a menu, more than a person reads.
const LINES: usize = 64;

/// The most characters of a menu's line and of the program's name.
const LABEL: usize = 200;

/// The most that Windows shows of a tooltip, in UTF-16's units.
const TOOLTIP: usize = 127;

/// A program's icon in the tray: its image, its tooltip and its menu.
///
/// ```
/// use uwui_tray::{Entry, Icon, Image};
///
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let square = |side: u32| Image::new(side, side, [46, 160, 100, 255].repeat((side * side) as usize));
/// let icon = Icon::new(square(16)?)
///     .image(square(32)?)
///     .tooltip("Notes: 3 to do")
///     .entry(Entry::new("open", "Open"))
///     .entry(Entry::new("quiet", "Do not disturb").checked(false))
///     .separator()
///     .entry(Entry::new("quit", "Quit"));
/// # Ok(())
/// # }
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Icon {
    images: Vec<Image>,
    tooltip: String,
    /// None for a separator.
    lines: Vec<Option<Entry>>,
}

/// A line of the icon's menu that a person may choose.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    name: String,
    label: String,
    enabled: bool,
    checked: Option<bool>,
}

impl Entry {
    /// An entry that reads `label`, which [`Press::entry`] calls `name`.
    #[must_use]
    pub fn new(name: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            label: plain(&label.into(), LABEL, |_| false),
            enabled: true,
            checked: None,
        }
    }

    /// Shows a mark beside it, or the place of one, as an entry that turns something on and off.
    #[must_use]
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = Some(checked);
        self
    }

    /// Shows it greyed, nothing that a person may choose.
    #[must_use]
    pub fn disabled(mut self) -> Self {
        self.enabled = false;
        self
    }
}

impl Icon {
    /// An icon that shows `image`, square as the tray's places are, without a tooltip nor a menu.
    #[must_use]
    pub fn new(image: Image) -> Self {
        Self {
            images: vec![image],
            tooltip: String::new(),
            lines: Vec::new(),
        }
    }

    /// Adds the same `image` in another size, eight in all at most: the system shows the one nearest to what it needs, 16 to 48 pixels
    /// a side most often, and scales it otherwise.
    #[must_use]
    pub fn image(mut self, image: Image) -> Self {
        self.images.push(image);
        self
    }

    /// Says `text` as the person rests the pointer on it, on one line, of which the system shows the beginning. Without one, the
    /// program's name.
    #[must_use]
    pub fn tooltip(mut self, text: impl Into<String>) -> Self {
        self.tooltip = text.into();
        self
    }

    /// Adds `entry` at the end of the menu, which holds 64 lines at most.
    ///
    /// Some desktops open the menu for any press of the icon: what such a press does is to be an entry too.
    #[must_use]
    pub fn entry(mut self, entry: Entry) -> Self {
        self.lines.push(Some(entry));
        self
    }

    /// Adds a line that parts the entries.
    #[must_use]
    pub fn separator(mut self) -> Self {
        self.lines.push(None);
        self
    }

    /// As every system takes it.
    fn asked(mut self, program: &str) -> Result<Self, IconError> {
        if self.images.len() > IMAGES {
            return Err(IconError::TooManyImages);
        }
        if self.lines.len() > LINES {
            return Err(IconError::TooManyLines);
        }
        self.tooltip = plain(&self.tooltip, TOOLTIP, |_| false);
        if self.tooltip.trim().is_empty() {
            program.clone_into(&mut self.tooltip);
        }
        while self.tooltip.encode_utf16().count() > TOOLTIP {
            self.tooltip.pop();
        }
        Ok(self)
    }
}

/// Why an icon is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum IconError {
    /// It has more than eight images.
    #[error("an icon has {IMAGES} images at most")]
    TooManyImages,
    /// Its menu has more than 64 lines.
    #[error("an icon's menu has {LINES} lines at most")]
    TooManyLines,
    /// Another [`Tray`] of the program shows its icon: a program has one at a time.
    #[error("another icon of the program shows already")]
    AnotherShows,
}

thread_local! {
    /// Whether an icon of the program's shows or is to, on the one thread that a `System` stays on: a desktop's bar tells two of them
    /// apart by what the program's one connection does not say.
    static SHOWS: Cell<bool> = const { Cell::new(false) };
}

/// The place of a program's icon in the tray, empty at first.
///
/// Its clones are the same. Once the last goes, as when the program ends, the icon does too. While the icon shows, a program on uwui's
/// desktop host may stay without a window (`App::stays_open`).
#[derive(Clone, Debug)]
pub struct Tray(Rc<Place>);

#[derive(Debug)]
struct Place {
    desk: platform::Desk,
    /// Whether [`SHOWS`] is for this one.
    shows: Cell<bool>,
}

impl Place {
    /// Lets another icon of the program show.
    fn leave(&self) {
        if self.shows.replace(false) {
            SHOWS.set(false);
        }
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        self.leave();
    }
}

impl Tray {
    /// The place that the program has through `system`, whose icon bears its name as a person reads it, `program`. Nothing is asked of
    /// the system yet.
    #[must_use]
    pub fn new(system: &System, program: impl Into<String>) -> Self {
        let program = plain(&program.into(), LABEL, |_| false);
        Self(Rc::new(Place {
            desk: platform::Desk::new(system, program),
            shows: Cell::new(false),
        }))
    }

    /// Shows `icon`, in the place of the one that shows. It shows once the system has a tray, and again each time that one starts:
    /// [`is_shown`](Tray::is_shown) says whether one does now.
    ///
    /// An entry of the menu that keeps its name and its label stays the same for a person who has the menu open.
    ///
    /// # Errors
    ///
    /// When it holds more than every system takes: what showed stays. When another `Tray` of the program shows its icon.
    pub fn show(&self, icon: Icon) -> Result<(), IconError> {
        let icon = icon.asked(self.0.desk.program())?;
        if !self.0.shows.get() && SHOWS.replace(true) {
            return Err(IconError::AnotherShows);
        }
        self.0.shows.set(true);
        self.0.desk.show(icon);
        Ok(())
    }

    /// Takes the icon away. A press that the program did not take yet goes with it.
    ///
    /// A program without a window then has no way back, and its host may have it show itself, even where it shows an icon again at once:
    /// to change the icon, [`show`](Tray::show) alone is enough.
    pub fn hide(&self) {
        self.0.leave();
        self.0.desk.hide();
    }

    /// Whether a tray shows the icon, be it among those that it folds away. Not so where the desktop has none, before it took the icon,
    /// and while it starts again.
    #[must_use]
    pub fn is_shown(&self) -> bool {
        self.0.desk.is_shown()
    }

    /// The next press of the person's, on the icon or on an entry of its menu.
    ///
    /// It waits for as long as the program runs. One task at a time awaits it; of the presses that none takes, the last twenty wait.
    pub async fn pressed(&self) -> Press {
        std::future::poll_fn(|context| self.0.desk.poll_pressed(context)).await
    }
}

/// What a person pressed.
///
/// A program may take it for an answer, one that approves something included. It is **not proof of the person:** any program of their
/// session may press an icon. What must be theirs alone is asked in a window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Press {
    entry: Option<String>,
    token: ActivationToken,
}

impl Press {
    /// The name of the menu's entry; none where the person pressed the icon itself, which most often means to see the program.
    #[must_use]
    pub fn entry(&self) -> Option<&str> {
        self.entry.as_deref()
    }

    /// What lets one of the program's windows come to the front for this press.
    #[must_use]
    pub fn token(&self) -> &ActivationToken {
        &self.token
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn icon() -> Icon {
        Icon::new(Image::new(1, 1, [0; 4]).expect("an image"))
    }

    #[test]
    fn a_tooltip_is_what_windows_holds_at_most_and_the_programs_name_without_one() {
        let of = |text: &str| {
            let asked = icon().tooltip(text).asked("Notes");
            asked.expect("a good one").tooltip
        };
        assert_eq!(of("3 to do"), "3 to do");
        assert_eq!(of("two\nlines\0"), "two lines");
        assert_eq!(of(""), "Notes");
        assert_eq!(of(" \n"), "Notes");
        let long = "a".repeat(TOOLTIP);
        assert_eq!(of(&long), long);
        assert_eq!(of(&"a".repeat(TOOLTIP + 1)).chars().count(), TOOLTIP);
        // Each takes two units, and none is cut in half.
        let wide = of(&"🦀".repeat(TOOLTIP));
        assert_eq!(wide, "🦀".repeat(TOOLTIP / 2));
    }

    #[test]
    fn more_than_every_system_takes_is_refused() {
        let images = |count| {
            let more = icon().images[0].clone();
            (1..count).fold(icon(), |icon, _| icon.image(more.clone()))
        };
        assert!(images(IMAGES).asked("").is_ok());
        assert_eq!(images(IMAGES + 1).asked(""), Err(IconError::TooManyImages));
        let lines = |count| (0..count).fold(icon(), |icon, _| icon.separator());
        assert!(lines(LINES).asked("").is_ok());
        assert_eq!(lines(LINES + 1).asked(""), Err(IconError::TooManyLines));
    }

    #[test]
    fn a_program_has_one_icon_at_a_time() {
        let identity = uwui_system::Identity::new("org.example.Notes").expect("an identity");
        let system = System::absent(identity);
        let (one, other) = (Tray::new(&system, "Notes"), Tray::new(&system, "Notes"));
        assert_eq!(one.show(icon()), Ok(()));
        assert_eq!(one.clone().show(icon()), Ok(()));
        assert_eq!(other.show(icon()), Err(IconError::AnotherShows));
        other.hide();
        assert_eq!(other.show(icon()), Err(IconError::AnotherShows));
        one.hide();
        assert_eq!(other.show(icon()), Ok(()));
        assert_eq!(one.show(icon()), Err(IconError::AnotherShows));
        drop(other);
        assert_eq!(one.show(icon()), Ok(()));
        assert!(!one.is_shown(), "the program has no system");
    }
}
