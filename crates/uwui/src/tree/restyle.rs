//! The style of each element, made again as something that it depends on changes, and shared with those alike.

use std::rc::Rc;
use std::sync::Arc;

use super::bases::kind_name;
use super::{ElementId, ElementState, Kind, Node, Ui, holds};
use crate::behaviour::PartStyles;
use crate::style::{Display, OWN_STATES, OwnStyle, Style, state_bit};
use crate::theme::{KindRef, StateName};

/// The styles made that are kept for one set of rules, past which an element's style that the
/// others are not is made again each time: what elements of styles of their own, sized each its
/// way, would otherwise keep.
const STYLES_PER_RULES: usize = 64;

impl Ui {
    /// Marks the style of every element made again, what they shared forgotten.
    pub(super) fn style_all_again(&mut self) {
        self.styles.clear();
        for root in self.roots.clone() {
            self.mark_style_subtree(root);
        }
    }

    /// Marks the style of `id` and of every element below it made again: rules may select them by
    /// an ancestor.
    pub(super) fn mark_style_subtree(&mut self, id: ElementId) {
        let mut stack = vec![id];
        while let Some(id) = stack.pop() {
            self.mark_style(id);
            if let Some(node) = self.node(id) {
                stack.extend(node.children.iter().copied());
            }
        }
    }

    /// Makes the style of `id` again from the rules that select it and its element's own, and marks
    /// it laid out or drawn again as the style changed; `false` for an id that names nothing.
    pub(super) fn restyle(&mut self, id: ElementId) -> bool {
        if self.node(id).is_none() {
            return false;
        }
        let Gives {
            mut style,
            parts,
            text_ratio,
            ..
        } = self.made_for(id);
        // What a folded section holds is not laid out, drawn nor reached, as an element of no
        // display: its style says so, which every walk of the tree reads.
        if self.folded(id) && style.layout.display != Display::None {
            let mut hidden = (*style).clone();
            hidden.layout.display = Display::None;
            style = Arc::new(hidden);
        }
        let node = self.node_mut(id).expect("styled above");
        node.changed.style = false;
        if node.text_ratio != text_ratio {
            node.text_ratio = text_ratio;
            // A list's rows take the ratio of its text.
            if matches!(node.element.kind, Kind::List { .. }) {
                self.mark_layout(id);
            }
        }
        let node = self.node_mut(id).expect("styled above");
        // The states that answer a person, kept at every styling, so that a later change of
        // another state is not taken for theirs.
        let person = person_states(&node.state);
        let by_person = person != node.person_states;
        node.person_states = person;
        if let Some(living) = &mut node.living {
            living.restyled(parts, by_person);
        }
        let target = Arc::clone(node.target());
        if *target != *style {
            // The border's width cuts what scrolls inside, and a control's size lays out its
            // marks: placed again with a layout.
            let layout = target.layout != style.layout
                || target.text.style != style.text.style
                || target.paint.border_width != style.paint.border_width
                || target.control.size != style.control.size;
            let shown = target.layout.display != style.layout.display;
            let first = !node.styled;
            node.styled = true;
            node.changed.paint = true;
            self.show_style(id, style, first, by_person);
            if layout {
                self.mark_layout(id);
            }
            // A field's text is laid out in its style; an element hidden or shown again takes
            // what it holds out of the meaning, or puts it back.
            self.mark_meaning(id);
            if shown {
                self.mark_meaning_below(id);
                self.mark_meaning_above(id);
            }
        } else {
            node.styled = true;
            if node.motion.is_none() {
                node.style = style;
            }
        }
        self.touch(id);
        true
    }

    /// The style that the rules and its own style give `id`, shared with the elements alike.
    fn made_for(&mut self, id: ElementId) -> Gives {
        let persons = self.is_persons(id);
        // The rules that select it, gathered in a list kept from one element to the next, so that
        // styling an element allocates nothing when its style was made before.
        let mut selected = std::mem::take(&mut self.selected);
        self.select(id, &mut selected);
        let node = self.node(id).expect("styled above");
        let kind = kind_name(&node.element.kind);
        let base = self.base_place(kind);
        let held = own_states_held(node);
        self.tell_of_element(id, persons);
        let own = &self.node(id).expect("styled above").element.style;
        // Elements of one own style, of kinds of one base, in the same own states, that the same
        // rules select share what they make; those of a person's root, few, share nothing.
        let alike = |made: &&Made| {
            made.base == base && made.kind == kind && made.held == held && made.own.same(own)
        };
        let before = self.styles.get(selected.as_slice()).filter(|_| !persons);
        let made = before.and_then(|made| made.iter().find(alike));
        let gives = if let Some(made) = made.map(|made| made.gives.clone()) {
            made
        } else {
            let own = own.clone();
            self.tell_undeclared(own.tokens(), persons);
            let (style, text_ratio) = self.compose(base, &selected, &own, held, persons);
            let style = Arc::new(style);
            // No rule of the program's draws a part of a question put to the person.
            let parts = (!persons)
                .then(|| self.compose_parts(kind, &selected, (&style, text_ratio)))
                .flatten();
            let gives = Gives {
                fontless: self.fonts.lack(&style.text.style.fonts),
                style,
                parts,
                text_ratio,
            };
            if !persons {
                let alike = self.styles.entry(selected.clone()).or_default();
                if alike.len() < STYLES_PER_RULES {
                    alike.push(Made {
                        base,
                        kind,
                        held,
                        own,
                        gives: gives.clone(),
                    });
                }
            }
            gives
        };
        if gives.fontless {
            self.tell_no_font(id, &gives.style, persons);
        }
        if let Some(wrong) = gives.style.text.style.not_finite() {
            self.tell_not_finite(id, wrong, persons);
        }
        self.selected = selected;
        gives
    }
}

/// A style made, kept for the elements that the same rules select, of a kind of the same base, of
/// the same own style, in the same own states, which share it.
#[derive(Debug)]
pub(super) struct Made {
    /// The place in `Ui::bases` of the base that it started from.
    base: u16,
    /// Their kind, whose parts another of one base has not.
    kind: KindRef,
    /// The own states that held, of those that the own style writes.
    held: u8,
    /// The elements' own style.
    own: OwnStyle,
    gives: Gives,
}

/// What they share, given to each without a copy of what it was found by: styling an element whose style was
/// made before allocates nothing.
#[derive(Clone, Debug)]
struct Gives {
    style: Arc<Style>,
    /// How the rules style the parts of its kind.
    parts: Option<Rc<PartStyles>>,
    /// What the user's size of text multiplied its text by.
    text_ratio: f32,
    /// Whether its fonts draw nothing.
    fontless: bool,
}

/// The states of `states` that answer a person, `Hovered`, `Pressed` and `FocusVisible`, by their
/// bits: a transition that one of them starts follows the host's clock
/// (`docs/adr/0227-the-time-that-motion-reads.md`).
fn person_states(states: &ElementState) -> u8 {
    [
        StateName::Hovered,
        StateName::Pressed,
        StateName::FocusVisible,
    ]
    .into_iter()
    .filter(|&state| holds(states, state))
    .fold(0, |bits, state| bits | state_bit(state))
}

/// The own states that hold for `node`, of those that its own style writes, a bit for each.
fn own_states_held(node: &Node) -> u8 {
    OWN_STATES
        .iter()
        .filter(|&&state| holds(&node.state, state))
        .fold(0, |held, &state| held | state_bit(state))
        & node.element.style.states()
}
