//! uwui's interface over screen readers: what a window's part of an interface means, given to
//! those that read the window, and what they ask of it given back to the interface.
//!
//! The crate speaks uwui's words alone. AccessKit, the library that serves AT-SPI on Linux and UI
//! Automation on Windows, is named nowhere else in uwui, and none of its types is shown here: uwui
//! writes its own bridges one day, and no program must change for them. `scripts/check.sh` holds
//! both.
//!
//! A host keeps one [`ScreenReaders`] for each window, bound to the target whose part of the
//! interface the window shows, and gives the layer that holds the window its [`Bridge`], which
//! hears what the platform tells:
//!
//! 1. the window is made and has not shown: [`Bridge::opens`]; then, as they come, its keyboard's
//!    focus, its place on X11 and Windows' `WM_GETOBJECT`; before it is destroyed:
//!    [`Bridge::closes`];
//! 2. a screen reader asks something: the bridge wakes the host, which takes it at its next turn
//!    ([`ScreenReaders::take`]), then tells it to the interface ([`ScreenReaders::told`],
//!    [`ScreenReaders::act`]);
//! 3. a frame ran for the window ([`ScreenReaders::framed`]): what changed is given to those that
//!    read ([`ScreenReaders::tell`]). Nothing is made nor sent while none reads.
//!
//! On a system whose screen readers uwui does not serve yet, macOS, Android and the web, the same
//! calls do nothing.
//!
//! ```no_run
//! use std::task::Waker;
//!
//! use uwui::Rect;
//! use uwui::host::TargetId;
//! use uwui::text::Fonts;
//! use uwui::tree::Ui;
//! use uwui_accesskit::{ScreenReaders, WindowNode};
//!
//! let mut ui = Ui::new(Fonts::new());
//! let mut readers = ScreenReaders::new(TargetId::MAIN);
//! // The layer that holds the window keeps this, and tells it what the platform does.
//! let bridge = readers.bridge();
//! bridge.opens(None, Waker::noop().clone());
//! bridge.focus(true);
//!
//! // A turn of the host: what screen readers asked, then what changed.
//! let now = uwui::time::Instant::ZERO;
//! if let Some(asked) = readers.take() {
//!     readers.told(Some(&mut ui), &asked);
//!     readers.act(&mut ui, &asked, now);
//! }
//! ui.frame(TargetId::MAIN);
//! readers.framed();
//! if readers.ready() {
//!     let bounds = Rect::new(0.0, 0.0, 400.0, 300.0);
//!     readers.tell(Some(&mut ui), WindowNode::new("Example", bounds));
//! }
//!
//! // The window goes.
//! bridge.closes();
//! readers.closes(Some(&mut ui));
//! ```

// A public enumeration may gain cases without breaking its host (docs/rules/errors.md).
#![warn(clippy::exhaustive_enums)]

mod asked;
mod bridge;
mod tree;
mod window;

pub use asked::{Asked, Reads};
pub use bridge::Bridge;
pub use window::{ScreenReaders, WindowNode};
