//! Signals: what they hold of memory, what a screen written with them costs as it opens and closes,
//! and one value changed, which draws one element.

use std::cell::Cell;
use std::hint::black_box;
use std::rc::Rc;

use uwui::host::TargetId;
use uwui::signals::{Memo, Signal, effect};
use uwui::style::Justify;
use uwui::tree::{Children, Element, Ui};

use crate::allocations::{Allocations, counted};
use crate::editor::{SCREEN, column, give_screen};
use crate::measure::{Context, RUNS, Row, timed, times};
use crate::text::{labels, latin, latin_style};

/// How many of each are made to weigh one.
const MANY: u64 = 10_000;

/// The rows of the screen that opens, which all show.
const SONGS: usize = 40;

/// One song of the screen: its title, whether it is liked, and how many times it was played.
#[derive(Clone, Copy)]
struct Song {
    title: Signal<String>,
    liked: Signal<bool>,
    plays: Signal<u64>,
}

/// The bytes that stay held by each of `MANY` things that `make` makes in one scope.
fn bytes_of_each(ui: &Ui, make: impl Fn()) -> u64 {
    let ((), allocations) = counted(|| {
        ui.in_scope(|| {
            for _ in 0..MANY {
                make();
            }
        });
    });
    (allocations.taken - allocations.freed) / MANY
}

/// The memory that a signal, a memo and an effect hold, each in an interface of its own.
fn memory() -> Result<Vec<Row>, String> {
    let signal = bytes_of_each(&Ui::new(latin()?), || {
        black_box(Signal::new(0_u64));
    });

    let ui = Ui::new(latin()?);
    let read = ui.in_scope(|| Signal::new(0_u64));
    let memo = bytes_of_each(&ui, || {
        black_box(Memo::new(move || read.get()).get());
    });

    let mut ui = Ui::new(latin()?);
    let read = ui.in_scope(|| Signal::new(0_u64));
    let ((), allocations) = counted(|| {
        ui.in_scope(|| {
            for _ in 0..MANY {
                effect(move |_| {
                    black_box(read.get());
                });
            }
        });
        ui.settle();
    });
    let effect = (allocations.taken - allocations.freed) / MANY;
    Ok(vec![
        Row::count("bytes held by a signal of 8 bytes", signal),
        Row::count("bytes held by a memo that reads one signal", memo),
        Row::count("bytes held by an effect that reads one signal", effect),
    ])
}

/// Gives `element` the text of the trees' benchmarks.
fn look(element: Element) -> Element {
    let text = latin_style();
    element.style(|s| s.fonts(text.fonts).locale(text.locale))
}

/// The songs' screen, a title, a mark and a number to each row, which follow the song's signals.
fn screen(children: &mut Children<'_>, songs: &[Song]) {
    for (place, &song) in songs.iter().enumerate() {
        let row = Element::container().style(|s| s.justify(Justify::SpaceBetween));
        children.add(place, row, |children| {
            let title = Element::label(move || song.title.get());
            let title = look(title).class_if("liked", move || song.liked.get());
            children.add("title", title, |_| {});
            let plays = Element::label(move || song.plays.get().to_string());
            children.add("plays", look(plays), |_| {});
            let like = Element::button("Like")
                .on_press(move |_| song.liked.update(|liked| *liked = !*liked));
            children.add("like", look(like), |_| {});
        });
    }
}

/// The same screen given what the signals hold, which nothing follows: what the closures and the handlers
/// cost is the difference.
fn values(children: &mut Children<'_>, songs: &[Song]) {
    for (place, song) in songs.iter().enumerate() {
        let row = Element::container().style(|s| s.justify(Justify::SpaceBetween));
        children.add(place, row, |children| {
            let title = Element::label(song.title.get_untracked());
            let title = look(title).class_if("liked", song.liked.get_untracked());
            children.add("title", title, |_| {});
            let plays = Element::label(song.plays.get_untracked().to_string());
            children.add("plays", look(plays), |_| {});
            children.add("like", look(Element::button("Like")), |_| {});
        });
    }
}

