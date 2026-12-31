//! Signals: values that know what reads them, by which a program's state changes its interface.
//!
//! A program's *view* is a function that runs once ([`Ui::view`]). What it gives an element as a closure,
//! a text, a class, a value, is given again each time that a [`Signal`] which the closure read changes, and
//! changes that part of that element alone. Where the elements themselves depend on a signal, they are
//! children made again, [`Children::live`]:
//!
//! ```
//! use uwui::host::TargetId;
//! use uwui::signals::Signal;
//! use uwui::text::Fonts;
//! use uwui::tree::{Children, Element, RootSettings, Ui};
//!
//! fn counter(children: &mut Children<'_>) {
//!     let count = Signal::new(0_u64);
//!     children.add("count", Element::label(move || format!("{} pressed", count.get())), |_| {});
//!     let add = Element::button("Add").on_press(move |_| count.update(|count| *count += 1));
//!     children.add("add", add, |_| {});
//!     children.live("stars", Element::container(), move |children| {
//!         for star in 0..count.get() {
//!             children.add(star, Element::label("*"), |_| {});
//!         }
//!     });
//! }
//!
//! let mut ui = Ui::new(Fonts::new());
//! let root = ui.add_root("main", RootSettings::on(TargetId::MAIN), |s| s);
//! ui.view(root, counter);
//! ```
//!
//! A view runs once. In a builder that runs again, a live child's, `count` is kept by
//! [`Children::once`](crate::tree::Children::once), or each run makes another.
//!
//! - **A closure follows the signals that it read the last time that it ran,** by [`Signal::get`] or
//!   [`Signal::with`]. It runs again before the next frame, once however many of them changed, and not
//!   at all where each was given the value that it held. [`Signal::get_untracked`] reads a value as it is
//!   now, and follows nothing; so does all that is read within [`untracked`]. A signal that goes is a
//!   change too, for what stays and read it: it runs again, and [`Signal::try_get`] gives none there.
//! - **A handler,** what [`Element::on_press`] and [`Element::on_action`] take, runs as the person or an
//!   agent acts. It reads the values of the moment, and writes them.
//! - **A [`Memo`]** is a value worked out from signals, kept until one of them changes. An [`effect`] is a
//!   closure that acts on what is outside the elements, a file, the focus, as signals change.
//! - **Each belongs to a *scope*, what made it,** and goes with it: the view, a child made again, a row.
//!   Nothing is to be cleaned by hand. What must last while a builder runs again is made by
//!   [`Children::once`]; what must last as long as the interface, in [`Ui::in_scope`], where a program that
//!   keeps its state apart from its view makes it.
//! - **A signal stays on its interface's thread.** Another thread sends what it has by a
//!   [channel](crate::tasks::channel()), which a [task](crate::tasks) reads, and writes the signal.
//!
//! # Who caused it
//!
//! An agent that presses a button must not answer in the person's place, though a signal stands between the
//! press and the dialog that opens. So each change has a cause ([`Origin`]), which uwui carries by itself:
//!
//! - **What runs takes the cause of what it answers:** a handler, that of its action; an effect or a closure,
//!   the least trusted of all that was written since anything last ran: the person, the program of itself, an
//!   agent. What it writes, makes and starts has the same. [`cause`] tells it.
//! - **A value stays an agent's until someone else writes it.** What the program does of itself on one, a
//!   timer's end, however long after, is the agent's; what the person does with it is theirs, but not what a
//!   task of theirs does with one written since it began. Changed in place, by [`Signal::update`], it keeps
//!   the less trusted of the program and of who wrote it; in a [`SignalList`], each entry has its own.
//! - **What an agent caused takes no focus,** nor from what the person is typing in
//!   ([`Ui::as_origin`]).
//!
//! What the program keeps in a store of its own, or sends by a thread of its own, loses it.
//!
//! What compiles and would stay silent is a [`Problem`](crate::problem::Problem), with its line and its
//! fix: a signal read outside a closure where nothing runs again; in a debug build, a later builder of
//! [`Children::live`] that captured another value than the first, which stays.
//!
//! [`Children::live`]: crate::tree::Children::live
//! [`Children::once`]: crate::tree::Children::once
//! [`Element::on_action`]: crate::tree::Element::on_action
//! [`Element::on_press`]: crate::tree::Element::on_press
//! [`Ui::in_scope`]: crate::tree::Ui::in_scope
//! [`Ui::view`]: crate::tree::Ui::view

