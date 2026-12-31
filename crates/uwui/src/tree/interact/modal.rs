//! The modal roots of a target: the focus that each takes as it opens, and gives back as it closes.

use super::{Focused, alive};
use crate::action::Origin;
use crate::host::TargetId;
use crate::tree::{ElementId, Ui};

/// A modal root open on a target.
#[derive(Clone, Copy)]
pub(super) struct Modal {
    pub(super) root: ElementId,
    /// Who opened it, in whose name its first element takes the focus.
    pub(super) by: Origin,
    /// The focus that it took, given back when it closes.
    before: Option<Focused>,
    /// Whether an agent changed what it holds since the focus last lay there: what it brought, or left
    /// first, takes no focus of itself.
    pub(super) changed: bool,
}

impl Ui {
    /// Takes the focus from the roots below when `root`, a modal one, opens: on its own target,
    /// whose roots below it take no input while it is there. `changed` says whether an agent changed it
    /// since the focus last lay there.
    pub(in crate::tree) fn opened_modal(&mut self, root: ElementId, by: Origin, changed: bool) {
        let Some(t) = self.target_of(root) else {
            return;
        };
        // A modal root of the program's, opened while the person is asked, waits below the
        // person's: the person's keeps the focus, and gives none back as it closes.
        if !self.is_persons(root) {
            let persons = self
                .interaction
                .of(t)
                .modals
                .iter()
                .position(|modal| self.is_persons(modal.root));
            if let Some(at) = persons {
                let modals = &mut self.interaction.of_mut(t).modals;
                let before = modals[at].before.take();
                let modal = Modal {
                    root,
                    by,
                    before,
                    changed,
                };
                modals.insert(at, modal);
                self.meaning_whole_on(t);
                return;
            }
        }
        let before = self.focused(t);
        self.focus_on(t, None);
        let modal = Modal {
            root,
            by,
            before,
            changed,
        };
        self.interaction.of_mut(t).modals.push(modal);
        // What every element of the roots below takes changed.
        self.meaning_whole_on(t);
    }

    /// The modal root `root` left `t`, removed or moved to another target: it leaves the focus
    /// that it took to the modal root above it, when what that one took went, or gives it back
    /// when it was the top one and nothing holds the focus. Gives it, if it was one of `t`'s modal
    /// roots.
    pub(super) fn modal_gone(&mut self, t: TargetId, root: ElementId) -> Option<Modal> {
        let input = self.interaction.of_mut(t);
        let at = input.modals.iter().position(|each| each.root == root)?;
        let modal = input.modals.remove(at);
        let before = modal.before;
        self.meaning_whole_on(t);
        let input = self.interaction.of_mut(t);
        match input.modals.get_mut(at) {
            Some(Modal { before: above, .. }) => {
                if above.is_none_or(|(id, _)| !alive(&self.slots, id)) {
                    *above = before;
                }
            }
            None => {
                if input.focus.is_none() {
                    self.focus_back(t, before);
                }
            }
        }
        Some(modal)
    }

    /// What `id` holds, or how it looks, changed. By an agent: where the root that holds it, a layer that has
    /// just opened or a modal one, was to give its first element the focus, it no longer does so of itself,
    /// or what the agent brought there would fall under the person's next key.
    pub(in crate::tree) fn note_agents_change(&mut self, id: ElementId) {
        if !self.lives.graph.an_agent_acts() {
            return;
        }
        let Some(root) = self.root_of(id) else {
            return;
        };
        if let Some(held) = self.node_mut(root).and_then(|node| node.layer.as_mut()) {
            held.keeps_the_focus();
        }
        let Some(t) = self.target_of(root) else {
            return;
        };
        if self.interaction.knows(t) {
            let modals = &mut self.interaction.of_mut(t).modals;
            if let Some(modal) = modals.iter_mut().find(|modal| modal.root == root) {
                modal.changed = true;
            }
        }
    }

    /// Has the top modal root of `t` take the focus when nothing of its own holds it.
    pub(super) fn settle_modal(&mut self, t: TargetId) {
        // A person's modal root, a prompt, gives none of its buttons the focus by itself: a key
        // pressed as it shows answers nothing.
        if let Some(&Modal {
            root: modal,
            by,
            changed,
            ..
        }) = self.interaction.of(t).modals.last()
            && !self.is_persons(modal)
        {
            let inside = self
                .interaction
                .of(t)
                .focus
                .is_some_and(|focus| self.root_of(focus) == Some(modal));
            if inside {
                if let Some(modal) = self.interaction.of_mut(t).modals.last_mut() {
                    modal.changed = false;
                }
            } else if !changed {
                self.focus_first_of(t, modal, by);
            }
        }
    }
}
