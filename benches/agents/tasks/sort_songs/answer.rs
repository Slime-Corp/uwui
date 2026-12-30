use std::cmp::Reverse;
use std::error::Error;

use uwui::action::{ActionKind, FieldValue};
use uwui::style::Dimension;
use uwui::tree::{Element, Ui};
use uwui_desktop::{App, Windows};

use crate::common::{Part, page, row};
use crate::fault;

#[derive(Clone, Copy, PartialEq)]
enum By {
    Title,
    Length,
}

#[derive(Clone, PartialEq)]
enum Act {
    Sort(By),
    Play(usize),
}

struct Song {
    number: u32,
    title: String,
    length: u32,
}

pub struct Program {
    part: Part<Act>,
    list: Part<Act>,
    songs: Vec<Song>,
    /// The places in `songs`, as they show.
    order: Vec<usize>,
    /// What they are sorted by, and whether downwards.
    sorted: Option<(By, bool)>,
    playing: Option<usize>,
    /// How the songs were sorted before the other button was pressed.
    left: Option<(By, bool)>,
    /// How many times the list was brought back to its top.
    tops: u32,
}

impl Default for Program {
    fn default() -> Self {
        let songs = (1..=200).map(|number| Song {
            number,
            title: format!("Song {number}"),
            length: 60 + number * 37 % 90,
        });
        Self {
            part: Part::default(),
            list: Part::default(),
            songs: songs.collect(),
            order: (0..200).collect(),
            sorted: fault("the songs start sorted").then_some((By::Title, false)),
            playing: None,
            left: None,
            tops: 0,
        }
    }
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
            let act = act.or_else(|| self.list.act(action.element));
            match (act, action.kind) {
                (Some(Act::Sort(by)), ActionKind::Changed(FieldValue::Checked(_))) => {
                    self.sorted = match self.sorted {
                        Some((each, false)) if each == by => Some((by, true)),
                        Some((each, true)) if each == by => None,
                        before => {
                            let again = self.left == Some((by, false));
                            self.left = before;
                            Some((
                                by,
                                again && fault("a button goes on from where it was left"),
                            ))
                        }
                    };
                    self.sort();
                    if let Some(list) = self.list.element()
                        && !fault("the list stays where it was scrolled")
                        && !(self.tops > 0
                            && fault("the first order asked for alone shows its top"))
                    {
                        ui.scroll_to(list, [0.0; 2]);
                        self.tops += 1;
                    }
                }
                (Some(Act::Play(song)), ActionKind::Press) => self.playing = Some(song),
                _ => continue,
            }
            self.part.changed();
            self.list.changed();
        }
        self.build(ui);
    }
}

impl Program {
    fn sort(&mut self) {
        let songs = &self.songs;
        self.order = (0..songs.len()).collect();
        let order = &mut self.order;
        match self.sorted {
            None => {}
            Some((By::Title, _)) if fault("the titles are sorted by their numbers") => {
                order.sort_by_key(|&song| songs[song].number);
            }
            Some((By::Title, false)) => order.sort_by_key(|&song| &songs[song].title),
            Some((By::Title, true)) => order.sort_by_key(|&song| Reverse(&songs[song].title)),
            Some((By::Length, false)) => order.sort_by_key(|&song| songs[song].length),
            Some((By::Length, true)) if fault("the longest come in the other order too") => {
                order.sort_by_key(|&song| songs[song].length);
                order.reverse();
            }
            Some((By::Length, true)) => order.sort_by_key(|&song| Reverse(songs[song].length)),
        }
    }

    fn build(&mut self, ui: &mut Ui) {
        let (songs, order, sorted) = (&self.songs, &self.order, self.sorted);
        let playing = match self.playing {
            Some(mut song) => {
                if fault("the song that plays is a place in the list") {
                    song = order[song];
                }
                format!("Playing: {}", songs[song].title)
            }
            None => "Nothing plays".to_owned(),
        };
        let mut list = None;
        self.part.build(ui, |children, acts| {
            children.add("page", page(), |children| {
                children.add("playing", Element::label(playing), |_| {});
                children.add("sort", row(), |children| {
                    for (name, by) in [("By title", By::Title), ("By length", By::Length)] {
                        let on = sorted.is_some_and(|(each, _)| each == by);
                        let button = Element::toggle_button(name, on);
                        acts.push((children.add(name, button, |_| {}), Act::Sort(by)));
                    }
                    let told = match sorted {
                        None => "First order",
                        Some((By::Title, false)) => "By title, up",
                        Some((By::Title, true)) => "By title, down",
                        Some((By::Length, false)) => "By length, up",
                        Some((By::Length, true)) => "By length, down",
                    };
                    children.add("told", Element::label(told), |_| {});
                });
                let rows = Element::list(songs.len(), 32.0).named("Songs");
                list = Some(children.add_slot("songs", rows.style(|s| s.grow(1.0))));
            });
        });
        for by in [By::Title, By::Length] {
            // The second press turns a button off, which the program keeps on: built on again, as it
            // was, it would keep what the person did.
            let button = self.part.doing(|act| *act == Act::Sort(by));
            if let Some(button) = button
                && !fault("the buttons keep their own state")
            {
                let state = ui.state(button).unwrap_or_default();
                let on = sorted.is_some_and(|(each, _)| each == by);
                ui.set_state(button, state.checked(on));
            }
        }
        if let Some(list) = list {
            self.list.moved_to(list);
        }
        self.list.build(ui, |children, acts| {
            for place in children.rows() {
                let Some(&song) = order.get(place) else {
                    continue;
                };
                children.add(place, row(), |children| {
                    let title = Element::button(&songs[song].title)
                        .style(|s| s.width(Dimension::Pixels(200.0)));
                    let plays = if fault("the song that plays is a place in the list") {
                        place
                    } else {
                        song
                    };
                    acts.push((children.add("title", title, |_| {}), Act::Play(plays)));
                    let length = songs[song].length;
                    let length = format!("{}:{:02}", length / 60, length % 60);
                    children.add("length", Element::label(length), |_| {});
                });
            }
        });
    }
}
