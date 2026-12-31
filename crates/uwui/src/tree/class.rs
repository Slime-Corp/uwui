//! The classes of an element, by which the rules of a style sheet select it and the shortcuts of a scope hear
//! it, and what is told of one that nothing names.

use std::fmt;

use super::{ElementId, Ui};
use crate::document::{Fault, near_or};
use crate::problem::{Cause, Problem};
use crate::signals::graph::At;

/// A class that an element holds, by its name ([`Element::class`](crate::tree::Element::class)). It is
/// compared with another, or with a text, by its name alone.
#[derive(Clone)]
pub struct Class {
    name: String,
    /// Where the program gives it; none for one of uwui's own, which a sheet need not name.
    made: Option<At>,
}

impl Class {
    /// The class `name`, which the program gives at `made`.
    pub(super) fn given(name: String, made: At) -> Self {
        Self {
            name,
            made: Some(made),
        }
    }

    /// The class `name` of an element that uwui itself shows.
    pub(super) fn own(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            made: None,
        }
    }

    /// Its name.
    pub fn name(&self) -> &str {
        &self.name
    }
}

impl fmt::Debug for Class {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.name.fmt(formatter)
    }
}

impl PartialEq for Class {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}

impl Eq for Class {}

impl PartialEq<&str> for Class {
    fn eq(&self, name: &&str) -> bool {
        self.name == *name
    }
}

/// In the order of their names.
pub(super) fn sort(classes: &mut [Class]) {
    classes.sort_unstable_by(|one, other| one.name.cmp(&other.name));
}

impl Ui {
    /// Tells, in a debug build, of each class of `id` that nothing names: no rule of the style sheets, once
    /// the program gave any, and no scope of its shortcuts. One that starts with `$`, which no sheet can
    /// name, is the program's own mark.
    pub(super) fn tell_unnamed_classes(&mut self, id: ElementId, persons: bool) {
        if !cfg!(debug_assertions) || self.rules.is_empty() {
            return;
        }
        let Some(node) = self.node(id) else {
            return;
        };
        let unnamed = node.element.classes.iter().filter_map(|class| {
            let made = class.made?;
            let named = class.name.starts_with('$')
                || self.classes_named().any(|named| named == class.name)
                || self.problems.tells_class(&class.name, persons);
            (!named).then(|| (class.name.clone(), made))
        });
        // None for nearly every element: nothing is allocated then.
        let unnamed: Vec<_> = unnamed.collect();
        for (class, made) in unnamed {
            let mut problems = std::mem::take(&mut self.problems);
            problems.tell(Cause::Class(class.clone()), persons, || {
                let otherwise = format!(
                    "select it in a rule, `select {{ classes {class}; }}`, or leave it out; one that the program \
                     alone reads starts with a `$`"
                );
                let fault = Fault::new(
                    format!(
                        "nothing names the class `{class}`: no rule of a style sheet, no scope of the shortcuts"
                    ),
                    near_or(&class, self.classes_named(), &otherwise),
                );
                Problem::in_code(made, fault)
            });
            self.problems = problems;
        }
    }

    /// The classes that the rules select an element or what lies within it by, and the scopes of the
    /// shortcuts.
    fn classes_named(&self) -> impl Iterator<Item = &str> {
        let selected = self.rules.iter().flat_map(|rule| {
            let inside = rule.selector.inside.as_ref();
            let above = inside.and_then(|ancestor| ancestor.class.as_ref());
            rule.selector.classes.iter().chain(above)
        });
        selected.map(String::as_str).chain(self.scopes_bound())
    }

    /// The shortcuts changed, and with them what their scopes name.
    pub(super) fn tell_classes_again(&mut self) {
        if !cfg!(debug_assertions) || self.rules.is_empty() {
            return;
        }
        self.problems.scopes_changed();
        let all: Vec<ElementId> = self.nodes().map(|(id, _)| id).collect();
        for id in all {
            self.tell_unnamed_classes(id, self.is_persons(id));
        }
    }
}
