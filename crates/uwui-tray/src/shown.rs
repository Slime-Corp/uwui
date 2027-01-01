//! What a program shows in the tray, the number of each line of its menu, and the presses that it did not take yet.

use std::collections::VecDeque;
use std::task::{Context, Poll, Waker};

use uwui_system::{ActivationToken, Image};

use crate::{Entry, Icon, Press};

/// How many presses wait for the program: a person makes few before they see what the first did.
pub(crate) const MOST: usize = 20;

/// The number of the icon itself, and of its menu whole.
pub(crate) const ITSELF: i32 = 0;

/// What the program and what talks with the system share.
#[derive(Debug, Default)]
pub(crate) struct Shown {
    icon: Option<Numbered>,
    /// The last number given to a line.
    last: i32,
    presses: VecDeque<(i32, ActivationToken)>,
    waker: Option<Waker>,
}

/// An icon, each line of its menu with its number.
#[derive(Clone, Debug, Default)]
pub(crate) struct Numbered {
    pub(crate) images: Vec<Image>,
    pub(crate) tooltip: String,
    /// None for a separator.
    pub(crate) lines: Vec<(i32, Option<Entry>)>,
}

/// Whether a person who sees `one` in the menu would take `other` for the same line.
fn same(one: Option<&Entry>, other: Option<&Entry>) -> bool {
    let seen = |entry: Option<&Entry>| {
        entry.map(|each| {
            let marked = each.checked.is_some();
            (each.name.clone(), each.label.clone(), marked)
        })
    };
    seen(one) == seen(other)
}

impl Shown {
    pub(crate) fn icon(&self) -> Option<&Numbered> {
        self.icon.as_ref()
    }

    /// Shows `icon`. A line that reads as one of the former's keeps its number, any other gets a new one: a person may have the former
    /// menu open, and presses what they see there, or nothing.
    pub(crate) fn show(&mut self, icon: Icon) {
        let mut former = self.icon.take().unwrap_or_default().lines;
        let lines = icon
            .lines
            .into_iter()
            .map(|line| {
                let kept = (former.iter()).position(|(_, each)| same(each.as_ref(), line.as_ref()));
                let number = kept.map_or_else(
                    || {
                        // After two thousand million, those of the first menus serve again.
                        self.last = self.last.checked_add(1).unwrap_or(ITSELF + 1);
                        self.last
                    },
                    |kept| former.swap_remove(kept).0,
                );
                (number, line)
            })
            .collect();
        let icon = Numbered {
            images: icon.images,
            tooltip: icon.tooltip,
            lines,
        };
        self.presses
            .retain(|&(number, _)| number == ITSELF || icon.chosen(number).is_some());
        self.icon = Some(icon);
    }

    pub(crate) fn hide(&mut self) {
        self.icon = None;
        self.presses.clear();
    }

    /// The person pressed the line `number`, or the icon [`ITSELF`]: who is to be woken, where that shows and may be chosen.
    pub(crate) fn press(&mut self, number: i32, token: ActivationToken) -> Option<Waker> {
        let icon = self.icon.as_ref()?;
        if number != ITSELF && icon.chosen(number).is_none() {
            return None;
        }
        if self.presses.len() == MOST {
            self.presses.pop_front();
        }
        self.presses.push_back((number, token));
        self.waker.take()
    }

    pub(crate) fn poll_pressed(&mut self, context: &mut Context<'_>) -> Poll<Press> {
        while let Some((number, token)) = self.presses.pop_front() {
            let entry = (self.icon.as_ref()).and_then(|icon| icon.chosen(number));
            if number == ITSELF || entry.is_some() {
                let entry = entry.map(|entry| entry.name.clone());
                return Poll::Ready(Press { entry, token });
            }
        }
        self.waker = Some(context.waker().clone());
        Poll::Pending
    }
}

