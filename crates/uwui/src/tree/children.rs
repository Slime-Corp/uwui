//! What a builder gives an element: its children, matched with those that it gave before by their
//! keys, and what a child described again has the next frame do again.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use super::{Element, ElementId, Key, Kind, Node, TargetId, Ui, field, fonts};

/// The children that a builder gives an element ([`Ui::build`]), matched with those it gave
/// before by their keys.
pub struct Children<'a> {
    ui: &'a mut Ui,
    parent: ElementId,
    /// The element whose builder runs.
    owner: ElementId,
    /// The children before, by their keys.
    before: HashMap<Key, ElementId>,
    /// The children given, in their order.
    given: Vec<ElementId>,
    /// Their keys.
    keys: HashSet<Key>,
}

impl<'a> Children<'a> {
    pub(super) fn new(ui: &'a mut Ui, parent: ElementId, owner: ElementId) -> Self {
        let before = ui
            .node(parent)
            .map(|node| node.children.clone())
            .unwrap_or_default()
            .into_iter()
            .filter_map(|child| Some((ui.node(child)?.key.clone(), child)))
            .collect();
        Self {
            ui,
            parent,
            owner,
            before,
            given: Vec::new(),
            keys: HashSet::new(),
        }
    }

    /// Adds the child `element` under `key`, its own children given by `children`: the child of
    /// that key and kind built before, kept, or a new one.
    ///
    /// # Panics
    ///
    /// If a sibling given before has the same key.
    pub fn add(
        &mut self,
        key: impl Into<Key>,
        element: Element,
        children: impl FnOnce(&mut Children<'_>),
    ) -> ElementId {
        let id = self.place(key.into(), element);
        let mut grandchildren = Children::new(self.ui, id, self.owner);
        children(&mut grandchildren);
        grandchildren.finish();
        id
    }

    /// Adds the child `element` under `key`, as [`Children::add`] does, whose children another
    /// builder gives, through [`Ui::build`] on the id it returns: a panel that its own revision
    /// builds again. Its children are kept as they are.
    ///
    /// # Panics
    ///
    /// If a sibling given before has the same key.
    pub fn add_slot(&mut self, key: impl Into<Key>, element: Element) -> ElementId {
        self.place(key.into(), element)
    }

    /// Puts the child `element` under `key` among the children given.
    fn place(&mut self, key: Key, element: Element) -> ElementId {
        assert!(
            self.keys.insert(key.clone()),
            "two siblings of the key `{key}`"
        );
        let id = match self.kept(&key, &element.kind) {
            Some(id) => {
                self.ui.describe(id, element);
                id
            }
            None => self.make(key, element),
        };
        self.given.push(id);
        id
    }

    /// The child of `key` and of the kind of `kind` given before; one of another kind under the key is
    /// removed.
    fn kept(&mut self, key: &Key, kind: &Kind) -> Option<ElementId> {
        let before = self.before.remove(key)?;
        let same = self.ui.node(before).is_some_and(|node| {
            std::mem::discriminant(&node.element.kind) == std::mem::discriminant(kind)
        });
        if !same {
            self.ui.free_subtree(before);
            self.ui.forget(before);
        }
        same.then_some(before)
    }

    /// A new child `element` under `key`.
    fn make(&mut self, key: Key, element: Element) -> ElementId {
        let drawn_on = self
            .ui
            .node(self.parent)
            .map_or(TargetId::MAIN, |parent| parent.drawn_on);
        let mut node = Node::new(key, element, drawn_on);
        node.parent = Some(self.parent);
        node.owner = Some(self.owner);
        let id = self.ui.insert(node);
        self.ui.restyled.push(id);
        id
    }

    /// For the children of a list, the rows that show: those to add, keyed by their numbers.
    /// Empty for another element, or a list not yet laid out.
    pub fn rows(&self) -> Range<usize> {
        self.ui.visible_rows(self.parent)
    }

    /// The place of the chosen tab of `bar`, a bar of tabs that this builder added, among its
    /// tabs: the builder shows its panel. A control of segments' and a list to choose from's choice
    /// too; 0 for another element.
    pub fn chosen(&self, bar: ElementId) -> usize {
        self.ui.chosen(bar).unwrap_or(0)
    }

    /// Puts the children given in place, removes those not given, and marks the parent laid out
    /// again if they changed.
    pub(super) fn finish(self) {
        let Self {
            ui,
            parent,
            before,
            given,
            ..
        } = self;
        let removed = !before.is_empty();
        for (_, child) in before {
            ui.free_subtree(child);
            ui.forget(child);
        }
        let node = ui.node_mut(parent).expect("the parent is there");
        if removed || node.children != given {
            node.children = given;
            ui.children_changed(parent);
        }
        // A bar's tabs show which is chosen.
        ui.mark_chosen(parent);
        // A list's builder gave the rows that it shows.
        if ui.row_pixels(parent).is_some() {
            let visible = ui.visible_rows(parent);
            ui.node_mut(parent).expect("the parent is there").rows_built = visible;
        }
    }
}

impl Ui {
    /// Gives `id`, an element that stays, the description `element`: what changed in it is marked to be
    /// styled, laid out, drawn or told again.
    fn describe(&mut self, id: ElementId, element: Element) {
        self.give_value(id, &element.kind);
        let before = &self.node(id).expect("kept").element;
        if *before == element {
            return;
        }
        let changes = Changes::between(before, &element);
        let meant = self.means(id);
        let asked = self.asked_by(before);
        let asks = self.asked_by(&element);
        self.node_mut(id).expect("kept").element = element;
        if asks != asked {
            self.guard_given(id, asks);
        }
        self.described(id, changes, meant);
    }

