//! What names an element: its key among its siblings, and the path of its keys, as text too.

use std::fmt;
use std::sync::Arc;

use super::{ElementId, Ui};

/// What names an element among its siblings, which whoever builds it gives: a name, or a number,
/// as the rows of a list are named by theirs. Keys are unique among siblings: a second child of one key is
/// [named by its rank](super::Children::add) too. The keys from a root down to an element are its path, which names
/// it for agents, tests and saved layouts.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Key {
    /// A name.
    Name(Arc<str>),
    /// A number.
    Index(u64),
    /// What uwui names a child whose key a sibling given before has. Never what a program gives, whose
    /// key of this kind is taken for a name, so that no other child is taken for it.
    #[non_exhaustive]
    Repeated {
        /// The key that both were given.
        key: Arc<Key>,
        /// Which of the children of that key this is, from 2.
        rank: usize,
    },
}

impl From<&str> for Key {
    fn from(name: &str) -> Self {
        Self::Name(name.into())
    }
}

impl From<String> for Key {
    fn from(name: String) -> Self {
        Self::Name(name.into())
    }
}

impl From<u64> for Key {
    fn from(index: u64) -> Self {
        Self::Index(index)
    }
}

impl From<usize> for Key {
    fn from(index: usize) -> Self {
        Self::Index(index as u64)
    }
}

impl fmt::Display for Key {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Name(name) => formatter.write_str(name),
            Self::Index(index) => write!(formatter, "#{index}"),
            Self::Repeated { key, rank } => write!(formatter, "{key}#{rank}"),
        }
    }
}

impl Key {
    /// Whether it is the name `name`.
    pub(super) fn is_named(&self, name: &str) -> bool {
        matches!(self, Self::Name(key) if **key == *name)
    }
}

/// Whether `text` names `key`, as a rule names a key: a name as it is, a number after `#`. One that names a key
/// names each child that was given it.
pub(super) fn named(key: &Key, text: &str) -> bool {
    match key {
        Key::Name(name) => **name == *text,
        Key::Index(index) => {
            text.strip_prefix('#')
                .and_then(|digits| digits.parse::<u64>().ok())
                == Some(*index)
        }
        Key::Repeated { key, .. } => named(key, text),
    }
}

impl Ui {
    /// The path of `id` as text: the key of its root ([`Ui::add_root`]), then its keys
    /// ([`Ui::path`]), joined by `/`, a name written as it is and a number after `#`:
    /// `window/bar/open`, `window/content/list/#57`, `palette/palette/search` for the palette of
    /// commands, `window/songs/song#2` for the second child [given one key](super::Children::add). A key's name that
    /// holds `/`, or that ends in `#` and digits, may not be read back ([`Ui::element_by_path`]).
    pub fn path_text(&self, id: ElementId) -> Option<String> {
        let root = self.root_of(id)?;
        let mut text = self.node(root)?.key.to_string();
        for key in self.path(id)? {
            text.push('/');
            text.push_str(&key.to_string());
        }
        Some(text)
    }

    /// The element that `path` names, written as [`Ui::path_text`] writes it. Where a child's own name is what
    /// the second child of another key is written as, `song#2`, the path is that of the first.
    pub fn element_by_path(&self, path: &str) -> Option<ElementId> {
        // A number after `#`, all of it digits.
        let number = |part: &str| {
            part.strip_prefix('#')
                .filter(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
                .and_then(|digits| digits.parse::<u64>().ok())
        };
        let key = |part: &str| number(part).map_or_else(|| Key::from(part), Key::Index);
        let mut parts = path.split('/');
        let mut among = &self.roots;
        let mut at = None;
        for part in &mut parts {
            let key = key(part);
            let keys = || {
                among
                    .iter()
                    .filter_map(|&id| Some((id, &self.node(id)?.key)))
            };
            // One whose own name is what another of a repeated key is written as comes first.
            let named = keys().find(|(_, each)| **each == key).or_else(|| {
                let mut repeated = keys().filter(|(_, key)| matches!(key, Key::Repeated { .. }));
                repeated.find(|(_, each)| each.to_string() == part)
            });
            let (id, _) = named?;
            (at, among) = (Some(id), &self.node(id)?.children);
        }
        at
    }
}
