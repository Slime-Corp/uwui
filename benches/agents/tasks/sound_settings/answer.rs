use std::error::Error;

use uwui::action::{ActionKind, FieldValue};
use uwui::tree::{Element, Ui};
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
                    let language = settings.language;
                    *settings = Settings::default();
                    if fault("the reset forgets the other tab") && self.tab == 1 {
                        settings.language = language;
                    }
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
                    if !fault("the slider is told once let go") =>
                {
                    settings.volume = volume;
                }
                _ => continue,
            }
            self.part.changed();
        }
        self.build(ui);
    }
}

impl Program {
    fn build(&mut self, ui: &mut Ui) {
        let settings = &self.settings;
        let bar = self.part.doing(|act| *act == Act::Tabs);
        let tab = bar.and_then(|bar| ui.chosen(bar)).unwrap_or(0);
        self.tab = tab;
        self.part.build(ui, |children, acts| {
            children.add("page", page(), |children| {
                let tabs = children.add("tabs", Element::tab_bar(0), |children| {
                    children.add("general", Element::tab("General"), |_| {});
                    children.add("sound", Element::tab("Sound"), |_| {});
                });
                acts.push((tabs, Act::Tabs));
                let panel = column().style(|s| s.grow(1.0));
                if tab == 0 {
                    children.add("general", panel, |children| {
                        let language = Element::choice(LANGUAGES, settings.language);
                        let language = wide(language).named("Language");
                        acts.push((children.add("language", language, |_| {}), Act::Language));
                        let starts = Element::check_box("Start with the system", settings.starts);
                        acts.push((children.add("starts", starts, |_| {}), Act::Starts));
                    });
                } else {
                    children.add("sound", panel, |children| {
                        let volume = Element::slider(settings.volume, 0.0, 100.0, 5.0);
                        let volume = wide(volume).named("Volume");
                        acts.push((children.add("volume", volume, |_| {}), Act::Volume));
                        let told = if settings.mute {
                            "Muted".to_owned()
                        } else {
                            format!("Volume: {} %", settings.volume)
                        };
                        children.add("told", Element::label(told), |_| {});
                        let mute = Element::check_box("Mute", settings.mute);
                        acts.push((children.add("mute", mute, |_| {}), Act::Mute));
                    });
                }
                children.add("bottom", row(), |children| {
                    let changes = match settings.changes() {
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
        enable(ui, find(Act::Reset), settings.changes() > 0);
        // A slider made again is enabled again.
        let asked = settings.mute != self.disabled;
        if asked || !fault("the slider is disabled as Mute changes alone") {
            enable(ui, find(Act::Volume), !settings.mute);
        }
        self.disabled = settings.mute;
    }
}
