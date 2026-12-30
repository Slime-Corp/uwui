//! Elements found by what they are and say, then used as a person uses them.

use uwui::host::{Input, TargetId};
use uwui::input::{ButtonState, Key, MouseButton, NamedKey, Pointer, ScrollDelta};
use uwui::tree::{ElementId, Meaning, Role, Ui};

use crate::{BEFORE_A_PRESS, Program, Tested, fail};

/// How many elements a failure names.
const NAMED: usize = 8;

/// What to do for an element out of sight.
pub(crate) const OUT_OF_SIGHT: &str =
    "scroll what holds it into sight first: `find` it, then `scroll`";

/// An element found, to use it once or look below it.
pub struct Found<'a, P: Program> {
    tested: &'a mut Tested<P>,
    meaning: Meaning,
}

impl<'a, P: Program> Found<'a, P> {
    /// The one element of `role` named `name` below the element of the path `above`, or anywhere.
    #[track_caller]
    pub(crate) fn below(
        tested: &'a mut Tested<P>,
        above: Option<&Meaning>,
        role: Role,
        name: &str,
    ) -> Self {
        let elements: Vec<Meaning> = tested
            .elements()
            .into_iter()
            .filter(|each| above.is_none_or(|above| is_below(&each.path, &above.path)))
            .collect();
        let mut matching = elements
            .iter()
            .filter(|each| each.role == role && each.name == name);
        let wanted = format!("{} {name:?}", role.name());
        let place = above.map_or(String::new(), |above| format!(" below {}", named(above)));
        let Some(found) = matching.next() else {
            if tested.windows().is_empty() {
                fail(
                    format!("no {wanted}: the program ended, or has no window open"),
                    "look for it before the window closes, or open one",
                );
            }
            let near: Vec<&Meaning> = elements
                .iter()
                .filter(|each| each.role == role || (!name.is_empty() && each.name == name))
                .collect();
            let there = listed(&near).unwrap_or_else(|| "nothing alike".to_owned());
            fail(
                format!("no {wanted}{place}"),
                &format!("name one that is there: {there}; `tree` tells them all"),
            );
        };
        let others: Vec<&Meaning> = matching.collect();
        if !others.is_empty() {
            let paths: String = others
                .iter()
                .take(NAMED)
                .map(|each| format!(", another at {}", each.path))
                .collect();
            fail(
                format!(
                    "{} elements are {wanted}{place}: the first at {}{paths}",
                    others.len() + 1,
                    found.path
                ),
                "find what holds the one meant first, then `find` below it",
            );
        }
        let meaning = found.clone();
        Self { tested, meaning }
    }

    /// The one element of `role` named `name` below this one.
    ///
    /// # Panics
    ///
    /// As [`Tested::find`].
    #[track_caller]
    pub fn find(self, role: Role, name: &str) -> Self {
        Self::below(self.tested, Some(&self.meaning), role, name)
    }

    /// What it means: its value, its states, its description.
    pub fn meaning(&self) -> &Meaning {
        &self.meaning
    }

    /// Clicks in the middle of what shows of it.
    ///
    /// # Panics
    ///
    /// Where a person could not: it is disabled, out of sight, or covered.
    #[track_caller]
    pub fn press(mut self) {
        self.click();
        self.tested.settle();
    }

    /// Clicks in it, selects all that it holds, and types `text` in its place, a character at a time. A
    /// field gives the program what it holds once it is left, or at `Enter`
    /// ([`Tested::press_keys`]).
    ///
    /// # Panics
    ///
    /// As [`Found::press`], and where it takes no text.
    #[track_caller]
    pub fn write(mut self, text: &str) {
        let id = self.meaning.id;
        if self.tested.ui().field_text(id).is_none() {
            fail(
                format!("{} takes no text", named(&self.meaning)),
                "write in a `TextInput`, or `press` this one",
            );
        }
        let target = self.click();
        self.tested.settle();
        self.tested.press_keys("Primary+A");
        if text.is_empty() {
            self.tested.press_keys("Backspace");
        }
        for character in text.chars() {
            let key = match character {
                '\n' => Key::Named(NamedKey::Enter),
                ' ' => Key::Named(NamedKey::Space),
                other => Key::Character(other.to_string()),
            };
            let types = crate::text_of(&key);
            self.tested.strike(target, key, types);
        }
        self.tested.settle();
    }

    /// Rests the pointer on it.
    ///
    /// # Panics
    ///
    /// Where it is out of sight or covered.
    #[track_caller]
    pub fn hover(mut self) {
        self.point();
        self.tested.settle();
    }

    /// Scrolls by `lines` of the wheel over it, down where it is above zero, up below.
    ///
    /// # Panics
    ///
    /// Where it is out of sight or covered.
    #[track_caller]
    pub fn scroll(mut self, lines: f32) {
        let target = self.point();
        let delta = ScrollDelta::Lines { x: 0.0, y: -lines };
        self.tested.give(target, Input::Wheel(delta));
        self.tested.settle();
    }

