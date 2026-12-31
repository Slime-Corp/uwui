//! What the platform layer and the frame that uwui draws around a window say to each other: the window's states and what
//! the platform allows, its shape, and the size left to the application below the bar.

use uwui::host::{BAR_HEIGHT, WindowFrame, WindowShape};
use uwui::window::WindowButtons;
use uwui_windowing::{Configured, Shape};

/// The variable of the environment that forces the shadow of uwui's frame, set to a value neither
/// empty nor `0`, on an adapter that draws on the processor, where the frame is solid otherwise:
/// the series of compositors draws it on lavapipe so
/// (`docs/adr/0332-the-frames-shadow-forced-by-a-variable-of-the-environment-its-pixels-read-on-westons-screen.md`).
pub(crate) const FRAME_SHADOW: &str = "UWUI_FRAME_SHADOW";

/// Whether the environment forces the frame's shadow ([`FRAME_SHADOW`]), told in the log.
pub(crate) fn shadow_forced() -> bool {
    let forced =
        std::env::var_os(FRAME_SHADOW).is_some_and(|value| !value.is_empty() && value != "0");
    if forced {
        tracing::info!("{FRAME_SHADOW} is set: uwui's frame casts its shadow on any adapter");
    }
    forced
}

/// The frame that uwui draws for a window as the platform `configured` it, untitled, `solid` or
/// not, its `buttons` as the desktop places them: the host gives it the window's title.
pub(crate) fn frame_of(
    configured: &Configured,
    solid: bool,
    buttons: WindowButtons,
) -> WindowFrame {
    let mut frame = WindowFrame::new("");
    frame.maximized = configured.maximized;
    frame.fullscreen = configured.fullscreen;
    frame.tiled = configured.tiled;
    frame.active = configured.active;
    frame.minimize = configured.allows.minimize;
    frame.maximize = configured.allows.maximize;
    frame.menu = configured.allows.menu;
    frame.buttons = buttons;
    frame.solid = solid;
    frame.platform_frame = configured.platform_frame;
    frame
}

/// The layer's shape of uwui's `shape`, its radii rounded up to whole logical pixels.
pub(crate) fn layer_shape(shape: WindowShape) -> Shape {
    Shape {
        margins: shape.margins,
        reach: shape.reach,
        radii: shape.radii.map(|radius| radius.max(0.0).ceil() as u32),
    }
}

/// The size of a window's content as the platform `configured` it, which the application reads:
/// the window's, less the bar that uwui draws there, but while it fills the screen, without one.
pub(crate) fn content_size(configured: &Configured) -> [u32; 2] {
    let [width, height] = configured.size;
    if configured.host_bar && !configured.fullscreen {
        [width, height.saturating_sub(BAR_HEIGHT as u32).max(1)]
    } else {
        [width, height]
    }
}

#[cfg(test)]
mod tests {
    use uwui::window::{Margins, Tiled};

    use super::*;

    /// uwui's shape of a window reaches the layer as it is, its radii rounded up.
    #[test]
    fn the_layer_takes_uwuis_shape_its_radii_in_whole_pixels() {
        let mut shape = WindowShape::default();
        shape.margins = Margins {
            top: 22,
            bottom: 26,
            left: 24,
            right: 24,
        };
        shape.reach = Margins {
            top: 12,
            bottom: 12,
            left: 12,
            right: 12,
        };
        shape.radii = [12.0, 11.2, 0.0, -1.0];
        let given = layer_shape(shape);
        assert_eq!(
            given.margins,
            Margins {
                top: 22,
                bottom: 26,
                left: 24,
                right: 24,
            }
        );
        assert_eq!(given.reach.bottom, 12);
        assert_eq!(given.radii, [12, 12, 0, 0]);
        assert_eq!(layer_shape(WindowShape::default()), Shape::default());
    }

    /// The content's size is the window's less uwui's bar, where uwui draws one and the window
    /// does not fill its display; uwui's frame follows the window's states and what the platform
    /// allows.
    #[test]
    fn the_content_lies_below_uwuis_bar_whose_frame_follows_the_window() {
        let mut configured = uwui_windowing::Configured {
            size: [720, 516],
            fullscreen: false,
            maximized: true,
            tiled: Tiled {
                left: true,
                ..Tiled::default()
            },
            active: false,
            host_bar: true,
            allows: uwui_windowing::Allows {
                minimize: false,
                maximize: true,
                menu: false,
            },
            platform_frame: false,
        };
        let of =
            |configured: &Configured, solid| frame_of(configured, solid, WindowButtons::default());
        assert_eq!(content_size(&configured), [720, 516 - BAR_HEIGHT as u32]);
        let frame = of(&configured, false);
        assert!(frame.maximized && !frame.active && frame.tiled.left && !frame.tiled.right);
        assert!(!frame.minimize && frame.maximize && !frame.menu);
        assert!(!frame.solid && !frame.platform_frame);
        assert!(of(&configured, true).solid);
        configured.platform_frame = true;
        assert!(of(&configured, false).platform_frame);
        configured.platform_frame = false;
        configured.fullscreen = true;
        assert_eq!(content_size(&configured), [720, 516]);
        configured.fullscreen = false;
        configured.host_bar = false;
        assert_eq!(content_size(&configured), [720, 516]);
        configured.host_bar = true;
        configured.size = [10, 20];
        assert_eq!(content_size(&configured), [10, 1], "one pixel at least");
    }
}
