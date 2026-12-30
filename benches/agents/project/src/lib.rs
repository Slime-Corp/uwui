//! The program, for its `main` and for its tests.

pub mod look;
mod program;

use uwui_desktop::WindowSettings;

pub use program::Program;

/// The settings of its first window.
pub fn window() -> WindowSettings {
    WindowSettings::new("Program", "org.example.Program").size(900, 640)
}
