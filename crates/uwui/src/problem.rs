//! What is wrong in a program that runs on with it: a token that no list declared, a text that no font
//! draws, a shortcut that runs nothing. Nothing refuses it and the program is told nothing by a call:
//! the interface keeps it ([`Ui::problems`](crate::tree::Ui::problems)), a test fails on it, the log
//! holds it and an agent asks for it, everywhere in one form.
//!
//! ```text
//! src/list.rs:41:14: no list declares the token `row_gap`, a length: its fallback is taken
//!   fix: add it to the list that the program gives to `Ui::declare_tokens`
//! ```
//!
//! What a call refuses, a style sheet that does not read, is the call's own error, in the same form
//! ([`DocumentError`]).

use std::fmt;
use std::panic::Location;

use crate::document::{DocumentError, Fault};
use crate::theme::{KindName, StateName};

/// Something wrong in a program: where, what, and what to write instead. Shown on two lines, as
/// [`DocumentError`] is, without the place where it is not known.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Problem {
    /// Where it is written; none where only its name is known.
    pub place: Option<Place>,
    /// What is wrong.
    pub message: String,
    /// What to write instead, or to do.
    pub fix: String,
}

/// A place in a file of a program's, its code or its documents.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Place {
    /// The file: a document by the name that the program gave it; code by the path that the compiler
    /// gave, relative to the workspace for its members, absolute for others.
    pub file: String,
    /// The line, from 1.
    pub line: u32,
    /// The column, from 1, in characters.
    pub column: u32,
}

impl Problem {
    /// The problem `fault`, whose place is not known.
    pub(crate) fn new(fault: Fault) -> Self {
        Self {
            place: None,
            message: fault.message,
            fix: fault.fix,
        }
    }

    /// The problem `fault`, in the code at `place`.
    pub(crate) fn in_code(place: &Location<'_>, fault: Fault) -> Self {
        Self {
            place: Some(Place {
                file: place.file().to_owned(),
                line: place.line(),
                column: place.column(),
            }),
            ..Self::new(fault)
        }
    }
}

impl From<DocumentError> for Problem {
    fn from(error: DocumentError) -> Self {
        Self {
            place: Some(Place {
                file: error.document,
                line: error.line,
                column: error.column,
            }),
            message: error.message,
            fix: error.fix,
        }
    }
}

impl fmt::Display for Place {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}:{}:{}", self.file, self.line, self.column)
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(place) = &self.place {
            write!(formatter, "{place}: ")?;
        }
        write!(formatter, "{}\n  fix: {}", self.message, self.fix)
    }
}