    /// Gives the field, the check box or the slider `id` the value of `kind`, which the program gave.
    fn give_value(&mut self, id: ElementId, kind: &Kind) {
        let node = self.node_mut(id).expect("kept");
        // A field takes the program's text when it differs from the later of what the program gave
        // before and what the field last committed, and keeps the user's otherwise. It is read at
        // each build, the element unchanged too: the text that the program gave before, given again
        // once the user committed another, replaces it.
        // An input method that composes there goes on in no text but its own, and in no other kind of
        // input.
        let given = field::given(kind);
        let other_input = field::input_of(&node.element.kind) != field::input_of(kind);
        if let (Some(text), Some(field)) = (given, node.field.as_mut()) {
            let composed = field.compose.is_some();
            let taken = field.give(&text, kind);
            if taken {
                self.mark_layout(id);
                self.mark_paint(id);
                self.mark_meaning(id);
            }
            if composed && taken {
                self.input_ended(id);
            } else if other_input {
                self.leave_composition(id);
            }
        }
        // A check box's or a slider's value, under the same rule.
        let node = self.node_mut(id).expect("kept");
        if let Some(control) = node.control.as_mut()
            && control.give(kind, &mut node.state)
        {
            self.mark_style(id);
            self.mark_paint(id);
            self.mark_meaning(id);
        }
    }

    /// Marks what `changes`, made to the description of `id`, have the next frame do again; `meant` says
    /// whether it meant something before.
    fn described(&mut self, id: ElementId, changes: Changes, meant: bool) {
        if changes.runs {
            self.grey_as_its_action(id);
        }
        if changes.meaning {
            self.mark_meaning(id);
            // Made to mean something, or nothing, it changes what the element above it that means
            // something holds.
            if self.means(id) != meant {
                self.mark_meaning_above(id);
            }
        }
        if changes.drawing {
            let node = self.node_mut(id).expect("kept");
            node.changed.paint = true;
            let drawn_on = node.drawn_on;
            self.changed_on(drawn_on);
        }
        if changes.layout {
            self.mark_layout(id);
        }
        // Rules may select the elements below by an ancestor's class.
        if changes.classes {
            self.mark_style_subtree(id);
        } else if changes.style {
            self.mark_style(id);
        }
    }
}

/// What an element's new description changes of the one before.
#[derive(Clone, Copy, Debug, Default)]
struct Changes {
    /// How it is laid out; a change of style is weighed once the style is made again.
    layout: bool,
    style: bool,
    classes: bool,
    drawing: bool,
    /// What it means to whoever reads the interface without seeing it.
    meaning: bool,
    /// The action that its press runs.
    runs: bool,
}

impl Changes {
    fn between(before: &Element, after: &Element) -> Self {
        let kind = Self::of_kind(&before.kind, &after.kind);
        let style = kind.style || before.style != after.style;
        let classes = before.classes != after.classes;
        let placeholder = before.placeholder != after.placeholder;
        Self {
            layout: kind.layout,
            style,
            classes,
            // Its role, its name and its tooltip, which it does not draw, change only what it means.
            drawing: kind.drawing || style || classes || placeholder,
            meaning: kind.meaning
                || before.role != after.role
                || before.name != after.name
                || before.tooltip != after.tooltip
                || placeholder,
            runs: before.runs != after.runs,
        }
    }

    fn of_kind(before: &Kind, after: &Kind) -> Self {
        let changed = before != after;
        Self {
            layout: lays_out_again(before, after),
            style: fonts::writes_from_now(before, after),
            drawing: changed,
            meaning: changed,
            ..Self::default()
        }
    }
}

/// Whether changing what `before` holds into what `after` holds lays the element out again, rather
/// than drawing it again alone.
fn lays_out_again(before: &Kind, after: &Kind) -> bool {
    match (before, after) {
        (Kind::Label(before), Kind::Label(after)) => before != after,
        (Kind::Button { label: before }, Kind::Button { label: after }) => before != after,
        (Kind::CheckBox { label: before, .. }, Kind::CheckBox { label: after, .. })
        | (Kind::Section { title: before, .. }, Kind::Section { title: after, .. })
        | (Kind::FloatingPanel { title: before, .. }, Kind::FloatingPanel { title: after, .. })
        | (Kind::Segment { title: before }, Kind::Segment { title: after })
        | (Kind::ToggleButton { label: before, .. }, Kind::ToggleButton { label: after, .. }) => {
            before != after
        }
        (
            Kind::Tab {
                title: before,
                count: count_before,
            },
            Kind::Tab {
                title: after,
                count: count_after,
            },
        ) => before != after || count_before != count_after,
        (
            Kind::MenuItem {
                label: before,
                shortcut: shortcut_before,
                ..
            },
            Kind::MenuItem {
                label: after,
                shortcut: shortcut_after,
                ..
            },
        ) => before != after || shortcut_before != shortcut_after,
        (
            Kind::Choice {
                options: before, ..
            },
            Kind::Choice { options: after, .. },
        ) => before != after,
        (Kind::List { .. }, Kind::List { .. }) => before != after,
        // The room that a field keeps for its marks and its prefix.
        (
            Kind::TextField {
                search: before,
                multiline: lines_before,
                secret: secret_before,
                ..
            },
            Kind::TextField {
                search: after,
                multiline: lines_after,
                secret: secret_after,
                ..
            },
        ) => before != after || lines_before != lines_after || secret_before != secret_after,
        (
            Kind::NumberField {
                prefix: before,
                units: units_before,
                ..
            },
            Kind::NumberField {
                prefix: after,
                units: units_after,
                ..
            },
        ) => before != after || units_before != units_after,
        _ => false,
    }
}