    /// Clicks in it, once a person's time before a press passed: the target that shows it.
    #[track_caller]
    fn click(&mut self) -> TargetId {
        self.tested.pass(BEFORE_A_PRESS);
        // The program may have changed it meanwhile.
        if let Some(meaning) = self.tested.ui().meaning_of(self.meaning.id) {
            self.meaning = meaning;
        }
        if self.meaning.state.shows_disabled() {
            fail(
                format!("{} is disabled", named(&self.meaning)),
                "do first what enables it, as a person would",
            );
        }
        let target = self.point();
        for state in [ButtonState::Pressed, ButtonState::Released] {
            let input = Input::PointerButton {
                pointer: Pointer::MOUSE,
                button: MouseButton::Left,
                state,
            };
            self.tested.give(target, input);
        }
        target
    }

    /// Moves the pointer to the middle of what shows of it: the target that shows it.
    #[track_caller]
    fn point(&mut self) -> TargetId {
        let id = self.meaning.id;
        let ui = self.tested.ui();
        let Some((target, meaning)) = target_of(ui, id).zip(ui.meaning_of(id)) else {
            fail(
                format!("{} is gone", named(&self.meaning)),
                "`find` it again after what the program did",
            );
        };
        let Some(bounds) = meaning.bounds else {
            fail(
                format!("{} is out of sight", named(&self.meaning)),
                OUT_OF_SIGHT,
            );
        };
        let x = bounds.x + bounds.width / 2.0;
        let y = bounds.y + bounds.height / 2.0;
        // What a press there reaches may mean nothing, as what dims the window behind a dialog.
        let Some((there, path)) = ui
            .element_at(target, x, y)
            .and_then(|there| Some((there, ui.path_text(there)?)))
        else {
            fail(
                format!("{} is kept from the pointer by a dialog", named(&meaning)),
                "answer the dialog first",
            );
        };
        if path != meaning.path
            && !is_below(&path, &meaning.path)
            && !is_below(&meaning.path, &path)
        {
            let by = ui.meaning_of(there).map_or_else(
                || "what lies".to_owned(),
                |covering| format!("{},", named(&covering)),
            );
            fail(
                format!("{} is covered by {by} at {path}", named(&meaning)),
                "close or move first what covers it",
            );
        }
        self.meaning = meaning;
        let pointer = Pointer::MOUSE;
        self.tested
            .give(target, Input::PointerMoved { pointer, x, y });
        target
    }
}

impl<P: Program> Tested<P> {
    /// What the windows' elements mean, in the order of the tree.
    fn elements(&self) -> Vec<Meaning> {
        let ui = self.ui();
        let windows = self.windows();
        ui.meaning()
            .into_iter()
            .filter(|each| {
                target_of(ui, each.id)
                    .is_some_and(|target| windows.iter().any(|window| window.target == target))
            })
            .collect()
    }

    /// The elements whose name or value is `text`.
    pub(crate) fn saying(&self, text: &str) -> Vec<Meaning> {
        self.elements()
            .into_iter()
            .filter(|each| each.name == text || each.value.as_deref() == Some(text))
            .collect()
    }

    /// What to ask for in the place of `text`, that nothing says: the elements that say it among other
    /// words, or in another case.
    pub(crate) fn near(&self, text: &str) -> String {
        let text = text.to_lowercase();
        let holds = |said: &str| !text.is_empty() && said.to_lowercase().contains(&text);
        let elements = self.elements();
        let near: Vec<&Meaning> = elements
            .iter()
            .filter(|each| holds(&each.name) || each.value.as_deref().is_some_and(holds))
            .collect();
        listed(&near).map_or_else(
            || "`tree` tells all that shows".to_owned(),
            |near| format!("ask for all that one says: near it, {near}"),
        )
    }
}

/// The target whose window shows the element `id`.
pub(crate) fn target_of(ui: &Ui, id: ElementId) -> Option<TargetId> {
    ui.root_settings(id).map(|settings| settings.target)
}

/// Whether the element at `path` lies below the one at `above`.
pub(crate) fn is_below(path: &str, above: &str) -> bool {
    path.strip_prefix(above)
        .is_some_and(|rest| rest.starts_with('/'))
}

/// An element as a failure names it.
pub(crate) fn named(meaning: &Meaning) -> String {
    format!("{} {:?}", meaning.role.name(), meaning.name)
}

/// The first of `elements`, as a failure names them; none for none.
fn listed(elements: &[&Meaning]) -> Option<String> {
    if elements.is_empty() {
        return None;
    }
    let shown: Vec<String> = elements
        .iter()
        .take(NAMED)
        .map(|each| match &each.value {
            Some(value) => format!("{} holding {value:?}", named(each)),
            None => named(each),
        })
        .collect();
    let more = match elements.len().saturating_sub(NAMED) {
        0 => String::new(),
        more => format!(" and {more} more"),
    };
    Some(format!("{}{more}", shown.join(", ")))
}
