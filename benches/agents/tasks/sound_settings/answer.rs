use std::error::Error;

use uwui::action::{ActionKind, FieldValue};
use uwui::message;
use uwui::tree::{Element, Ui};
use uwui_components::check_box;
use uwui_desktop::{App, Windows};

use crate::common::{Part, column, enable, page, row, wide};
use crate::fault;

const LANGUAGES: [&str; 3] = ["English", "Français", "Deutsch"];

#[derive(Clone, PartialEq)]
enum Act {
    Tabs,
    Language,
    Starts,
    Volume,
    Mute,
    Reset,
}

#[derive(Clone, PartialEq)]
struct Settings {
    language: usize,
    starts: bool,
    volume: f64,
    mute: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: 0,
            starts: false,
            volume: 40.0,
            mute: false,
        }
    }
}

impl Settings {
    fn changes(&self) -> usize {
        let default = Self::default();
        let changed = [
            self.language != default.language,
            self.starts != default.starts,
            self.volume != default.volume,
            self.mute != default.mute,
        ];
        changed.into_iter().filter(|changed| *changed).count()
    }
}

#[derive(Default)]
pub struct Program {
    part: Part<Act>,
    settings: Settings,
    tab: usize,
    /// How many changes the person made, for one that counts them.
    made: usize,
    /// Whether the slider was disabled last.
    disabled: bool,
}

impl App for Program {
    fn start(&mut self, ui: &mut Ui, _: &mut Windows) -> Result<(), Box<dyn Error>> {
        self.part = Part::window(ui);
        self.build(ui);
        Ok(())
    }

    fn step(&mut self, ui: &mut Ui, _: &mut Windows) {
        for action in ui.take_actions() {
            let act = self.part.act(action.element);
            let settings = &mut self.settings;
            match (act, action.kind) {
                (Some(Act::Reset), ActionKind::Press) => {
                    let before = settings.clone();
                    *settings = Settings::default();
                    self.made = 0;
                    if fault("the reset forgets the other tab") {
                        (settings.language, settings.starts) = match self.tab {
                            0 => (settings.language, settings.starts),
                            _ => (before.language, before.starts),
                        };
                        (settings.volume, settings.mute) = match self.tab {
                            0 => (before.volume, before.mute),
                            _ => (settings.volume, settings.mute),
                        };
                    }
                    self.part.changed();
                    continue;
                }
                (Some(Act::Language), ActionKind::Changed(FieldValue::Chosen(language))) => {
                    settings.language = language;
                }
                (Some(Act::Starts), ActionKind::Changed(FieldValue::Checked(on))) => {
                    settings.starts = on;
                }
                (Some(Act::Mute), ActionKind::Changed(FieldValue::Checked(on))) => {
                    settings.mute = on;
                }
                (Some(Act::Volume), ActionKind::Changed(FieldValue::Number(volume)))
                    if !fault("the slider is not read") =>
                {
                    settings.volume = volume;
                }
                _ => continue,
            }
            self.made += 1;
            self.part.changed();
        }
        self.build(ui);
    }
}

impl Program {
    fn build(&mut self, ui: &mut Ui) {
        let bar = self.part.doing(|act| *act == Act::Tabs);
        let tab = bar.and_then(|bar| ui.chosen(bar)).unwrap_or(0);
        if tab != self.tab && fault("a tab left forgets its values") {
            let defaults = Settings::default();
            if self.tab == 0 {
                self.settings.language = defaults.language;
                self.settings.starts = defaults.starts;
            } else {
                self.settings.volume = defaults.volume;
                self.settings.mute = defaults.mute;
            }
        }
        self.tab = tab;
        let settings = &self.settings;
        let changes = if fault("each change counts one more") {
            self.made
        } else {
            settings.changes()
        };
        self.part.build(ui, |children, acts| {
            children.add("page", page(), |children| {
                let tabs = children.add("tabs", Element::tab_bar(0), |children| {
                    children.add("general", Element::tab("General"), |_| {});
                    children.add("sound", Element::tab("Sound"), |_| {});
                });
                acts.push((tabs, Act::Tabs));
                let both = fault("both tabs' settings show");
                let panel = || column().style(|s| s.grow(1.0));
                if tab == 0 || both {
                    children.add("general-panel", panel(), |children| {
                        let language = Element::choice(LANGUAGES, settings.language);
                        let language = wide(language).named("Language");
                        acts.push((children.add("language", language, |_| {}), Act::Language));
                        let starts = check_box(
                            message!("start-with-system", "Start with the system"),
                            settings.starts,
                        );
                        acts.push((children.add("starts", starts, |_| {}), Act::Starts));
                    });
                }
                if tab == 1 || both {
                    children.add("sound-panel", panel(), |children| {
                        let volume = Element::slider(settings.volume, 0.0, 100.0, 5.0);
                        let volume = wide(volume).named("Volume");
                        acts.push((children.add("volume", volume, |_| {}), Act::Volume));
                        let told = if settings.mute {
                            "Muted".to_owned()
                        } else {
                            format!("Volume: {} %", settings.volume)
                        };
                        children.add("told", Element::label(told), |_| {});
                        let mute = check_box(message!("mute", "Mute"), settings.mute);
                        acts.push((children.add("mute", mute, |_| {}), Act::Mute));
                    });
                }
                children.add("bottom", row(), |children| {
                    let changes = match changes {
                        0 => "No change".to_owned(),
                        1 => "1 change".to_owned(),
                        changes => format!("{changes} changes"),
                    };
                    children.add("changes", Element::label(changes), |_| {});
                    let reset = children.add("reset", Element::button("Reset"), |_| {});
                    acts.push((reset, Act::Reset));
                });
            });
        });
        let find = |act| self.part.doing(|each| *each == act);
        enable(ui, find(Act::Reset), changes > 0);
        // A slider made again is enabled again.
        let asked = settings.mute != self.disabled;
        if asked || !fault("the slider is disabled as Mute changes alone") {
            enable(ui, find(Act::Volume), !settings.mute);
        }
        self.disabled = settings.mute;
    }
}
