//! A root of the tree: the target that it draws on, and how it stands there.

use super::{ElementId, Key, Ui};
use crate::host::TargetId;

/// The direction in which a root lays out its lines: its children's start and end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum LayoutDirection {
    /// The start is at the left.
    #[default]
    LeftToRight,
    /// The start is at the right: the layout mirrored.
    RightToLeft,
}

/// A root of the tree: the target it draws on, a window or any image that the host draws its display
/// list into, whose content area it fills, below the bar of the window's frame where uwui draws one
/// ([`Ui::set_window_frame`](super::Ui::set_window_frame)), at its target's size and scale ([`Ui::set_target_size`](super::Ui::set_target_size)); how it
/// lays out its lines; whether it is modal.
///
/// Roots are stacked in the order they are added, the last on top, drawn last; a root over another
/// takes the pointer where it acts, and lets it through elsewhere, as [`Ui::element_at`](super::Ui::element_at) says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct RootSettings {
    /// The direction of its lines.
    pub direction: LayoutDirection,
    /// Whether it is modal, as the root is added: while it is there, the roots below it on its
    /// target take no input, and the focus of its target stays among its elements, given back to
    /// the element that held it when it is removed. The roots of other targets go on as before.
    pub modal: bool,
    /// The target that it draws on, and whose input reaches it: a window, a region of the host's
    /// image, a texture ([`TargetId::MAIN`] for a host of one). A layer draws on the target of the
    /// root that it opens over, whatever this says
    /// (`docs/adr/0256-each-root-on-its-target-each-target-its-input-the-active-target-m6d5c3-cut-in-two.md`).
    pub target: TargetId,
    /// Whether it is the person's alone, as the root is added: the host's prompt that asks the
    /// person, or its mark of the agents attached. It stands above the program's roots, no agent
    /// reaches it ([`Origin::Agent`](crate::action::Origin::Agent)), and its elements take no
    /// action in the half second after its first frame or its window's focus
    /// ([`PERSON_ROOT_DELAY`](super::PERSON_ROOT_DELAY)), but for what takes a right away from an agent, which does not wait
    /// for the focus, and waits again where it moved. A style sheet gives its elements the fonts of
    /// their texts, before every family registered, and nothing else: their own styles lay them out
    /// and draw them
    /// (`docs/adr/0321-m6d9a3a2-cut-in-five-agents-attach-through-sockets-and-pipes-asked-each-time-or-granted-marked-and-named-the-windowed-checks-in-yuna.md`).
    pub person: bool,
}

impl RootSettings {
    /// A root on `target`, laid out from left to right, not modal.
    pub const fn on(target: TargetId) -> Self {
        Self {
            direction: LayoutDirection::LeftToRight,
            modal: false,
            target,
            person: false,
        }
    }

    /// The root, its lines laid out in `direction`.
    #[must_use]
    pub fn direction(mut self, direction: LayoutDirection) -> Self {
        self.direction = direction;
        self
    }

    /// The root, modal: the roots below it on its target take no input while it is there.
    #[must_use]
    pub fn modal(mut self) -> Self {
        self.modal = true;
        self
    }

    /// The root, the person's alone, which no agent reaches (the field [`person`](Self::person)).
    #[must_use]
    pub fn person(mut self) -> Self {
        self.person = true;
        self
    }
}

impl Ui {
    /// The scale of the target that `id` draws on, as its roots were last laid out.
    pub(crate) fn scale_of(&self, id: ElementId) -> f32 {
        self.node(id)
            .map_or(1.0, |node| self.laid_out_size(node.drawn_on).scale())
    }

    /// The settings of the root that `id` lies under: its direction and its target among them.
    pub fn root_settings(&self, id: ElementId) -> Option<RootSettings> {
        self.node(self.root_of(id)?)?.root
    }

    /// The root that `id` lies under.
    pub(crate) fn root_of(&self, id: ElementId) -> Option<ElementId> {
        let mut at = id;
        loop {
            match self.node(at)?.parent {
                Some(parent) => at = parent,
                None => return Some(at),
            }
        }
    }

    /// `key`, or, when an open root holds it, the first of its variants that none holds, as
    /// [`Ui::add_root`] says.
    pub(super) fn free_root_key(&self, key: Key) -> Key {
        let held = |key: &Key| {
            self.roots
                .iter()
                .any(|&root| self.node(root).is_some_and(|node| node.key == *key))
        };
        if !held(&key) {
            return key;
        }
        (2..)
            .map(|count: u64| match &key {
                Key::Name(name) => Key::from(format!("{name}-{count}")),
                Key::Index(index) => Key::Index(index + count - 1),
            })
            .find(|variant| !held(variant))
            .expect("a variant is free past every root")
    }

    /// The target that `id` draws on, its root's; none for an id that names nothing.
    pub(crate) fn target_of(&self, id: ElementId) -> Option<TargetId> {
        self.node(id).map(|node| node.drawn_on)
    }

    /// Gives `root` and every element below it `to`, the target that they draw on now, their
    /// transitions ended at once: they were placed on the old target's time, which the new
    /// target's frames do not read
    /// (`docs/adr/0258-each-target-its-frame-and-its-time-a-change-asks-for-its-targets-frame.md`).
    pub(crate) fn draw_on(&mut self, root: ElementId, to: TargetId) {
        let mut stack = vec![root];
        while let Some(id) = stack.pop() {
            let Some(node) = self.node_mut(id) else {
                continue;
            };
            node.drawn_on = to;
            let moves = node.motion.is_some() || node.reveal.is_some();
            stack.extend(node.children.iter().copied());
            if moves {
                self.finish_motion(id);
            }
        }
    }

    /// The target whose input `id` follows: its own, or the active target for an element that is
    /// in no root, whose input changes nothing.
    pub(crate) fn input_target(&self, id: ElementId) -> TargetId {
        self.target_of(id).unwrap_or(self.interaction.active())
    }

    /// The target that the root `root` draws on; [`TargetId::MAIN`] for an id that names no root.
    pub(crate) fn root_target(&self, root: ElementId) -> TargetId {
        self.target_of(root).unwrap_or(TargetId::MAIN)
    }

    /// The roots that draw on `target`, from the bottom.
    pub(crate) fn roots_on(&self, target: TargetId) -> Vec<ElementId> {
        self.roots
            .iter()
            .copied()
            .filter(|&root| self.root_target(root) == target)
            .collect()
    }
}
