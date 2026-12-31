//! The modal roots of a target: the focus that each takes as it opens, and gives back as it closes.

use std::rc::Rc;

use super::{Focused, alive};
use crate::action::Origin;
use crate::host::TargetId;
use crate::signals::graph::{By, Graph};
use crate::tree::{ElementId, Kind, Node, Ui};

/// A modal root open on a target.
#[derive(Clone, Copy)]
pub(super) struct Modal {
    pub(super) root: ElementId,
    /// Who opened it, in whose name its first element takes the focus.
    by: Origin,
    /// The focus that it took, given back when it closes.
    before: Option<Focused>,
    opened: Opened,
    /// Whether an agent changed what it holds since it opened: what it brought, or left first, takes no focus
    /// of itself.
    changed: bool,
}

/// Since when a root that gives its first element the focus is open.
#[derive(Clone, Copy, Debug)]
pub(in crate::tree) struct Opened {
    /// The moment that it opened at.
    at: u32,
    /// Whether a frame showed all that it holds. A layer gives the focus once, as soon as it holds anything: one
    /// that shows is over.
    shown: bool,
}

impl Opened {
    pub(in crate::tree) fn now(graph: &Graph) -> Self {
        Self {
            at: graph.opens(),
            shown: false,
        }
    }

    /// Whether what `graph` runs now is an agent's hand in it: by what an agent did since it opened; or, once
    /// the person sees it and may be about to press, by the agent's older values too.
    fn is_changed_by_an_agent(self, graph: &Graph) -> bool {
        graph.an_agent_acts() && (self.shown || graph.an_agent_acts_since(self.at))
    }
}