use std::cell::{Ref, RefCell, RefMut};
use std::fmt;
use std::marker::PhantomData;
use std::panic::Location;
use std::rc::Rc;

use crate::action::Origin;
use crate::tree::Ui;

mod given;
pub(crate) mod graph;
mod list;

pub(crate) use given::Value;
pub use given::{Follows, Given, Live, Still};
pub use list::SignalList;

use graph::{At, Graph, Handle};

/// The graph of the interface that calls the program now, in which `what` is made at `at`.
///
/// # Panics
///
/// Where no interface calls the program.
pub(crate) fn making(what: &str, at: At) -> Rc<Graph> {
    graph::current().unwrap_or_else(|| {
        panic!(
            "{what} is made at {at} outside an interface\n  fix: make it in a view, or in \
             `Ui::in_scope` for one that lasts as long as the interface"
        )
    })
}

/// What a source holds, borrowed while the program reads it.
///
/// # Panics
///
/// While the program writes it.
fn borrowed<'a>(value: &'a graph::Value, handle: &Handle, at: At) -> Ref<'a, dyn std::any::Any> {
    value.try_borrow().unwrap_or_else(|_| {
        panic!(
            "a signal made at {} is read at {at} within its own `update`\n  fix: read the value that \
             the closure is given",
            handle.made()
        )
    })
}

/// A value that what reads it follows: a handle, copied into each closure that reads or writes it.
///
/// Two handles are equal where they name one signal, whatever it holds.
pub struct Signal<T> {
    handle: Handle,
    // On its interface's thread alone.
    of: PhantomData<*const T>,
}

/// A value worked out from signals, again only once one that it read changed and something asks for it.
/// What reads it follows it, and runs again only where the value worked out is another.
///
/// ```
/// # use uwui::signals::{Memo, Signal};
/// # use uwui::text::Fonts;
/// # use uwui::tree::Ui;
/// # Ui::new(Fonts::new()).in_scope(|| {
/// let names = Signal::new(vec!["Ann", "Bo", "Cy"]);
/// let letter = Signal::new('B');
/// let found = Memo::new(move || {
///     let letter = letter.get();
///     names.with(|names| names.iter().filter(|name| name.starts_with(letter)).count())
/// });
/// assert_eq!(found.get(), 1);
/// # });
/// ```
pub struct Memo<T> {
    handle: Handle,
    of: PhantomData<*const T>,
}

