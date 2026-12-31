//! For tests, with the feature `test-input` alone: the calls that this thread's widgets are given, and one of
//! them that panics. Without it, a call tells nothing here.

#[cfg(feature = "test-input")]
use std::cell::RefCell;

use super::{Act, Event};

#[cfg(feature = "test-input")]
thread_local! {
    static TRIAL: RefCell<Option<Trial>> = const { RefCell::new(None) };
}

#[cfg(feature = "test-input")]
struct Trial {
    made: Vec<&'static str>,
    /// The place of the call that panics, among those made.
    panics_at: Option<usize>,
}

/// Ends the trial, by a panic too.
#[cfg(feature = "test-input")]
struct Ends;

#[cfg(feature = "test-input")]
impl Drop for Ends {
    fn drop(&mut self) {
        TRIAL.take();
    }
}

/// What the call that [`calls`] has panic throws, which says nothing on the standard error.
#[cfg(feature = "test-input")]
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct Thrown;

/// Runs `run`, and gives the names of the calls that widgets were given meanwhile on this thread, in order,
/// the event or the act of each beside: `draw`, `input of Pressed`. The one at `panics_at` among them panics as
/// it ends, throwing [`Thrown`], which `run` catches, but `mount`, as it begins: its state is not the tree's yet.
///
/// # Panics
///
/// Where `run` calls this again: one runs at a time.
#[cfg(feature = "test-input")]
pub fn calls(panics_at: Option<usize>, run: impl FnOnce()) -> Vec<&'static str> {
    TRIAL.set(Some(Trial {
        made: Vec::new(),
        panics_at,
    }));
    let _ends = Ends;
    run();
    TRIAL
        .take()
        .map(|trial| trial.made)
        .expect("one runs at a time")
}

/// The call that `name` gives the name of ends.
#[cfg(feature = "test-input")]
pub(super) fn called(name: impl FnOnce() -> &'static str) {
    let panics = TRIAL.with_borrow_mut(|trial| {
        trial.as_mut().is_some_and(|trial| {
            trial.made.push(name());
            trial.panics_at == Some(trial.made.len() - 1)
        })
    });
    if panics {
        std::panic::resume_unwind(Box::new(Thrown));
    }
}

#[cfg(not(feature = "test-input"))]
pub(super) fn called(_: impl FnOnce() -> &'static str) {}

pub(super) fn of_event(event: &Event<'_>) -> &'static str {
    match event {
        Event::Key(_) => "input of Key",
        Event::Pressed { .. } => "input of Pressed",
        Event::Dragged { .. } => "input of Dragged",
        Event::Released { .. } => "input of Released",
        Event::PressLost => "input of PressLost",
        Event::FocusLost => "input of FocusLost",
    }
}

pub(super) fn of_act(act: &Act<'_>) -> &'static str {
    match act {
        Act::Press => "act of Press",
        Act::SetValue(_) => "act of SetValue",
    }
}
