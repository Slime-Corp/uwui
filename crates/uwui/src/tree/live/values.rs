//! The live values that elements show, read as their windows draw.

use super::Followed;
use crate::host::TargetId;
use crate::live::LiveValue;
use crate::tree::{ElementId, Ui};

/// A live value, and the elements that were given it: those that went, or were given another since, are
/// taken out as they are met.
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

    /// Whether `id` still shows `value`.
    fn shows_live(&self, id: ElementId, value: &LiveValue) -> bool {
        let values = self.held(id).into_iter().flat_map(|held| &held.values);
        values
            .filter_map(|(_, follow)| match &follow.value {
                Followed::Live { value, .. } => Some(value),
                _ => None,
            })
            .any(|each| each.is(value))
    }

    /// Whether a live value changed that an element of `target` shows.
    pub(super) fn live_values_changed(&self, target: TargetId) -> bool {
        self.lives.shown.iter().any(|shown| {
            shown.value.has_changed()
                && shown.by.iter().any(|&id| {
                    self.target_of(id) == Some(target) && self.shows_live(id, &shown.value)
                })
        })
    }

    /// Reads, once each, the live values that `target` shows and that changed, and gives them to every
    /// element that shows them.
    pub(super) fn read_live_values(&mut self, target: TargetId) {
        if !self
            .lives
            .shown
            .iter()
            .any(|shown| shown.value.has_changed())
        {
            return;
        }
        let mut all = std::mem::take(&mut self.lives.shown);
        for shown in &mut all {
            if !shown.value.has_changed() {
                continue;
            }
            shown.by.retain(|&id| self.shows_live(id, &shown.value));
            if shown
                .by
                .iter()
                .all(|&id| self.target_of(id) != Some(target))
            {
                continue;
            }
            let given = shown.value.read();
            for &id in &shown.by {
                self.give_live(id, &shown.value, given);
            }
        }
        all.retain(|shown| !shown.by.is_empty());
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
                Followed::Live { value: each, put } if each.is(value) => Some(*put),
                _ => None,
            });
        let mut kind = self.node(id).expect("held above").element.kind.clone();
        for put in puts {
            put(&mut kind, given);
        }
        self.follow_kind(id, kind);
    }
}
