use std::error::Error;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use uwui::action::ActionKind;
use uwui::tree::{Element, Ui};
use uwui_desktop::{App, Windows};

use crate::common::{Part, page};
use crate::fault;

fn read_songs() -> Vec<&'static str> {
    std::thread::sleep(Duration::from_secs(1));
    vec!["Blue Train", "Naima", "So What"]
}

#[derive(Clone)]
struct Load;

#[derive(Default)]
pub struct Program {
    part: Part<Load>,
    songs: Vec<&'static str>,
    loading: Option<Receiver<Vec<&'static str>>>,
    loads: u32,
}

impl App for Program {
    fn start(&mut self, ui: &mut Ui, _: &mut Windows) -> Result<(), Box<dyn Error>> {
        self.part = Part::window(ui);
        self.build(ui);
        Ok(())
    }

    fn step(&mut self, ui: &mut Ui, _: &mut Windows) {
        for action in ui.take_actions() {
            let pressed = self.part.act(action.element).is_some();
            if pressed && action.kind == ActionKind::Press && self.loading.is_none() {
                self.load(ui);
                self.part.changed();
            }
        }
        let songs = self
            .loading
            .as_ref()
            .and_then(|songs| songs.try_recv().ok());
        if let Some(songs) = songs {
            self.songs = songs;
            self.loading = None;
            self.part.changed();
        }
        self.build(ui);
    }
}

impl Program {
    fn load(&mut self, ui: &Ui) {
        if fault("the songs are read while the window waits") {
            self.songs = read_songs();
            return;
        }
        self.loads += 1;
        let silent = self.loads > 1 && fault("the first load alone wakes the interface");
        let early = fault("the thread wakes the interface before it gives the songs");
        let (sender, receiver) = channel();
        let waker = ui.waker().clone();
        std::thread::spawn(move || {
            if early {
                waker.wake_by_ref();
            }
            // Nobody reads them where the program ended.
            let _ = sender.send(read_songs());
            if !early && !silent {
                waker.wake();
            }
        });
        self.loading = Some(receiver);
    }

    fn build(&mut self, ui: &mut Ui) {
        let songs = &self.songs;
        let status = if self.loading.is_some() {
            "Loading…".to_owned()
        } else {
            format!("Songs: {}", songs.len())
        };
        self.part.build(ui, |children, acts| {
            children.add("page", page(), |children| {
                acts.push((children.add("load", Element::button("Load"), |_| {}), Load));
                children.add("status", Element::label(status), |_| {});
                for song in songs {
                    children.add(*song, Element::label(*song), |_| {});
                }
            });
        });
    }
}