impl Ui {
    /// Takes the focus from the roots below when `root`, a modal one, opens: on its own target,
    /// whose roots below it take no input while it is there.
    pub(in crate::tree) fn opened_modal(&mut self, root: ElementId, by: Origin) {
        self.stands_modal(Modal {
            root,
            by,
            before: None,
            opened: Opened::now(&self.lives.graph),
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
        self.settle_behaviours_press(t);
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

    /// What `id` holds, or how it looks, changed. By an agent's hand: where the root that holds it, a layer that
    /// has just opened or a modal one, was to give its first element the focus, it no longer does so of itself,
    /// or what the agent brought there would fall under the person's next key. A label alone changes nothing of
    /// it.
    pub(in crate::tree) fn note_agents_change(&mut self, id: ElementId) {
        let label = |node: &Node| matches!(node.element.kind, Kind::Label(_));
        if self.lives.graph.an_agent_acts() {
            self.note_agent(id, !self.node(id).is_some_and(label));
        }
    }

    /// The same for the children of `id`, a label or not.
    pub(in crate::tree) fn note_agents_children(&mut self, id: ElementId) {
        if self.lives.graph.an_agent_acts() {
            self.note_agent(id, true);
        }
    }

    /// The agent that acts changed `id`: other rows may show in a list of the same root, and, where the change
    /// `matters` to the focus, neither it nor who leaves it is the person's to answer for.
    fn note_agent(&mut self, id: ElementId, matters: bool) {
        let Some(root) = self.root_of(id) else {
            return;
        };
        let Some(t) = self.target_of(root) else {
            return;
        };
        let graph = Rc::clone(&self.lives.graph);
        let by = graph.acts_now();
        self.keep_agent(t, root, by);
        if !matters {
            return;
        }
        if let Some(held) = self.node_mut(root).and_then(|node| node.layer.as_mut())
            && held.opened.is_changed_by_an_agent(&graph)
        {
            held.takes_no_focus();
        }
        if !self.interaction.knows(t) {
            return;
        }
        let input = self.interaction.of_mut(t);
        let (focus, modal) = (
            input.focus,
            input.modals.iter_mut().find(|modal| modal.root == root),
        );
        if let Some(modal) = modal
            && modal.opened.is_changed_by_an_agent(&graph)
        {
            modal.changed = true;
        }
        if focus.is_some_and(|focus| self.within(focus, id)) {
            let record = self.frame_record(t);
            let before = record.focus_agents;
            record.focus_agents = Some(before.map_or(by, |before| before.least(by)));
        }
    }

    /// Notes that `by`, an agent, changed something in `root`, which `t`'s next frame shows.
    fn keep_agent(&mut self, t: TargetId, root: ElementId, by: By) {
        let least = |before: Option<By>| before.map_or(by, |before| before.least(by));
        let mut agents = std::mem::take(&mut self.frame_record(t).agents);
        match agents.iter_mut().find(|(each, _)| *each == root) {
            Some((_, before)) => *before = least(Some(*before)),
            None => {
                // A window that draws nothing would keep those gone.
                agents.retain(|&(each, _)| alive(&self.slots, each));
                agents.push((root, by));
            }
        }
        self.frame_record(t).agents = agents;
    }

    /// `to` draws `root` from now on, and no more `from`: what agents changed there shows in its frame.
    pub(super) fn draw_on_other(&mut self, root: ElementId, from: TargetId, to: TargetId) {
        self.draw_on(root, to);
        self.finish_motions_of(root);
        let agents = &mut self.frame_record(from).agents;
        let noted = agents.iter().position(|&(each, _)| each == root);
        if let Some((_, by)) = noted.map(|at| agents.swap_remove(at)) {
            self.keep_agent(to, root, by);
            // An agent may have had it follow what it stands over, or go of itself.
            self.uncovers(from, by);
        }
        self.note_agents_change(root);
    }

    /// Asks for the rows that `lists`, which a frame of `t` laid out, now show ([`Ui::changed_because_of`]).
    pub(in crate::tree) fn update_lists(&mut self, t: TargetId, lists: Vec<ElementId>) {
        for list in lists {
            let by = self.changed_because_of(t, list);
            self.as_caused_by(by, |ui| ui.update_rows(list));
        }
    }

    /// Because of whom a frame of `t` has `id` do something: the agent that changed something in the same
    /// root, or else the program itself, not whom the host heard last.
    pub(in crate::tree) fn changed_because_of(&mut self, t: TargetId, id: ElementId) -> By {
        let root = self.root_of(id);
        let mut agents = self.frame_record(t).agents.iter();
        let by = agents.find(|(each, _)| Some(*each) == root);
        by.map_or(By::PROGRAM, |&(_, by)| by)
    }

    /// The same, where the change may be in any root, or one gone: the least trusted agent of them all.
    pub(super) fn changed_because_of_any(&mut self, t: TargetId) -> By {
        let record = self.frame_record(t);
        let agents = record.agents.iter().map(|&(_, by)| by);
        let all = agents.chain(record.uncovered_by);
        all.fold(By::PROGRAM, By::least)
    }

    /// A root of `t` goes, because of who acts now: its next frame shows what lay under.
    pub(in crate::tree) fn root_goes(&mut self, t: TargetId) {
        self.changed_on(t);
        if self.lives.graph.an_agent_acts() {
            self.uncovers(t, self.lives.graph.acts_now());
        }
    }

    /// Notes that `by`, an agent, had a root go from `t`.
    fn uncovers(&mut self, t: TargetId, by: By) {
        let before = &mut self.frame_record(t).uncovered_by;
        *before = Some(before.map_or(by, |before| before.least(by)));
    }

    /// Drops the focus of `t` that its element can no longer hold. What the person had typed there is theirs,
    /// but what the program does of it comes of who changed the element.
    pub(super) fn settle_focus(&mut self, t: TargetId) {
        if let Some(focus) = self.interaction.of(t).focus
            && !self.focusable(focus)
        {
            let before = self.interaction.actions.len();
            self.focus_on(t, None);
            if let Some(by) = self.frame_record(t).focus_agents {
                self.come_of(before, by);
            }
        }
    }

    /// A frame of `t` showed its modal roots, but the rows that a list there has just asked for.
    pub(in crate::tree) fn showed(&mut self, t: TargetId) {
        if !self.interaction.knows(t) {
            return;
        }
        let asking: Vec<_> = self.asked.iter().map(|&id| self.root_of(id)).collect();
        for modal in &mut self.interaction.of_mut(t).modals {
            modal.opened.shown |= !asking.contains(&Some(modal.root));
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::Fonts;
    use crate::tree::RootSettings;

    #[test]
    fn a_window_that_draws_nothing_keeps_none_of_the_dialogs_that_an_agent_closed() {
        let mut ui = Ui::new(Fonts::new());
        ui.as_origin(Origin::Agent(7), |ui| {
            for _ in 0..100 {
                let settings = RootSettings::on(TargetId::MAIN).modal();
                let dialog = ui.add_root("dialog", settings, |s| s);
                ui.view(dialog, |children| {
                    children.add("send", crate::tree::Element::button("Send"), |_| {});
                });
                ui.remove(dialog);
            }
        });
        assert_eq!(ui.frame_record(TargetId::MAIN).agents.len(), 1);
    }
}