/// What a problem comes from: one cause is told once, however many elements it reaches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Cause {
    /// A token that the themes lack.
    Lacking(&'static str),
    /// A token that an own style names and that no list declared.
    Undeclared(&'static str),
    /// A state of the pointer, written for a kind that the pointer never reaches.
    VainState(KindName, StateName),
    /// A stack of fonts of which there is none.
    NoFont(Vec<String>),
    /// An action that something names and that does not run.
    Action(String),
}

/// The problems of an interface, each cause told once.
#[derive(Debug, Default)]
pub(crate) struct Problems {
    told: Vec<Told>,
    /// Whether a problem was left out, past [`Problems::MOST`], since what they come from last changed.
    more: bool,
}

#[derive(Debug)]
struct Told {
    cause: Cause,
    problem: Problem,
    /// Whether it was found in what is the person's alone, which no agent reads.
    persons: bool,
    /// Whether it was found since what it comes from last changed.
    stands: bool,
}

impl Problems {
    /// The most problems kept: past them, the first ones are what to mend.
    const MOST: usize = 64;

    /// Keeps the problem of `cause`, which `make` writes, and logs it; `make` is not called for a cause
    /// told before. One found in what is the person's alone (`persons`) is another than the same found in
    /// the program's elements: an agent is told the second.
    pub(crate) fn tell(&mut self, cause: Cause, persons: bool, make: impl FnOnce() -> Problem) {
        let same = |told: &&mut Told| told.cause == cause && told.persons == persons;
        if let Some(told) = self.told.iter_mut().find(same) {
            told.stands = true;
            return;
        }
        // One that no longer stands leaves its place.
        if self.told.len() == Self::MOST
            && let Some(mended) = self.told.iter().position(|told| !told.stands)
        {
            self.told.remove(mended);
        }
        if self.told.len() == Self::MOST {
            if !std::mem::replace(&mut self.more, true) {
                tracing::warn!(
                    "more problems than the {} told: they are left out",
                    Self::MOST
                );
            }
            return;
        }
        let problem = make();
        tracing::warn!("{problem}");
        self.told.push(Told {
            cause,
            problem,
            persons,
            stands: true,
        });
    }

    /// The program gave its interface another look: what is still wrong with it is told again as the
    /// elements are styled, though logged no more.
    pub(crate) fn look_changed(&mut self) {
        self.change(|cause| !matches!(cause, Cause::Action(_)));
    }

    /// The program declared other actions: one that something names may run now.
    pub(crate) fn actions_changed(&mut self) {
        self.change(|cause| matches!(cause, Cause::Action(_)));
    }

    fn change(&mut self, changed: impl Fn(&Cause) -> bool) {
        self.more = false;
        for told in &mut self.told {
            told.stands &= !changed(&told.cause);
        }
    }

    /// The problems that stand, in the order found.
    pub(crate) fn standing(&self) -> impl Iterator<Item = &Problem> {
        self.told
            .iter()
            .filter(|told| told.stands)
            .map(|told| &told.problem)
    }

    /// Those that stand and that an agent may be told, and whether others were left out: none of what is
    /// the person's alone.
    #[cfg(any(feature = "unstable-agents", test))]
    pub(crate) fn for_agents(&self) -> (impl Iterator<Item = &Problem>, bool) {
        let standing = self.told.iter().filter(|told| told.stands && !told.persons);
        (standing.map(|told| &told.problem), self.more)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn problem(number: usize) -> Problem {
        Problem::new(Fault::new(format!("problem {number}"), "mend it"))
    }

    #[test]
    fn a_cause_is_told_once_and_stands_until_what_it_comes_from_changes() {
        let mut problems = Problems::default();
        let lacking = Cause::Lacking("gap");
        let action = Cause::Action("save".to_owned());
        problems.tell(lacking.clone(), false, || problem(1));
        problems.tell(lacking.clone(), false, || unreachable!("told before"));
        problems.tell(action, false, || problem(2));
        assert_eq!(problems.standing().count(), 2);
        problems.look_changed();
        let left: Vec<_> = problems.standing().cloned().collect();
        assert_eq!(left, [problem(2)]);
        problems.tell(lacking, false, || unreachable!("told before"));
        problems.actions_changed();
        let left: Vec<_> = problems.standing().cloned().collect();
        assert_eq!(left, [problem(1)]);
    }

    #[test]
    fn past_the_most_kept_the_others_are_left_out() {
        let mut problems = Problems::default();
        for number in 0..Problems::MOST + 9 {
            problems.tell(Cause::Action(number.to_string()), false, || problem(number));
        }
        assert_eq!(problems.standing().count(), Problems::MOST);
        assert!(problems.for_agents().1, "others were left out");
        // Once those are mended, the next ones take their places.
        problems.actions_changed();
        for number in 100..103 {
            problems.tell(Cause::Action(number.to_string()), false, || problem(number));
        }
        let left: Vec<_> = problems.standing().cloned().collect();
        assert_eq!(left, [problem(100), problem(101), problem(102)]);
        assert!(!problems.for_agents().1);
        assert_eq!(problems.told.len(), Problems::MOST);
    }

    #[test]
    fn what_is_the_persons_alone_is_told_to_no_agent() {
        let mut problems = Problems::default();
        problems.tell(Cause::Undeclared("gap"), true, || problem(1));
        assert_eq!(problems.standing().count(), 1);
        assert_eq!(problems.for_agents().0.count(), 0);
        problems.tell(Cause::Undeclared("gap"), false, || problem(2));
        let told: Vec<_> = problems.for_agents().0.cloned().collect();
        assert_eq!(told, [problem(2)]);
    }
}
