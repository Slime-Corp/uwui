//! How an interface goes: whole, whatever panics of what the program gave it (`docs/rules/crashes.md`).

use super::{Element, ElementId, Node, Ui};
use crate::drops::Drops;

impl Ui {
    /// Lets the interface go, as dropping it does, and gives how many of the things that the program gave it
    /// panicked as they went: the state and the description of a widget, a closure, a signal's value, a task.
    ///
    /// For who caught a panic that came out of this interface, and goes on without it: each of them goes in a
    /// catch of its own, so that none keeps another from going, and no panic comes out of here. No call of a
    /// widget is made, [`Behaviour::unmount`](crate::behaviour::Behaviour::unmount) among them: what a person
    /// was typing is told to no one.
    ///
    /// What one of these things holds goes with it, in the same catch: a state of two values that both
    /// panic as they go ends the process, as it would anywhere in Rust.
    ///
    /// ```
    /// use std::panic::{AssertUnwindSafe, catch_unwind};
    /// use uwui::{signals::effect, text::Fonts, tree::Ui};
    ///
    /// let mut ui = Ui::new(Fonts::new());
    /// ui.in_scope(|| effect(|_| panic!("a fault of the program's")));
    /// let run = catch_unwind(AssertUnwindSafe(|| ui.settle()));
    /// assert!(run.is_err());
    /// assert_eq!(ui.close(), 0, "nothing panicked again");
    /// ```
    pub fn close(mut self) -> usize {
        self.let_all_go()
    }

    /// Lets go of all that the program gave, each apart; gives how many panicked.
    fn let_all_go(&mut self) -> usize {
        let mut drops = Drops::default();
        // The states first: one may read a signal as it goes.
        for slot in &mut self.slots {
            if let Some(node) = slot.node.take() {
                node.let_go(&mut drops);
            }
        }
        self.behaviours.let_go(&mut drops);
        self.lives.let_go(&mut drops);
        drops.contained()
    }

    /// Frees `id` and the elements below it, then goes on with the first panic of what they held, if one
    /// panicked as it went.
    pub(super) fn free_subtree(&mut self, id: ElementId) {
        let mut drops = Drops::default();
        self.free_into(id, &mut drops);
        drops.rethrow();
    }

    /// Frees `id` and the elements below it, what each held dropped by `drops`. A field among them that holds
    /// what the person typed and did not commit gives it to the program as [`ActionKind::Committed`], as the
    /// focus leaving it would, though it no longer exists
    /// (`docs/adr/0319-m6d9a3a-cut-in-two-a-secret-field-drawn-masked-and-read-by-no-one-typing-kept-as-the-interface-changes.md`).
    ///
    /// [`ActionKind::Committed`]: crate::action::ActionKind::Committed
    fn free_into(&mut self, id: ElementId, drops: &mut Drops) {
        let slot = self.slots.get_mut(id.index as usize);
        let Some(slot) = slot.filter(|slot| slot.generation == id.generation) else {
            return;
        };
        let Some(mut node) = slot.node.take() else {
            return;
        };
        slot.generation = slot.generation.wrapping_add(1);
        if let Some(field) = node.field.as_mut()
            && let (Some(value), _) = field.commit(&node.element.kind)
        {
            self.commits_as_it_goes(id, value);
        }
        self.removed_for_waits(id, &node);
        self.note_anchor_gone(id);
        node = self.unmount(id, node);
        self.free.push(id.index);
        if let Some(held) = node.held.take() {
            self.let_go(id, *held, drops);
        }
        self.guard_given(id, None);
        let children = std::mem::take(&mut node.children);
        // Before the calls that tell its children: one that panicked would drop it as it unwinds.
        node.let_go(drops);
        for child in children {
            self.free_into(child, drops);
        }
    }
}

impl Drop for Ui {
    fn drop(&mut self) {
        let panicked = self.let_all_go();
        if panicked > 0 {
            tracing::error!("{panicked} of the things that an interface held panicked as it went");
        }
    }
}

impl Node {
    /// Drops what it holds of the program's, each apart.
    pub(super) fn let_go(mut self, drops: &mut Drops) {
        if let Some(living) = self.living.take() {
            drops.let_go(living);
        }
        if let Some(held) = self.held.take() {
            held.let_go(drops);
        }
        self.element.let_go(drops);
    }
}

impl Element {
    /// The same of a description.
    pub(super) fn let_go(mut self, drops: &mut Drops) {
        if let Some(bound) = self.bound.take() {
            bound.let_go(drops);
        }
        drops.let_go(self.kind);
    }
}
