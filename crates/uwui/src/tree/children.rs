//! What a builder gives an element: its children, matched with those that it gave before by their
//! keys, and what a child described again has the next frame do again.

use std::any::TypeId;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::panic::Location;
use std::rc::Rc;
use std::sync::Arc;

use super::live::Builder;
use super::{Element, ElementId, Key, Kind, Node, TargetId, Ui, class, field, fonts};
use crate::drops::Contained;
use crate::signals::graph::At;

/// The children that a builder gives an element, matched with those it gave before by their keys: a view,
/// which runs once ([`Ui::view`]), a child's that runs again as the [signals](crate::signals) that it read
/// change ([`Children::live`]), or one that the program runs itself ([`Ui::build`]).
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
    /// Of each key given more than once, how many times.
    repeated: HashMap<Key, usize>,
    /// The names of what was asked to be kept ([`Children::once`]).
    kept: Vec<Key>,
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
            repeated: HashMap::new(),
            kept: Vec::new(),
        }
    }

    /// Adds the child `element` under `key`, its own children given by `children`: the child of
    /// that key and kind built before, kept, or a new one.
    ///
    /// Where a sibling given before has the same key, this one goes under the key and its rank, `song#2`, and
    /// is [told](Ui::problems).
    #[track_caller]
    pub fn add(
        &mut self,
        key: impl Into<Key>,
        element: Element,
        children: impl FnOnce(&mut Children<'_>),
    ) -> ElementId {
        let id = self.place(key.into(), element, Location::caller());
        if !self.tries() {
            if self.ui.is_live(id) {
                self.ui.start_anew(id);
            } else {
                self.ui.end_builder(id);
            }
        }
        let mut grandchildren = Children::new(self.ui, id, self.owner);
        children(&mut grandchildren);
        grandchildren.finish();
        id
    }

    /// Adds the child `element` under `key`, as [`Children::add`] does, whose children another
    /// builder gives, through [`Ui::build`] on the id it returns: a panel that its own revision
    /// builds again. Its children are kept as they are, but for those that [`Children::add`] or
    /// [`Children::live`] gave it before: what they read went with what gave them. They read no signal made
    /// by the builder that adds the slot, which goes as it runs again.
    ///
    /// Where a sibling given before has the same key, this one goes under the key and its rank, `song#2`, and
    /// is [told](Ui::problems).
    #[track_caller]
    pub fn add_slot(&mut self, key: impl Into<Key>, element: Element) -> ElementId {
        let id = self.place(key.into(), element, Location::caller());
        if !self.tries() {
            if self.ui.is_live(id) {
                self.ui.start_anew(id);
            }
            let child = self.ui.children(id).first();
            let owner = child.and_then(|&child| self.ui.node(child)?.owner);
            // What another gave lies within the element itself.
            if owner.is_some_and(|owner| owner != id) {
                Children::new(self.ui, id, self.owner).finish();
            }
        }
        id
    }

    /// Adds the child `element` under `key`, as [`Children::add`] does, whose children `build` gives now,
    /// and gives again each time that a signal which it read changes, or, where it asks for them, as a list
    /// shows other rows ([`Children::rows`]) and as another tab is chosen ([`Children::chosen`]): the child
    /// alone is built again, what makes it is not. Its children are matched by their keys as at any build,
    /// so that what they keep survives; what the builder made at its last run, its signals and its effects,
    /// goes.
    ///
    /// `build` stays as long as the child: given again, by a builder around it that runs again, the same
    /// closure of the program's code is not run. It reads what changes from signals, never from a value that
    /// it captured of the builder around it; a debug build tries each later one, and tells one that would
    /// build something else ([`Ui::problems`]).
    ///
    /// Another takes its place in two cases. Where it is written elsewhere in the code, as another page under
    /// the same key: it starts anew, nothing of the children before nor of what they kept staying. Functions
    /// of one type are not told apart, `fn` pointers or closures that call one that they hold: the name of the
    /// page goes in the key then. And where the view around it is [given again](Ui::view), if it captured
    /// anything: its children stay, and what [`Children::once`] keeps, but the signals that it made itself
    /// start again.
    ///
    /// Where a sibling given before has the same key, this one goes under the key and its rank, `song#2`, and
    /// is [told](Ui::problems).
    #[track_caller]
    pub fn live(
        &mut self,
        key: impl Into<Key>,
        element: Element,
        build: impl Fn(&mut Children<'_>) + 'static,
    ) -> ElementId {
        let made = Location::caller();
        let (captures, code) = (size_of_val(&build) != 0, type_of(&build));
        let build: Builder = Contained::new(Rc::new(build));
        let id = self.place(key.into(), element, made);
        if self.tries() {
            self.ui.try_live(id, &build);
        } else {
            self.ui.make_live(id, made, (code, captures), build);
        }
        id
    }

    /// What `make` gives, made the first time that the element whose children these are is built, and kept
    /// under `name` for as long as it is there: the signals of a widget that an outer builder makes again.
    /// `make` captures nothing that goes before the element: no signal of a view or of a builder around, but
    /// for those kept so too, and no value that they give anew, which would stay as it was with nothing said.
    /// Pages that take turns under one key by [`Children::add`], or in a slot, share what they kept, and what
    /// the elements of the same keys below them did: the page's name goes in the key.
    ///
    /// ```
    /// # use uwui::signals::Signal;
    /// # use uwui::tree::{Children, Element};
    /// fn counter(children: &mut Children<'_>) {
    ///     let count = children.once("count", || Signal::new(0));
    ///     children.add("shown", Element::label(move || count.get().to_string()), |_| {});
    /// }
    /// ```
    ///
    /// # Panics
    ///
    /// If this builder asked for the same name before, or the value kept under it is of another type.
    #[track_caller]
    pub fn once<T: Clone + 'static>(
        &mut self,
        name: impl Into<Key>,
        make: impl FnOnce() -> T,
    ) -> T {
        let (name, at) = (name.into(), Location::caller());
        assert!(
            !self.kept.contains(&name),
            "`{name}` is kept twice in one element, the second time at {at}\n  fix: give each value kept \
             in one element a name of its own"
        );
        self.kept.push(name.clone());
        self.ui.keep_once(self.parent, name, at, make)
    }

    /// Whether the builder is tried beside what another built, and changes nothing.
    fn tries(&self) -> bool {
        self.ui.lives.graph.tries()
    }

    /// Puts the child `element`, given at `made` under `key`, among the children given.
    fn place(&mut self, key: Key, mut element: Element, made: At) -> ElementId {
        // One read of a path names no other child given twice: it is a name as any.
        let key = match key {
            Key::Repeated { .. } => Key::from(key.to_string()),
            key => key,
        };
        let key = if self.keys.insert(key.clone()) {
            key
        } else {
            self.key_of_rank(key, made)
        };
        if self.tries() {
            return self.compare(&key, element);
        }
        let kept = self.kept(&key, &element.kind);
        let watched = self.ui.watch(kept, &mut element);
        let id = match kept {
            Some(id) => {
                self.ui.node_mut(id).expect("kept").owner = Some(self.owner);
                self.ui.given_again(id);
                self.ui.describe(id, element);
                id
            }
            None => {
                self.ui.tell_no_slot(self.parent, &key, made);
                self.make(key, element)
            }
        };
        self.ui.keep_watched(id, watched);
        self.given.push(id);
        id
    }

    /// What the child given at `made` under `key`, which a sibling has, is named instead: the key and its rank
    /// among those of one key. A program's data may repeat a key: nothing stops for it.
    fn key_of_rank(&mut self, key: Key, made: At) -> Key {
        if !self.tries() {
            self.ui.tell_same_key(self.parent, &key, made);
        }
        // Counted, so that a long list of one key takes no longer than another.
        let times = self.repeated.entry(key.clone()).or_insert(1);
        *times += 1;
        Key::Repeated {
            key: Arc::new(key),
            rank: *times,
        }
    }

    /// Compares the child `element`, which a builder tried gives under `key`, with the one there, and gives
    /// that one, or the id of none.
    fn compare(&mut self, key: &Key, element: Element) -> ElementId {
        let id = self.before.remove(key).unwrap_or(ElementId::NOWHERE);
        let mut element = element.settled();
        let there = self.ui.node(id).map(|node| &node.element);
        let as_there = there.is_some_and(|there| describes(&element, there));
        // The path from the builder's own element.
        let mut path = self.ui.path(self.parent).unwrap_or_default();
        let from = self.ui.path(self.owner).map_or(0, |path| path.len());
        let path = path.drain(from.min(path.len())..).chain([key.clone()]);
        let path: Vec<String> = path.map(|key| key.to_string()).collect();
        // Their order means nothing, and two builders tried are compared whole.
        class::sort(&mut element.classes);
        let trial = &mut self.ui.lives.trial;
        trial.as_there &= as_there;
        trial.given.push((path.join("/"), Some(element)));
        self.given.push(id);
        id
    }

    /// The child of `key` and of the kind of `kind` given before; one of another kind under the key is
    /// removed.
    fn kept(&mut self, key: &Key, kind: &Kind) -> Option<ElementId> {
        let before = self.before.remove(key)?;
        let same = self
            .ui
            .node(before)
            .is_some_and(|node| node.element.kind.keeps_for(kind));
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
        let mut node = Node::new(key, element, drawn_on, self.ui.locale.decimal());
        node.parent = Some(self.parent);
        node.owner = Some(self.owner);
        let id = self.ui.insert(node);
        self.ui.restyled.push(id);
        id
    }

    /// For the children of a list, the rows that show: those to add, keyed by their numbers.
    /// Empty for another element, or a list not yet laid out. The builder runs again as the list shows
    /// others, unless it is a view's, which runs once.
    #[track_caller]
    pub fn rows(&mut self) -> Range<usize> {
        if self.ui.is_built_once(self.owner) {
            self.ui
                .tell_asked_once(Location::caller(), "which rows a list shows");
        }
        self.ui.visible_rows(self.parent)
    }

    /// The place of the chosen tab of `bar`, a bar of tabs that this builder added, among its
    /// tabs: the builder shows its panel. A control of segments' and a list to choose from's choice
    /// too; 0 for another element. The builder runs again as the person chooses another tab, unless it is
    /// a view's, which runs once.
    #[track_caller]
    pub fn chosen(&mut self, bar: ElementId) -> usize {
        if self.ui.is_built_once(self.owner) {
            self.ui
                .tell_asked_once(Location::caller(), "which tab is chosen");
        }
        self.ui.chosen(bar).unwrap_or(0)
    }

    /// Puts the children given in place, removes those not given, and marks the parent laid out
    /// again if they changed.
    pub(super) fn finish(self) {
        if self.tries() {
            let as_there = self.ui.children(self.parent) == self.given;
            let trial = &mut self.ui.lives.trial;
            trial.as_there &= as_there;
            trial.given.push((String::new(), None));
            return;
        }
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

/// The type of `value`: each closure written in the code has its own.
fn type_of<T: 'static>(_: &T) -> TypeId {
    TypeId::of::<T>()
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
        let meant = self.means_by_description(id);
        let asked = self.asked_by(before);
        let asks = self.asked_by(&element);
        self.node_mut(id).expect("kept").element = element;
        if asks != asked {
            self.guard_given(id, asks);
        }
        self.described(id, changes, meant);
    }

    /// Gives the field, the control or the behaviour `id` the value of `kind`, which the program gave.
    pub(super) fn give_value(&mut self, id: ElementId, kind: &Kind) {
        if let Kind::Behaviour(given) = kind {
            self.give_behaviour(id, given);
            return;
        }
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
        // A control's value, under the same rule.
        let node = self.node_mut(id).expect("kept");
        if let Some(control) = node.control.as_mut()
            && control.give(kind, &mut node.state)
        {
            self.mark_style(id);
            self.mark_paint(id);
            self.mark_meaning(id);
            if matches!(kind, Kind::Split { .. }) {
                // Each is laid out by its share.
                for panel in self.children(id).to_vec() {
                    self.mark_layout(panel);
                }
            }
        }
    }

    /// Whether `id` means something, as its description says; none for a behaviour that the program gives no
    /// role, which is asked as a frame begins ([`Ui::settle_behaviours`]).
    pub(super) fn means_by_description(&self, id: ElementId) -> Option<bool> {
        let element = &self.node(id)?.element;
        let asked = element.role.is_none() && element.kind.behaviour().is_some();
        (!asked).then(|| self.means(id))
    }

    /// Marks what `changes`, made to the description of `id`, have the next frame do again; `meant` is what
    /// [`Ui::means_by_description`] gave before.
    pub(super) fn described(&mut self, id: ElementId, changes: Changes, meant: Option<bool>) {
        if changes.runs {
            self.grey_as_its_action(id);
        }
        if changes.described {
            self.description_changed(id);
        }
        if changes.meaning {
            self.mark_meaning(id);
            // Made to mean something, or nothing, it changes what the element above it that means
            // something holds.
            if self.means_by_description(id) != meant {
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
        } else if changes.rows {
            self.relay(id);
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
pub(super) struct Changes {
    /// How it is laid out; a change of style is weighed once the style is made again.
    layout: bool,
    /// How many rows a list has, which its own size does not depend on.
    rows: bool,
    style: bool,
    classes: bool,
    drawing: bool,
    /// What it means to whoever reads the interface without seeing it.
    meaning: bool,
    /// The action that its press runs.
    runs: bool,
    /// The description of its behaviour.
    described: bool,
}

impl Changes {
    fn between(before: &Element, after: &Element) -> Self {
        let kind = Self::of_kind(&before.kind, &after.kind);
        let style = kind.style || before.style != after.style;
        let classes = before.classes != after.classes;
        let placeholder = before.placeholder != after.placeholder;
        Self {
            layout: kind.layout,
            rows: kind.rows,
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
            described: kind.described,
        }
    }

    /// Its name or its tooltip, which it does not draw.
    pub(super) fn of_name() -> Self {
        Self {
            meaning: true,
            ..Self::default()
        }
    }

    pub(super) fn of_placeholder() -> Self {
        Self {
            meaning: true,
            drawing: true,
            ..Self::default()
        }
    }

    pub(super) fn of_classes() -> Self {
        Self {
            classes: true,
            drawing: true,
            ..Self::default()
        }
    }

    pub(super) fn of_kind(before: &Kind, after: &Kind) -> Self {
        let changed = before != after;
        if matches!(after, Kind::Behaviour(_)) {
            // Each of its calls says for itself what that changes.
            return Self {
                described: changed,
                ..Self::default()
            };
        }
        Self {
            layout: lays_out_again(before, after),
            rows: changed && matches!(after, Kind::List { .. }),
            style: fonts::writes_from_now(before, after),
            drawing: changed,
            meaning: changed,
            ..Self::default()
        }
    }
}

/// Whether `element` describes what is there, `there`, whatever the order of its classes: one that follows a
/// signal is added last.
fn describes(element: &Element, there: &Element) -> bool {
    let sorted = |element: &Element| {
        let mut classes = element.classes.clone();
        class::sort(&mut classes);
        classes
    };
    sorted(element) == sorted(there)
        && *element
            == Element {
                classes: element.classes.clone(),
                ..there.clone()
            }
}

/// Whether changing what `before` holds into what `after` holds lays the element out again, rather
/// than drawing it again alone.
fn lays_out_again(before: &Kind, after: &Kind) -> bool {
    match (before, after) {
        (Kind::Label(before), Kind::Label(after)) => before != after,
        (Kind::Button { label: before }, Kind::Button { label: after }) => before != after,
        (Kind::Section { title: before, .. }, Kind::Section { title: after, .. })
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
        (
            Kind::List {
                row_height: before, ..
            },
            Kind::List {
                row_height: after, ..
            },
        ) => before != after,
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