impl Numbered {
    /// The entry of the number `number`, where a person may choose it.
    fn chosen(&self, number: i32) -> Option<&Entry> {
        let (_, line) = self.lines.iter().find(|(each, _)| *each == number)?;
        line.as_ref().filter(|entry| entry.enabled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn icon() -> Icon {
        Icon::new(Image::new(1, 1, [0; 4]).expect("an image"))
    }

    fn entry(name: &str) -> Entry {
        Entry::new(name, name.to_uppercase())
    }

    fn numbers(shown: &Shown) -> Vec<i32> {
        let icon = shown.icon().expect("an icon");
        icon.lines.iter().map(|(number, _)| *number).collect()
    }

    fn pressed(shown: &mut Shown) -> Option<Option<String>> {
        match shown.poll_pressed(&mut Context::from_waker(Waker::noop())) {
            Poll::Ready(press) => Some(press.entry),
            Poll::Pending => None,
        }
    }

    fn press(shown: &mut Shown, number: i32) {
        let _ = shown.press(number, ActivationToken::none());
    }

    #[test]
    fn a_line_keeps_its_number_while_it_reads_the_same() {
        let mut shown = Shown::default();
        shown.show(icon().entry(entry("a")).separator().entry(entry("b")));
        assert_eq!(numbers(&shown), [1, 2, 3]);
        // Moved, greyed, and one more before it.
        shown.show(
            icon()
                .entry(entry("c"))
                .entry(entry("b").disabled())
                .separator()
                .separator()
                .entry(entry("a")),
        );
        assert_eq!(numbers(&shown), [4, 3, 2, 5, 1]);
        // Another label, another name, or a mark where there was none.
        shown.show(
            icon()
                .entry(Entry::new("a", "Another"))
                .entry(Entry::new("other", "B"))
                .entry(entry("c").checked(true)),
        );
        assert_eq!(numbers(&shown), [6, 7, 8]);
        shown.show(icon().entry(entry("c").checked(false)));
        assert_eq!(numbers(&shown), [8]);
        // Hidden and shown again, nothing of the former counts.
        shown.hide();
        shown.show(icon().entry(entry("c").checked(false)));
        assert_eq!(numbers(&shown), [9]);
    }

    #[test]
    fn two_lines_that_read_the_same_have_two_numbers() {
        let mut shown = Shown::default();
        for _ in 0..2 {
            shown.show(icon().entry(entry("a")).entry(entry("a")));
            let mut numbers = numbers(&shown);
            numbers.sort_unstable();
            assert_eq!(numbers, [1, 2]);
        }
    }

    #[test]
    fn a_press_counts_for_what_still_shows_and_may_be_chosen() {
        let mut shown = Shown::default();
        press(&mut shown, ITSELF);
        assert_eq!(pressed(&mut shown), None, "nothing shows");

        let menu = || icon().entry(entry("a")).separator().entry(entry("b"));
        shown.show(menu().entry(entry("grey").disabled()));
        for number in [1, 2, 3, 4, 5, -1, ITSELF] {
            press(&mut shown, number);
        }
        for expected in [Some("a"), Some("b"), None] {
            assert_eq!(pressed(&mut shown), Some(expected.map(str::to_owned)));
        }
        assert_eq!(pressed(&mut shown), None);

        // Pressed, then gone or greyed before the program took it.
        for number in [1, 3, ITSELF] {
            press(&mut shown, number);
        }
        shown.show(icon().entry(entry("a").disabled()).entry(entry("b")));
        assert_eq!(pressed(&mut shown), Some(Some("b".to_owned())));
        assert_eq!(pressed(&mut shown), Some(None));
        press(&mut shown, ITSELF);
        shown.hide();
        shown.show(menu());
        assert_eq!(pressed(&mut shown), None);
    }

    #[test]
    fn the_last_presses_alone_wait() {
        let mut shown = Shown::default();
        shown.show(icon().entry(entry("a")).entry(entry("b")));
        press(&mut shown, 1);
        for _ in 0..MOST {
            press(&mut shown, 2);
        }
        for _ in 0..MOST {
            assert_eq!(pressed(&mut shown), Some(Some("b".to_owned())));
        }
        assert_eq!(pressed(&mut shown), None);
    }
}
