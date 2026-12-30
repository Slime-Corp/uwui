//! A list of 200 songs: the one pressed plays.

use std::error::Error;

use uwui::action::ActionKind;
use uwui::host::TargetId;
use uwui::style::{Align, Dimension, FlexDirection};
use uwui::tree::{Element, ElementId, RootSettings, Ui};
use uwui_desktop::{App, Windows};

/// The height of a row, in logical pixels.
const ROW: f32 = 32.0;

/// A song.
struct Song {
    title: String,
    /// In seconds.
    length: u32,
}

/// The program.
pub struct Program {
    root: Option<ElementId>,
    list: Option<ElementId>,
    songs: Vec<Song>,
    /// The place in `songs` of the one that plays.
    playing: Option<usize>,
    /// Moved at each change of what shows.
    revision: u64,
    /// The button of each row built, and its row.
    rows: Vec<(ElementId, usize)>,
}

impl Default for Program {
    fn default() -> Self {
        let songs = (1..=200).map(|number| Song {
            title: format!("Song {number}"),
            length: 60 + number * 37 % 90,
        });
        Self {
            root: None,
            list: None,
            songs: songs.collect(),
            playing: None,
            revision: 0,
            rows: Vec::new(),
        }
    }
}

impl App for Program {
    fn start(&mut self, ui: &mut Ui, _: &mut Windows) -> Result<(), Box<dyn Error>> {
        self.root = Some(ui.add_root("main", RootSettings::on(TargetId::MAIN), |s| {
            s.direction(FlexDirection::Column)
        }));
        self.build(ui);
        Ok(())
    }

    fn step(&mut self, ui: &mut Ui, _: &mut Windows) {
        for action in ui.take_actions() {
            if action.kind != ActionKind::Press {
                continue;
            }
            let pressed = self
                .rows
                .iter()
                .find(|(button, _)| Some(*button) == action.element);
            if let Some(&(_, row)) = pressed {
                self.playing = Some(row);
                self.revision += 1;
            }
        }
        self.build(ui);
    }
}

impl Program {
    fn build(&mut self, ui: &mut Ui) {
        let Some(root) = self.root else { return };
        let songs = &self.songs;
        let playing = match self.playing {
            Some(song) => format!("Playing: {}", songs[song].title),
            None => "Nothing plays".to_owned(),
        };
        let mut list = None;
        ui.build(root, self.revision, |children| {
            let page = Element::container()
                .style(|s| {
                    s.direction(FlexDirection::Column)
                        .grow(1.0)
                        .min_height(Dimension::Pixels(0.0))
                        .padding(20.0)
                        .row_gap(12.0)
                })
                .class("window");
            children.add("page", page, |children| {
                children.add("playing", Element::label(playing), |_| {});
                let rows = Element::list(songs.len(), ROW)
                    .named("Songs")
                    .style(|s| s.grow(1.0));
                list = Some(children.add_slot("songs", rows));
            });
        });
        self.list = list.or(self.list);
        let Some(list) = self.list else { return };
        let mut buttons = None;
        // Runs again where the list scrolled to other rows too.
        ui.build(list, self.revision, |children| {
            let buttons = buttons.insert(Vec::new());
            for row in children.rows() {
                let Some(song) = songs.get(row) else { continue };
                let line = Element::container()
                    .style(|s| s.grow(1.0).column_gap(8.0).align_items(Align::Center));
                children.add(row, line, |children| {
                    let title =
                        Element::button(&song.title).style(|s| s.width(Dimension::Pixels(200.0)));
                    buttons.push((children.add("title", title, |_| {}), row));
                    let length = format!("{}:{:02}", song.length / 60, song.length % 60);
                    children.add("length", Element::label(length), |_| {});
                });
            }
        });
        if let Some(buttons) = buttons {
            self.rows = buttons;
        }
    }
}
