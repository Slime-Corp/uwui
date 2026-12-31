//! The rules of the style sheets, found by what they select.

use std::collections::{HashMap, HashSet};
use std::ops::Deref;

use super::{KindRef, Rule};
use crate::tree::{Class, Key};

/// The rules that an interface is styled with, in the order that they are applied. Each is held once by the
/// narrowest thing that it asks of an element, its key, a class or its kind, so that styling one looks at the
/// few that may select it and never at the others.
#[derive(Debug, Default)]
pub(crate) struct Rules {
    list: Vec<Rule>,
    by_name: HashMap<String, Vec<u32>>,
    by_number: HashMap<u64, Vec<u32>>,
    by_class: HashMap<String, Vec<u32>>,
    by_kind: HashMap<Named, Vec<u32>>,
    /// The kinds of which a rule styles a part.
    with_parts: HashSet<Named>,
    /// Those that ask for none of these.
    others: Vec<u32>,
}

/// What a kind is found by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Named {
    Own(usize),
    /// By its name, which two kinds that sheets name never share.
    Declared(&'static str),
}

impl From<KindRef> for Named {
    fn from(kind: KindRef) -> Self {
        match kind {
            KindRef::Own(kind) => Self::Own(kind.index()),
            KindRef::Declared(kind) => Self::Declared(kind.name),
        }
    }
}

impl From<Vec<Rule>> for Rules {
    fn from(list: Vec<Rule>) -> Self {
        let mut rules = Self::default();
        for (at, rule) in (0_u32..).zip(&list) {
            let selector = &rule.selector;
            if let (Some(kind), Some(_)) = (selector.kind, selector.part) {
                rules.with_parts.insert(kind.into());
            }
            if let Some(key) = &selector.key {
                // A number is written `#3`, which a program may give as a name too.
                if let Some(number) = key.strip_prefix('#').and_then(|key| key.parse().ok()) {
                    rules.by_number.entry(number).or_default().push(at);
                }
                rules.by_name.entry(key.clone()).or_default().push(at);
            } else if let Some(class) = selector.classes.first() {
                rules.by_class.entry(class.clone()).or_default().push(at);
            } else if let Some(kind) = selector.kind {
                rules.by_kind.entry(kind.into()).or_default().push(at);
            } else {
                rules.others.push(at);
            }
        }
        rules.list = list;
        rules
    }
}

impl Deref for Rules {
    type Target = [Rule];

    fn deref(&self) -> &[Rule] {
        &self.list
    }
}

impl Rules {
    /// Whether one of them styles a part of `kind`.
    pub(crate) fn style_parts_of(&self, kind: KindRef) -> bool {
        !self.with_parts.is_empty() && self.with_parts.contains(&kind.into())
    }

    /// Adds to `found`, in their order, the rules that may select an element of `kind`, `key` and `classes`:
    /// every one that does is among them.
    pub(crate) fn that_may_select(
        &self,
        kind: KindRef,
        mut key: &Key,
        classes: &[Class],
        found: &mut Vec<u32>,
    ) {
        while let Key::Repeated { key: of, .. } = key {
            key = of;
        }
        let keyed = match key {
            Key::Name(name) => self.by_name.get(&**name),
            Key::Index(number) => self.by_number.get(number),
            Key::Repeated { .. } => None,
        };
        let classed = classes
            .iter()
            .filter_map(|class| self.by_class.get(class.name()));
        for some in keyed
            .into_iter()
            .chain(classed)
            .chain(self.by_kind.get(&kind.into()))
        {
            found.extend(some);
        }
        found.extend(&self.others);
        found.sort_unstable();
        // An element may hold one class twice.
        found.dedup();
    }
}
