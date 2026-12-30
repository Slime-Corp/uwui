//! What each setting of the desktop's says of the preferences.
//!
//! `org.freedesktop.appearance` holds those that every desktop gives alike. GNOME's own say what it lacks, the size of text,
//! and stand in for those that an older portal does not give yet. Portals give no setting for less transparency.

use uwui_dbus::Variant;
use uwui_types::preferences::{ColorScheme, Contrast, TextSize};
use uwui_types::window::WindowButtons;

use crate::SystemPreferences;
use crate::kept;

/// A setting that is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Setting {
    ColorScheme,
    Contrast,
    ReducedMotion,
    ButtonPlacement,
    GnomeTextScale,
    GnomeAnimations,
    GnomeHighContrast,
    GnomeReducedMotion,
    GnomeButtonLayout,
}

impl Setting {
    /// Those of one namespace beside each other.
    pub(super) const ALL: [Setting; 9] = [
        Setting::ColorScheme,
        Setting::Contrast,
        Setting::ReducedMotion,
        Setting::ButtonPlacement,
        Setting::GnomeTextScale,
        Setting::GnomeAnimations,
        Setting::GnomeHighContrast,
        Setting::GnomeReducedMotion,
        Setting::GnomeButtonLayout,
    ];

    /// Its namespace and its key.
    pub(super) fn names(self) -> (&'static str, &'static str) {
        const APPEARANCE: &str = "org.freedesktop.appearance";
        const INTERFACE: &str = "org.gnome.desktop.interface";
        const ACCESSIBILITY: &str = "org.gnome.desktop.a11y.interface";
        match self {
            Setting::ColorScheme => (APPEARANCE, "color-scheme"),
            Setting::Contrast => (APPEARANCE, "contrast"),
            Setting::ReducedMotion => (APPEARANCE, "reduced-motion"),
            Setting::ButtonPlacement => (APPEARANCE, "button-placement"),
            Setting::GnomeTextScale => (INTERFACE, "text-scaling-factor"),
            Setting::GnomeAnimations => (INTERFACE, "enable-animations"),
            Setting::GnomeHighContrast => (ACCESSIBILITY, "high-contrast"),
            Setting::GnomeReducedMotion => (ACCESSIBILITY, "reduced-motion"),
            Setting::GnomeButtonLayout => ("org.gnome.desktop.wm.preferences", "button-layout"),
        }
    }

    pub(super) fn named(namespace: &str, key: &str) -> Option<Setting> {
        Setting::ALL
            .into_iter()
            .find(|setting| setting.names() == (namespace, key))
    }
}

/// The settings that the desktop gave, each in the type that it must have: one of another type, or of a value that means
/// nothing, is as one not given.
#[derive(Debug, Default)]
pub(super) struct Settings {
    color_scheme: Option<u32>,
    contrast: Option<u32>,
    reduced_motion: Option<u32>,
    button_placement: Option<WindowButtons>,
    gnome_text_scale: Option<TextSize>,
    gnome_animations: Option<bool>,
    gnome_high_contrast: Option<bool>,
    gnome_reduced_motion: Option<bool>,
    gnome_button_layout: Option<WindowButtons>,
}

impl Settings {
    pub(super) fn set(&mut self, setting: Setting, value: Variant) {
        self.put(setting, Some(value));
    }

    pub(super) fn forget(&mut self, setting: Setting) {
        self.put(setting, None);
    }

    fn put(&mut self, setting: Setting, value: Option<Variant>) {
        match setting {
            Setting::ColorScheme => self.color_scheme = value.and_then(Variant::into_inner),
            Setting::Contrast => self.contrast = value.and_then(Variant::into_inner),
            Setting::ReducedMotion => self.reduced_motion = value.and_then(Variant::into_inner),
            Setting::ButtonPlacement => {
                self.button_placement = value.and_then(Variant::into_inner).map(placement);
            }
            Setting::GnomeTextScale => {
                self.gnome_text_scale = value.and_then(Variant::into_inner).and_then(text_size);
            }
            Setting::GnomeAnimations => self.gnome_animations = value.and_then(Variant::into_inner),
            Setting::GnomeHighContrast => {
                self.gnome_high_contrast = value.and_then(Variant::into_inner);
            }
            Setting::GnomeReducedMotion => {
                let word: Option<String> = value.and_then(Variant::into_inner);
                self.gnome_reduced_motion = word.map(|word| word == "reduce");
            }
            Setting::GnomeButtonLayout => {
                let layout: Option<String> = value.and_then(Variant::into_inner);
                self.gnome_button_layout = layout.map(|layout| button_layout(&layout));
            }
        }
    }

    pub(super) fn said(&self) -> SystemPreferences {
        let mut said = SystemPreferences::default();
        let preferences = &mut said.preferences;
        // A value that the portal may add later is as none, as it asks.
        preferences.color_scheme = match self.color_scheme {
            Some(1) => Some(ColorScheme::Dark),
            Some(2) => Some(ColorScheme::Light),
            _ => None,
        };
        let more_contrast = self.contrast.map(|asked| asked == 1);
        preferences.contrast = more_contrast.or(self.gnome_high_contrast).map(|more| {
            if more {
                Contrast::More
            } else {
                Contrast::Normal
            }
        });
        preferences.text_size.clone_from(&self.gnome_text_scale);
        // Any of the three asks it: GNOME keeps its older switch, which turns animations off, beside the newer one.
        let asks = [
            self.reduced_motion.map(|asked| asked == 1),
            self.gnome_reduced_motion,
            self.gnome_animations.map(|enabled| !enabled),
        ];
        preferences.reduced_motion = asks.into_iter().flatten().reduce(|one, other| one || other);
        said.window_buttons = self
            .button_placement
            .clone()
            .or_else(|| self.gnome_button_layout.clone());
        said
    }
}

/// GNOME's factor of the size of text, a double; none for one that is not within its range.
fn text_size(factor: f64) -> Option<TextSize> {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a factor needs no more than an f32, and its range is checked"
    )]
    TextSize::factor(factor as f32).ok()
}

/// The portal's buttons, those at the start of the bar and those at its end, by names of which it may add some.
fn placement((start, end): (Vec<String>, Vec<String>)) -> WindowButtons {
    let buttons = |names: Vec<String>| names.into_iter().filter_map(|name| kept::button(&name));
    WindowButtons::new(buttons(start), buttons(end))
}

/// GNOME's layout, `appmenu:minimize,maximize,close`; without a colon, all stand at the start.
fn button_layout(layout: &str) -> WindowButtons {
    kept::buttons(layout).unwrap_or_else(|| {
        WindowButtons::new(layout.split(',').filter_map(kept::button), [])
    })
}