macro_rules! read {
    ($name:ident, $held:ty, $given:expr) => {
        impl<T> Clone for $name<T> {
            fn clone(&self) -> Self {
                *self
            }
        }

        impl<T> Copy for $name<T> {}

        impl<T> PartialEq for $name<T> {
            fn eq(&self, other: &Self) -> bool {
                self.handle == other.handle
            }
        }

        impl<T> Eq for $name<T> {}

        impl<T> fmt::Debug for $name<T> {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(
                    formatter,
                    "{} made at {}",
                    stringify!($name),
                    self.handle.made()
                )
            }
        }

        impl<T: 'static> $name<T> {
            /// Its value, which the closure that runs now follows.
            ///
            /// # Panics
            ///
            /// Once what made it is gone, naming where it was made and where it is read; where another
            /// interface's closure reads it.
            #[track_caller]
            pub fn get(&self) -> T
            where
                T: Clone,
            {
                self.read(Location::caller(), true, T::clone)
            }

            /// Reads its value in place, which the closure that runs now follows.
            ///
            /// # Panics
            ///
            #[doc = concat!("As [`", stringify!($name), "::get`].")]
            #[track_caller]
            pub fn with<R>(&self, read: impl FnOnce(&T) -> R) -> R {
                self.read(Location::caller(), true, read)
            }

            /// Its value as it is now, which nothing follows.
            ///
            /// # Panics
            ///
            /// Once what made it is gone.
            #[track_caller]
            pub fn get_untracked(&self) -> T
            where
                T: Clone,
            {
                self.read(Location::caller(), false, T::clone)
            }

            /// Reads its value in place as it is now, which nothing follows.
            ///
            /// # Panics
            ///
            /// Once what made it is gone.
            #[track_caller]
            pub fn with_untracked<R>(&self, read: impl FnOnce(&T) -> R) -> R {
                self.read(Location::caller(), false, read)
            }

            /// Its value, which the closure that runs now follows; none once what made it is gone: for
            /// what may outlive the part of the interface that it reads.
            #[track_caller]
            pub fn try_get(&self) -> Option<T>
            where
                T: Clone,
            {
                let at = Location::caller();
                self.handle.graph()?;
                Some(self.read(at, true, T::clone))
            }

            fn read<R>(&self, at: At, follows: bool, read: impl FnOnce(&T) -> R) -> R {
                let value = self.handle.value(at, follows);
                let held = borrowed(&value, &self.handle, at);
                let held: &$held = held.downcast_ref().expect("a value of its type");
                let given: fn(&$held) -> &T = $given;
                read(given(held))
            }
        }
    };
}

read!(Signal, T, |held| held);
read!(Memo, Option<T>, |held| held
    .as_ref()
    .expect("worked out before it is read"));

impl<T: 'static> Signal<T> {
    pub(crate) fn handle(&self) -> Handle {
        self.handle
    }

    /// A signal that holds `value`, which goes with what makes it: the view, a child made again, what
    /// [`Children::once`](crate::tree::Children::once) keeps.
    ///
    /// # Panics
    ///
    /// Outside a view and [`Ui::in_scope`].
    #[track_caller]
    #[must_use]
    pub fn new(value: T) -> Self {
        let at = Location::caller();
        Self {
            handle: making("a signal", at).signal(Rc::new(RefCell::new(value)), at),
            of: PhantomData,
        }
    }

    /// Gives it `value`. What reads it runs again before the next frame, unless it held an equal one.
    /// Once what made the signal is gone, nothing happens, and a message is logged.
    ///
    /// # Panics
    ///
    /// Within a closure that reads the signal's value in place.
    #[track_caller]
    pub fn set(&self, value: T)
    where
        T: PartialEq,
    {
        let at = Location::caller();
        let mut same = false;
        let changed = self.write(at, |held| {
            if *held == value {
                same = true;
                return None;
            }
            // The value before goes once nothing is borrowed: it may be the program's to end.
            Some(std::mem::replace(held, value))
        });
        if changed {
            self.handle.changed();
        } else if same {
            self.handle.confirmed();
        }
    }

    /// Changes its value in place by `change`. What reads it runs again before the next frame, whatever
    /// the change. Once what made the signal is gone, nothing happens, and a message is logged.
    ///
    /// # Panics
    ///
    /// Within a closure that reads the signal's value in place.
    #[track_caller]
    pub fn update<R>(&self, change: impl FnOnce(&mut T) -> R) {
        self.handle.read_in_place();
        if self.write(Location::caller(), |held| Some(change(held))) {
            self.handle.changed_in_part();
        }
    }

    /// Runs `change` on the value; whether it gave something, which is to be told.
    fn write<R>(&self, at: At, change: impl FnOnce(&mut T) -> Option<R>) -> bool {
        let Some(value) = to_write(&self.handle, at) else {
            return false;
        };
        let changed = {
            let mut held = borrowed_mut(&value, &self.handle, at);
            change(held.downcast_mut().expect("a value of its type"))
        };
        changed.is_some()
    }
}

