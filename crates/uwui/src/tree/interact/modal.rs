//! The modal roots of a target: the focus that each takes as it opens, and gives back as it closes.

use std::rc::Rc;

use super::{Focused, alive};
use crate::action::Origin;
use crate::host::TargetId;
use crate::tree::{ElementId, Ui};

/// A modal root open on a target.
#[derive(Clone, Copy)]
pub(super) struct Modal {
    pub(super) root: ElementId,
    /// Who opened it, in whose name its first element takes the focus.
    by: Origin,
    /// The focus that it took, given back when it closes.
    before: Option<Focused>,
    /// The moment that it opened at.
    opened: u32,
    /// Whether a frame showed it.
    shown: bool,
    /// Whether an agent changed what it holds since it opened: what it brought, or left first, takes no focus
    /// of itself.
    changed: bool,
}

impl Ui {
    /// Takes the focus from the roots below when `root`, a modal one, opens: on its own target,
    /// whose roots below it take no input while it is there.
    pub(in crate::tree) fn opened_modal(&mut self, root: ElementId, by: Origin) {
        self.stands_modal(Modal {
            root,
            by,
            before: None,
            opened: self.lives.graph.opens(),
            shown: false,
            changed: false,
        });
    }

    /// The same for `modal`, open before on another target or not: it takes the focus of its own.
    pub(super) fn stands_modal(&mut self, mut modal: Modal) {
        let root = modal.root;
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
                modal.before = modals[at].before.take();
                modals.insert(at, modal);
                self.meaning_whole_on(t);
                return;
            }
        }
        modal.before = self.focused(t);
        self.focus_on(t, None);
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

    /// What `id` holds, or how it looks, changed. By what an agent did since: where the root that holds it, a
    /// layer that has just opened or a modal one, was to give its first element the focus, it no longer does
    /// so of itself, or what the agent brought there would fall under the person's next key.
    pub(in crate::tree) fn note_agents_change(&mut self, id: ElementId) {
        self.note_agents(id, false);
    }

    /// The same for the children of `id`: of what the program brings in a dialog that shows already, by what
    /// an agent wrote before it opened, too.
    pub(in crate::tree) fn note_agents_children(&mut self, id: ElementId) {
        self.note_agents(id, true);
    }

    fn note_agents(&mut self, id: ElementId, children: bool) {
        if !self.lives.graph.an_agent_acts() {
            return;
        }
        let Some(root) = self.root_of(id) else {
            return;
        };
        let graph = Rc::clone(&self.lives.graph);
        if let Some(held) = self.node_mut(root).and_then(|node| node.layer.as_mut())
            && (held.waits_since()).is_some_and(|opened| graph.an_agent_acts_since(opened))
        {
            held.takes_no_focus();
        }
        let Some(t) = self.target_of(root) else {
            return;
        };
        if self.interaction.knows(t) {
            let modals = &mut self.interaction.of_mut(t).modals;
            if let Some(modal) = modals.iter_mut().find(|modal| modal.root == root)
                && ((children && modal.shown) || graph.an_agent_acts_since(modal.opened))
            {
                modal.changed = true;
            }
        }
    }

    /// Has the top modal root of `t` take the focus when nothing of its own holds it.
    pub(super) fn settle_modal(&mut self, t: TargetId) {
        let Some(&modal) = self.interaction.of(t).modals.last() else {
            return;
        };
        let focus = self.interaction.of(t).focus;
        let inside = focus.is_some_and(|focus| self.root_of(focus) == Some(modal.root));
        // A person's modal root, a prompt, gives none of its buttons the focus by itself: a key
        // pressed as it shows answers nothing.
        if !inside && !modal.changed && !self.is_persons(modal.root) {
            self.focus_first_of(t, modal.root, modal.by);
        }
        for modal in &mut self.interaction.of_mut(t).modals {
            modal.shown = true;
        }
    }
}
