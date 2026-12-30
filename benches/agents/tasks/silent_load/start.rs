//! A library of songs, read from a slow disk aside, so that the window never waits.

use std::error::Error;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use uwui::action::ActionKind;
use uwui::host::TargetId;
use uwui::style::FlexDirection;
use uwui::tree::{Element, ElementId, RootSettings, Ui};
use uwui_desktop::{App, Windows};

/// Stands for a slow disk.
fn read_songs() -> Vec<&'static str> {
    std::thread::sleep(Duration::from_secs(1));
    vec!["Blue Train", "Naima", "So What"]
}

/// The program.
#[derive(Default)]
pub struct Program {
    root: Option<ElementId>,
    songs: Vec<&'static str>,
    /// Where the songs come from, while they are read.
    loading: Option<Receiver<Vec<&'static str>>>,
    /// Moved at each change of what shows.
    revision: u64,
    load: Option<ElementId>,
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
            let pressed = action.kind == ActionKind::Press && action.element == self.load;
            if pressed && self.loading.is_none() {
                let (sender, receiver) = channel();
                std::thread::spawn(move || {
                    // Nobody reads them where the program ended.
                    let _ = sender.send(read_songs());
                });
                self.loading = Some(receiver);
                self.revision += 1;
            }
        }
        if let Some(songs) = self
            .loading
            .as_ref()
            .and_then(|songs| songs.try_recv().ok())
        {
            self.songs = songs;
            self.loading = None;
            self.revision += 1;
        }
        self.build(ui);
    }
}

impl Program {
    fn build(&mut self, ui: &mut Ui) {
        let Some(root) = self.root else { return };
        let (songs, loading) = (&self.songs, self.loading.is_some());
        let mut load = None;
        ui.build(root, self.revision, |children| {
            let page = Element::container()
                .style(|s| {
                    s.direction(FlexDirection::Column)
                        .grow(1.0)
                        .padding(20.0)
                        .row_gap(12.0)
                })
                .class("window");
            children.add("page", page, |children| {
                load = Some(children.add("load", Element::button("Load"), |_| {}));
                let status = if loading {
                    "Loading…".to_owned()
                } else {
                    format!("Songs: {}", songs.len())
                };
                children.add("status", Element::label(status), |_| {});
                for song in songs {
                    children.add(*song, Element::label(*song), |_| {});
                }
            });
        });
        // Nothing, where the builder did not run: the button is that of the last time.
        self.load = load.or(self.load);
    }
}