/// What the source `handle` holds, for the write at `at`; none, which the log says, once it is gone, nor while a
/// builder is tried.
fn to_write(handle: &Handle, at: At) -> Option<graph::Value> {
    let Some(graph) = handle.graph() else {
        tracing::warn!(
            made = %handle.made(),
            written = %at,
            "a signal is written once what made it is gone: nothing changes"
        );
        return None;
    };
    // A builder tried for nothing changes nothing.
    if graph::current().is_some_and(|graph| graph.tries()) {
        return None;
    }
    Some(handle.held(&graph))
}

/// What a source holds, borrowed while the program writes it.
///
/// # Panics
///
/// While the program reads it in place.
fn borrowed_mut<'a>(
    value: &'a graph::Value,
    handle: &Handle,
    at: At,
) -> RefMut<'a, dyn std::any::Any> {
    value.try_borrow_mut().unwrap_or_else(|_| {
        panic!(
            "a signal made at {} is written at {at} while its value is read in place\n  fix: write it \
             once `with` or `update` has returned",
            handle.made()
        )
    })
}

impl<T: PartialEq + 'static> Memo<T> {
    /// A value that `work` works out from the signals that it reads, first when something asks for it. It
    /// goes with what makes it. Reading it panics where `work` reads the memo itself, or writes a signal
    /// that it reads.
    ///
    /// # Panics
    ///
    /// Outside a view and [`Ui::in_scope`].
    #[track_caller]
    #[must_use]
    pub fn new(work: impl Fn() -> T + 'static) -> Self {
        let at = Location::caller();
        let graph = making("a memo", at);
        let value: Rc<RefCell<Option<T>>> = Rc::default();
        let held = Rc::clone(&value);
        let work = Rc::new(move || {
            let worked = Some(work());
            if *held.borrow() == worked {
                return false;
            }
            let before = held.replace(worked);
            drop(before);
            true
        });
        Self {
            handle: graph.memo(value, work, at),
            of: PhantomData,
        }
    }
}

/// Who causes what runs now: the person, by an act that this answers, an agent, or the program, of itself.
/// The less trusted of several: what runs follows what they wrote. What it writes, makes and starts
/// carries the same, [without a word from the program](self#who-caused-it). For what leaves the interface,
/// a file's history, a message that comes back by a thread of the program's own, which then does it within
/// [`Ui::as_origin`]. In the host's own code, that of what the interface last told it; where there is none,
/// [`Origin::Program`].
///
/// ```
/// # use uwui::action::Origin;
/// # use uwui::signals::{Signal, cause, effect};
/// # fn view(title: Signal<String>, history: std::rc::Rc<std::cell::RefCell<Vec<(Origin, String)>>>) {
/// effect(move |_| history.borrow_mut().push((cause(), title.get())));
/// # }
/// ```
pub fn cause() -> Origin {
    graph::cause().unwrap_or(Origin::Program)
}

/// Runs `read`, what it reads read as it is now, which nothing follows: for a [`SignalList`], or a function
/// that reads signals of its own. One value alone has [`Signal::get_untracked`].
///
/// ```
/// # use uwui::signals::{SignalList, untracked};
/// # fn first(songs: SignalList<u64, String>) -> Option<String> {
/// untracked(|| songs.get(&songs.key_at(0)?))
/// # }
/// ```
pub fn untracked<R>(read: impl FnOnce() -> R) -> R {
    match graph::current() {
        Some(graph) => graph.untracked(read),
        None => read(),
    }
}

/// Runs `run` once what makes it is built, then again each time that a signal which it read changes,
/// before the next frame: for what is outside the elements, a file to write, a window to name, the focus.
/// The signals, the memos and the effects that it made go when it runs again, and it goes with what makes
/// it: made in a handler, it lasts as long as the handler's element. A value worked out from others is a [`Memo`], never a signal that an effect writes.
///
/// # Panics
///
/// Outside a view and [`Ui::in_scope`]; at a run that never ends, the effect writing what it reads.
#[track_caller]
pub fn effect(run: impl FnMut(&mut Ui) + 'static) {
    let at = Location::caller();
    let run = RefCell::new(run);
    making("an effect", at).effect(Rc::new(move |ui| (run.borrow_mut())(ui)), at);
}
