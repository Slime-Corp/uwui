//! The live values that elements show, read as their windows draw.

use std::rc::Rc;

use super::{Follow, Followed};
use crate::host::TargetId;
use crate::live::LiveValue;
use crate::signals::graph::Id;
use crate::tree::{ElementId, Ui};

/// A live value, and the elements that show it, at least one.
pub(in crate::tree) struct Shown {
    value: LiveValue,
    by: Vec<ElementId>,
}

impl Ui {
    /// Notes that `id` shows `value`.
    pub(super) fn show_live(&mut self, id: ElementId, value: &LiveValue) {
        value.show_in(&self.lives.graph.tasks.woken);
        let shown = &mut self.lives.shown;
        match shown.iter_mut().find(|shown| shown.value.is(value)) {
            Some(shown) if shown.by.contains(&id) => {}
            Some(shown) => shown.by.push(id),
            None => shown.push(Shown {
                value: value.clone(),
                by: vec![id],
            }),
        }
    }

    /// Notes that `id`, which goes or is described again, shows none of `values` any more.
    pub(super) fn hide_live(&mut self, id: ElementId, values: &[(Id, Follow)]) {
        for (_, follow) in values {
            let Followed::Live { value, .. } = &follow.value else {
                continue;
            };
            let shown = &mut self.lives.shown;
            if let Some(at) = shown.iter().position(|shown| shown.value.is(value)) {
                shown[at].by.retain(|&each| each != id);
                if shown[at].by.is_empty() {
                    shown.swap_remove(at);
                }
            }
        }
    }

    /// Whether `target` shows a live value that changed.
    fn shows_change(&self, shown: &Shown, target: TargetId) -> bool {
        let on = |&id: &ElementId| self.target_of(id) == Some(target);
        shown.value.has_changed() && shown.by.iter().any(on)
    }

    /// Whether a live value changed that an element of `target` shows.
    pub(super) fn live_values_changed(&self, target: TargetId) -> bool {
        let mut shown = self.lives.shown.iter();
        shown.any(|shown| self.shows_change(shown, target))
    }

    /// Reads, once each, the live values that `target` shows and that changed, and gives them to every
    /// element that shows them.
    pub(super) fn read_live_values(&mut self, target: TargetId) {
        if !self.live_values_changed(target) {
            return;
        }
        let all = std::mem::take(&mut self.lives.shown);
        for shown in &all {
            if self.shows_change(shown, target) {
                let given = shown.value.read();
                for &id in &shown.by {
                    self.give_live(id, &shown.value, given);
                }
            }
        }
        self.lives.shown = all;
    }

    fn give_live(&mut self, id: ElementId, value: &LiveValue, given: f32) {
        let Some(held) = self.held(id) else {
            return;
        };
        let puts = held
            .values
            .iter()
            .filter_map(|(_, follow)| match &follow.value {
                Followed::Live { value: each, put } if each.is(value) => Some(Rc::clone(put)),
                _ => None,
            });
        let mut kind = self.node(id).expect("held above").element.kind.clone();
        for put in puts {
            put(&mut kind, given);
        }
        self.follow_kind(id, kind);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signals::Signal;
    use crate::tree::{Element, RootSettings};

    #[test]
    fn a_live_value_is_held_no_more_once_its_element_went_or_shows_another() {
        let mut ui = Ui::new(crate::text::Fonts::new());
        let root = ui.add_root("main", RootSettings::on(TargetId::MAIN), |s| s);
        let page = ui.in_scope(|| Signal::new(0_u64));
        ui.view(root, move |children| {
            children.live("page", Element::container(), move |children| {
                // Never written: only what shows it tells that it went.
                children.add(page.get(), Element::progress(LiveValue::new(1.0)), |_| {});
                children.add("bar", Element::progress(LiveValue::new(1.0)), |_| {});
            });
        });
        for turn in 1..=10 {
            page.set(turn);
            let _ = ui.frame(TargetId::MAIN);
        }
        assert_eq!(ui.lives.shown.len(), 2);
    }
}