/// What [`screen`] and its frames cost.
pub fn signals(context: &Context) -> Result<Vec<Row>, String> {
    let mut rows = memory()?;

    let mut ui = Ui::new(latin()?);
    give_screen(&mut ui);
    let titles = labels(SONGS);
    let (open, follows, songs) = ui.in_scope(|| {
        let songs = titles.iter().map(|title| Song {
            title: Signal::new(title.clone()),
            liked: Signal::new(false),
            plays: Signal::new(0),
        });
        (
            Signal::new(false),
            Signal::new(false),
            songs.collect::<Rc<[Song]>>(),
        )
    });
    let ran = Rc::new(Cell::new(0_u64));
    let root = ui.add_root("main", SCREEN, column);
    ui.view(root, |children| {
        ran.set(ran.get() + 1);
        let songs = Rc::clone(&songs);
        children.live(
            "page",
            Element::container().style(column),
            move |children| match (open.get(), follows.get_untracked()) {
                (true, true) => screen(children, &songs),
                (true, false) => values(children, &songs),
                (false, _) => {}
            },
        );
    });
    ui.frame(TargetId::MAIN);

    // Opened and closed before it is counted: the texts laid out and the room of the lists stay.
    let turn = |ui: &mut Ui, opened: bool| {
        open.set(opened);
        ui.frame(TargetId::MAIN).1
    };
    let warm = |ui: &mut Ui| {
        for _ in 0..4 {
            turn(ui, true);
            turn(ui, false);
        }
    };
    warm(&mut ui);
    let (_, given) = counted(|| turn(&mut ui, true));
    turn(&mut ui, false);
    follows.set(true);
    warm(&mut ui);
    let ((opened, closed), both) = counted(|| {
        let opened = counted(|| turn(&mut ui, true));
        (opened, counted(|| turn(&mut ui, false)).1)
    });
    let (stats, opened): (_, Allocations) = opened;
    rows.extend([
        Row::count("elements of the screen", stats.elements),
        Row::count(
            "allocations of the frame that opens the screen",
            opened.calls,
        ),
        Row::count(
            "bytes allocated by the frame that opens the screen",
            opened.taken,
        ),
        Row::count(
            "allocations of the frame that opens it given values that nothing follows",
            given.calls,
        ),
        Row::count(
            "bytes allocated by the frame that opens it given values that nothing follows",
            given.taken,
        ),
        Row::count(
            "allocations of the frame that closes the screen",
            closed.calls,
        ),
        Row::count(
            "bytes still held once the screen opened and closed",
            both.taken.saturating_sub(both.freed),
        ),
    ]);

    turn(&mut ui, true);
    let plays = songs[SONGS / 2].plays;
    let change = |ui: &mut Ui| {
        plays.update(|plays| *plays = (*plays + 1) % 10);
        ui.frame(TargetId::MAIN).1
    };
    for _ in 0..20 {
        change(&mut ui);
    }
    let (stats, changed) = counted(|| change(&mut ui));
    rows.extend([
        Row::count(
            "closures run by the frame after one label changed",
            stats.followed,
        ),
        Row::count(
            "builders run by the frame after one label changed",
            stats.built,
        ),
        Row::count(
            "elements drawn by the frame after one label changed",
            stats.painted,
        ),
        Row::count(
            "allocations of the frame after one label changed",
            changed.calls,
        ),
        Row::count(
            "bytes allocated by the frame after one label changed",
            changed.taken,
        ),
        Row::count("times that the view ran", ran.get()),
    ]);

    let runs = context.runs(RUNS);
    let label = times(runs, || change(&mut ui));
    let mut opens = Vec::new();
    for _ in 0..runs {
        turn(&mut ui, false);
        opens.push(timed(|| turn(&mut ui, true)).1);
    }
    rows.extend(Row::times("the frame after one label changed", &label));
    rows.extend(Row::times("the frame that opens the screen", &opens));
    Ok(rows)
}
