//! Layers (`docs/adr/0150-layers.md`): roots that the framework places beside an element, at a
//! point, or where a floating panel stands, over the root of what they stand over; that close as
//! the user leaves them, a press outside them and outside what opened them, or Escape; and that
//! give the focus back to what held it as they close.

use super::size::RootBox;
use super::{Element, ElementId, Key, Kind, RootSettings, Ui};
use crate::Rect;
use crate::action::{ActionKind, Origin};
use crate::host::TargetId;
use crate::style::StyleBuilder;

/// The room left between a layer and the element that it stands beside, in logical pixels.
const GAP: f32 = 4.0;

/// Where a layer stands.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum Place {
    /// Beside `element`, on its `side`, aligned to the `along` edge of it: a popup, a menu, a list
    /// to choose from. It takes the size of its content; where its side lacks room, it stands on
    /// the other side, and it moves along the element's edge to stay within the window.
    Beside {
        /// What it stands beside, which closes it as it goes.
        element: ElementId,
        /// The side of the element that it stands on.
        side: Side,
        /// The edge of the element's side that it lines up with.
        along: Along,
    },
    /// Its top start corner at `point`, in logical pixels of the surface of `over`'s root: a
    /// context menu at the pointer. It takes the size of its content, and turns up or toward the
    /// start where it lacks room.
    At {
        /// An element of the root whose surface, scale and direction it takes, which closes it as
        /// it goes.
        over: ElementId,
        /// Where its top start corner goes, in logical pixels.
        point: [f32; 2],
    },
    /// In the middle of the window, `top` logical pixels below the top of its content.
    Top {
        /// An element of the root whose surface it takes, which closes it as it goes.
        over: ElementId,
        /// How far below the top.
        top: f32,
    },
    /// At `origin`, of `size`, in logical pixels of the surface of `over`'s root: a floating panel,
    /// which the user moves and sizes then.
    Floating {
        /// An element of the root whose surface, scale and direction it takes.
        over: ElementId,
        /// Where its top left corner goes, in logical pixels.
        origin: [f32; 2],
        /// Its width and height, in logical pixels.
        size: [f32; 2],
    },
}

/// The side of an element that a layer stands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Side {
    /// Below it.
    Below,
    /// Above it.
    Above,
    /// Before its start: its left from left to right.
    Start,
    /// After its end: its right from left to right.
    End,
}

/// The edge of an element's side that a layer lines up with: along a line for a layer above or
/// below it, from top to bottom for one before its start or after its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Along {
    /// Its start: the layer's start on the element's, or its top on the element's top.
    Start,
    /// Its middle.
    Center,
    /// Its end: the layer's end on the element's, or its bottom on the element's bottom.
    End,
}

/// A layer that the framework places ([`Ui::open_layer`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layer {
    /// Where it stands.
    pub place: Place,
    /// Whether it is modal: while it is open, the roots below it take no input, and the focus stays
    /// among its elements, as a modal root's does. A modal layer's root is of the class `modal`,
    /// which a style sheet gives a backdrop ([`PaintStyle::backdrop`](crate::style::PaintStyle::backdrop))
    /// that dims what lies below it, as the editor's look does.
    pub modal: bool,
    /// Whether it closes as the user leaves it: a press outside it and outside the element that it
    /// stands beside, or Escape while the focus is in it, on that element or nowhere.
    pub dismiss: bool,
}

/// A layer that an element declares among its children ([`super::Children::layer`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Opens {
    beside: Option<(Side, Along)>,
    top: f32,
    modal: bool,
    asks: bool,
    focus: bool,
}

impl Opens {
    /// Beside the element that declares it.
    pub fn beside(side: Side, along: Along) -> Self {
        Self {
            beside: Some((side, along)),
            top: 0.0,
            modal: false,
            asks: false,
            focus: false,
        }
    }

    /// In the middle of the window, `top` logical pixels below the top of its content.
    pub fn top(top: f32) -> Self {
        Self {
            beside: None,
            top,
            ..Self::beside(Side::Below, Along::Start)
        }
    }

    /// The roots below it take no input while it is open.
    #[must_use]
    pub fn modal(mut self) -> Self {
        self.modal = true;
        self
    }

    /// Escape and a press outside do not close it: they tell the element that declares it
    /// ([`ActionKind::LayerLeft`]), which asks the person first.
    #[must_use]
    pub fn asks(mut self) -> Self {
        self.asks = true;
        self
    }

    /// Its first element that takes the focus takes it as it opens, unless an agent opened it.
    #[must_use]
    pub fn focus(mut self) -> Self {
        self.focus = true;
        self
    }

    fn place(self, owner: ElementId) -> Place {
        match self.beside {
            Some((side, along)) => Place::Beside {
                element: owner,
                side,
                along,
            },
            None => Place::Top {
                over: owner,
                top: self.top,
            },
        }
    }
}

/// What the interface keeps of a layer, on its root.
pub(crate) struct Held {
    pub(crate) layer: Layer,
    /// The widget that opened it and owns it, which closes it; none for one that the program
    /// opened.
    pub(crate) owner: Option<ElementId>,
    /// The box that its anchor had as it was last placed, in pixels of the surface.
    anchored: Rect,
    /// Where its top left corner was last placed on its target, in logical pixels.
    pub(crate) origin: [f32; 2],
    /// Who opened it, in whose name its first element takes the focus.
    by: Origin,
    /// The element that held the focus as it opened, which takes it back as it closes.
    before: Option<super::interact::Focused>,
    /// Whether its first element that takes the focus takes it once built: it opened by the
    /// keyboard, an agent or the program.
    focus_first: bool,
    /// Whether the interface opened it for itself: a tooltip, the palette of commands, the sheet of
    /// shortcuts or the notifications, whose closing tells no one.
    pub(crate) quiet: bool,
    /// How the element that owns it declares it, for one that is declared
    /// ([`super::Children::layer`]).
    pub(crate) declared: Option<Opens>,
    /// The key that its owner gave it, whatever its root is named beside another's of that key.
    pub(crate) named: Option<Key>,
    /// The agent that had a hand in it: that opened it, or changed what it holds.
    pub(crate) touched: Option<Origin>,
}

impl Place {
    /// The element that it stands beside or over.
    pub(crate) fn anchor(&self) -> ElementId {
        match *self {
            Self::Beside { element, .. } => element,
            Self::At { over, .. } | Self::Top { over, .. } | Self::Floating { over, .. } => over,
        }
    }
}

impl Ui {
    /// Opens a layer, a root over the others whose own style `write` writes, named `key` in paths
    /// as [`Ui::add_root`] says, placed as `layer` says each frame: built
    /// as any root is ([`Ui::build`]), and closed by [`Ui::remove`] or, for a layer that closes as
    /// the user leaves it, by the interface, which tells the program
    /// ([`ActionKind::Dismissed`]). It takes the scale and the direction of the root that holds
    /// what it stands beside or over, and closes with it. A layer opened while the last input was
    /// not a press of the pointer gives its first element that takes the focus the focus, once
    /// built, and gives it back to what held it as it closes, but a floating panel, which leaves
    /// the focus where it is as it opens, and gives it to nothing as it closes: F6 gives it the
    /// focus (`docs/adr/0154-floating-panels-and-held-keys.md`).
    ///
    /// # Panics
    ///
    /// If what it stands beside or over is gone while every target is removed
    /// ([`Ui::remove_target`]): nothing is left to open it on.
    #[track_caller]
    pub fn open_layer(
        &mut self,
        key: impl Into<Key>,
        layer: Layer,
        write: impl FnOnce(StyleBuilder) -> StyleBuilder,
    ) -> ElementId {
        let root = self.add_layer(key.into(), layer, Element::container().style(write));
        // A button or an item of a menu shows that what it opened is open.
        if let Place::Beside { element, .. } = layer.place
            && self.opens_layers(element)
        {
            self.change_state(element, |state| state.expanded = true);
        }
        root
    }

    /// Adds the root of a layer, as [`Ui::open_layer`] says, without telling what it stands beside.
    pub(crate) fn add_layer(&mut self, key: Key, layer: Layer, element: Element) -> ElementId {
        // A layer stands on the target of the root that it opens over, with its scale and
        // direction.
        let settings = self
            .root_of(layer.place.anchor())
            .and_then(|root| self.node(root)?.root)
            .unwrap_or(RootSettings::on(self.interaction.active()));
        let t = settings.target.heard_by(settings.seat);
        let before = self.focused(t);
        let by = self.acting();
        // A floating panel stands beside the work rather than over it: F6 reaches it.
        let focus_first =
            !self.interaction.of(t).by_pointer && !matches!(layer.place, Place::Floating { .. });
        let root = self.add_root_element(
            key,
            RootSettings {
                modal: layer.modal,
                ..settings
            },
            element,
        );
        if let Some(node) = self.node_mut(root) {
            // What lies below a modal layer takes no input: a style sheet dims it.
            if layer.modal {
                node.element.classes.push("modal".to_owned());
            }
            node.layer = Some(Box::new(Held {
                layer,
                owner: None,
                anchored: Rect::default(),
                origin: [0.0; 2],
                by,
                before,
                focus_first,
                quiet: false,
                declared: None,
                named: None,
                touched: by.is_agent().then_some(by),
            }));
        }
        root
    }

    /// Adds a layer that the interface opens for itself, as [`Ui::open_layer`] does but that gives
    /// the focus to none of its elements and tells no one as it closes: a tooltip, the palette of
    /// commands, the sheet of shortcuts, the notifications.
    #[track_caller]
    pub(crate) fn add_quiet_layer(
        &mut self,
        key: &str,
        layer: Layer,
        write: impl FnOnce(StyleBuilder) -> StyleBuilder,
    ) -> ElementId {
        let root = self.add_layer(Key::from(key), layer, Element::container().style(write));
        if let Some(held) = self.node_mut(root).and_then(|node| node.layer.as_mut()) {
            held.quiet = true;
            held.focus_first = false;
        }
        root
    }

    /// Opens a layer as [`Ui::open_layer`] does, that the widget `owner` owns: it closes it, and
    /// reads that it closed, rather than the program.
    #[track_caller]
    pub(crate) fn open_owned_layer(
        &mut self,
        owner: ElementId,
        key: &str,
        layer: Layer,
        write: impl FnOnce(StyleBuilder) -> StyleBuilder,
    ) -> ElementId {
        let root = self.add_layer(Key::from(key), layer, Element::container().style(write));
        if let Some(held) = self.node_mut(root).and_then(|node| node.layer.as_mut()) {
            held.owner = Some(owner);
            // The widget gives the focus as it builds the layer.
            held.focus_first = false;
        }
        root
    }

    /// The layer that `owner` declares under `key`, opened or kept; none where the person left it
    /// since its builder last gave it no more.
    pub(super) fn declare_layer(
        &mut self,
        owner: ElementId,
        key: &Key,
        opens: Opens,
    ) -> Option<ElementId> {
        if self.node(owner)?.left.contains(key) {
            return None;
        }
        let place = opens.place(owner);
        let by = self.acting();
        let open = self.declared_layers(owner).into_iter();
        let open = open
            .into_iter()
            .find(|&root| self.layer_named(root) == Some(key));
        if let Some(root) = open {
            self.set_layer_place(root, place);
            let held = self.node_mut(root)?.layer.as_mut()?;
            held.declared = Some(opens);
            if by.is_agent() {
                held.touched = Some(by);
            }
            return Some(root);
        }
        let layer = Layer {
            place,
            modal: opens.modal,
            dismiss: true,
        };
        let root = self.add_layer(key.clone(), layer, Element::container());
        let held = self.node_mut(root)?.layer.as_mut()?;
        held.owner = Some(owner);
        held.declared = Some(opens);
        held.named = Some(key.clone());
        held.focus_first = opens.focus;
        self.change_state(owner, |state| state.expanded = true);
        Some(root)
    }

    /// The layers that `owner` declares, open.
    pub(super) fn declared_layers(&self, owner: ElementId) -> Vec<ElementId> {
        let mut layers = self.layers();
        layers.retain(|&root| {
            let held = self.node(root).and_then(|node| node.layer.as_ref());
            held.is_some_and(|held| held.owner == Some(owner) && held.declared.is_some())
        });
        layers
    }

    /// The builder of `owner` gave the layers `given`: the others close.
    /// The key that the owner of `root`, a layer, gave it.
    pub(crate) fn layer_named(&self, root: ElementId) -> Option<&Key> {
        self.node(root)?.layer.as_ref()?.named.as_ref()
    }

    /// The layer that `owner` has open under `key`.
    pub(crate) fn layer_of(&self, owner: ElementId, key: &Key) -> Option<ElementId> {
        let layers = self.declared_layers(owner).into_iter();
        layers
            .into_iter()
            .find(|&root| self.layer_named(root) == Some(key))
    }

    pub(super) fn keep_layers(&mut self, owner: ElementId, given: &[Key]) {
        if let Some(node) = self.node_mut(owner)
            && !node.left.is_empty()
        {
            node.left.retain(|key| given.contains(key));
        }
        for root in self.declared_layers(owner) {
            if self
                .layer_named(root)
                .is_some_and(|key| !given.contains(key))
            {
                self.close_layer(root, false);
            }
        }
    }

    /// `origin` acted on `id`: an agent has a hand in the layer that holds it.
    pub(super) fn touches_layer(&mut self, id: ElementId, origin: Origin) {
        if origin.is_agent()
            && let Some(root) = self.root_of(id)
            && let Some(held) = self.node_mut(root).and_then(|node| node.layer.as_mut())
        {
            held.touched = Some(origin);
        }
    }

    /// A key reached `t`: the nearest element around the focus that claims it is told. What an
    /// input method composes takes every key.
    pub(super) fn claimed_key(&mut self, t: TargetId, event: &slime_input::KeyEvent) -> bool {
        let slime_input::Key::Named(named) = &event.logical else {
            return false;
        };
        let modifiers = self.interaction.of(t).modifiers;
        if modifiers.shift || modifiers.control || modifiers.alt || modifiers.super_key {
            return false;
        }
        let Some(focus) = self.interaction.of(t).focus else {
            return false;
        };
        let composes = self.node(focus).is_some_and(|node| {
            node.field
                .as_ref()
                .is_some_and(|field| field.compose.is_some())
                || node
                    .text_view()
                    .is_some_and(|view| view.composition.is_some())
        });
        if composes {
            return false;
        }
        let mut at = self.node(focus).and_then(|node| node.parent);
        let mut hand = None;
        while let Some(id) = at {
            let Some(node) = self.node(id) else {
                return false;
            };
            if let Some(held) = node.layer.as_ref() {
                hand = hand.or(held.touched);
            }
            at = node
                .parent
                .or_else(|| node.layer.as_ref().and_then(|held| held.owner));
            if node.element.keys.contains(named) {
                let root = self.root_of(id).and_then(|root| self.node(root));
                let held = root.and_then(|node| node.layer.as_ref());
                hand = hand.or(held.and_then(|held| held.touched));
                // What the person has seen active since their last key is what this one is for.
                let seen = &self.interaction.of(t).row_seen;
                let seen = seen.is_some() && *seen == self.active_row(t);
                let origin = hand.filter(|_| !seen).unwrap_or(self.acting());
                let kind = ActionKind::Key(*named);
                // Told in the agent's name, but not as its act: it reaches what is typed in.
                self.interaction.actions.push(crate::action::Action {
                    element: Some(id),
                    kind,
                    origin,
                });
                return true;
            }
        }
        false
    }

    /// The widget that owns the layer `root`; none for one that the program opened, or a root that
    /// is no layer.
    pub(crate) fn layer_owner(&self, root: ElementId) -> Option<ElementId> {
        self.node(root)?.layer.as_ref()?.owner
    }

    /// The layer that the widget `owner` owns, open.
    pub(crate) fn owned_layer(&self, owner: ElementId) -> Option<ElementId> {
        self.layers()
            .into_iter()
            .find(|&root| self.layer_owner(root) == Some(owner))
    }

    /// Whether a layer that `id` owns, or stands beside, is open: a list to choose from, a picker
    /// or a menu that it opened.
    pub(crate) fn opened_layer(&self, id: ElementId) -> bool {
        self.layers().into_iter().any(|root| {
            self.node(root)
                .and_then(|node| node.layer.as_ref())
                .is_some_and(|held| {
                    held.owner == Some(id)
                        || matches!(held.layer.place, Place::Beside { element, .. } if element == id)
                })
        })
    }

    /// Moves the layer `root` to `place`, as the user moving or sizing a floating panel does: it
    /// is laid out and placed again at the next frame. Nothing happens for a root that is no
    /// layer.
    pub fn set_layer_place(&mut self, root: ElementId, place: Place) {
        let Some(held) = self.node_mut(root).and_then(|node| node.layer.as_mut()) else {
            return;
        };
        if held.layer.place == place {
            return;
        }
        held.layer.place = place;
        self.mark_layout(root);
    }

    /// Where the layer `root` stands now; none for a root that is no layer.
    pub fn layer_place(&self, root: ElementId) -> Option<Place> {
        Some(self.node(root)?.layer.as_ref()?.layer.place)
    }

    /// `root` and the layers that stand over what it holds, and over what those hold, from the
    /// bottom.
    pub(crate) fn with_layers_over(&self, root: ElementId) -> Vec<ElementId> {
        let mut found = vec![root];
        for layer in self.layers() {
            let base = self
                .node(layer)
                .and_then(|node| node.layer.as_ref())
                .and_then(|held| self.root_of(held.layer.place.anchor()));
            if base.is_some_and(|base| base != layer && found.contains(&base)) {
                found.push(layer);
            }
        }
        found
    }

    /// The layers, from the bottom: the roots that the interface places.
    pub(crate) fn layers(&self) -> Vec<ElementId> {
        self.roots
            .iter()
            .copied()
            .filter(|&root| self.node(root).is_some_and(|node| node.layer.is_some()))
            .collect()
    }

    /// Whether `root` is a layer that takes the size of its content.
    pub(crate) fn fits_content(&self, root: ElementId) -> bool {
        self.node(root)
            .and_then(|node| node.layer.as_ref())
            .is_some_and(|held| !matches!(held.layer.place, Place::Floating { .. }))
    }

    /// Gives each layer the target and the direction of the root that it stands over, whose size
    /// and scale it takes then, and closes those whose anchor is gone. Run before a frame lays out.
    pub(crate) fn settle_layers(&mut self) {
        for root in self.layers() {
            let Some(held) = self.node(root).and_then(|node| node.layer.as_ref()) else {
                continue;
            };
            let anchor = held.layer.place.anchor();
            let base = self
                .root_of(anchor)
                .filter(|&base| base != root)
                .and_then(|base| self.node(base)?.root);
            let Some(base) = base else {
                self.close_layer(root, true);
                continue;
            };
            let Some(settings) = self.node(root).and_then(|node| node.root) else {
                continue;
            };
            // A layer placed over another target's root moves there, with what stands over it.
            let to = base.target.heard_by(base.seat);
            let from = settings.target.heard_by(settings.seat);
            if from != to {
                let group = self.with_layers_over(root);
                self.move_to_target(&group, from, to);
            }
            let Some(settings) = self.node(root).and_then(|node| node.root) else {
                continue;
            };
            let wanted = RootSettings {
                modal: settings.modal,
                ..base
            };
            if wanted != settings {
                self.set_root(root, wanted);
            }
        }
    }

    /// Lays out again `t`'s layers whose anchor moved since they were placed: what moved it, a
    /// layout or a scroll, ran this frame. Gives them.
    pub(crate) fn follow_anchors(&mut self, t: TargetId) -> Vec<ElementId> {
        let mut moved = Vec::new();
        for root in self.layers() {
            let Some(held) = self
                .node(root)
                .filter(|node| node.drawn_on == t)
                .and_then(|node| node.layer.as_ref())
            else {
                continue;
            };
            let anchored = held.anchored;
            let Some(rect) = self.rect(held.layer.place.anchor()) else {
                continue;
            };
            if rect != anchored {
                self.mark_layout(root);
                crate::layout::lay_out(self, root);
                moved.push(root);
            }
        }
        moved
    }

    /// Places the layer `root`, whose content was laid out: its origin, in logical pixels, as its
    /// place asks, within the window's rect of the target that it stands over; the box to place it
    /// in.
    /// None for a root that is no layer.
    pub(crate) fn place_layer(&mut self, root: ElementId) -> Option<RootBox> {
        let settings = self.root_box(root)?;
        let node = self.node(root)?;
        let held = node.layer.as_ref()?;
        let scale = settings.scale;
        let size = [node.layout.size.width, node.layout.size.height];
        let place = held.layer.place;
        let anchor = self.rect(place.anchor())?;
        // Within the window's rect, which every layer lies within, a submenu too; one at a point,
        // or floating, within the content area, below the bar of the window's frame.
        let bounds = self.window_rect(node.drawn_on).scaled(scale);
        let content = self.content_rect(node.drawn_on).scaled(scale);
        let rtl = settings.direction == super::LayoutDirection::RightToLeft;
        let gap = GAP * scale;
        let origin = match place {
            Place::Beside { side, along, .. } => {
                beside(anchor, size, bounds, side, along, gap, rtl)
            }
            Place::At { point, .. } => {
                let bounds = content;
                let at = [point[0] * scale, point[1] * scale];
                // A menu at the pointer turns toward the start, or up, where it lacks room.
                let mut x = if rtl { at[0] - size[0] } else { at[0] };
                if x + size[0] > bounds.x + bounds.width {
                    x = at[0] - size[0];
                }
                if x < bounds.x {
                    x = at[0];
                }
                let mut y = at[1];
                if y + size[1] > bounds.y + bounds.height {
                    y = at[1] - size[1];
                }
                within([x, y], size, bounds)
            }
            Place::Top { top, .. } => {
                let x = content.x + (content.width - size[0]) / 2.0;
                within([x, content.y + top * scale], size, content)
            }
            Place::Floating { origin, .. } => {
                within([origin[0] * scale, origin[1] * scale], size, content)
            }
        };
        let settings = RootBox {
            origin: [origin[0] / scale, origin[1] / scale],
            ..settings
        };
        let held = self.node_mut(root)?.layer.as_mut()?;
        held.anchored = anchor;
        held.origin = settings.origin;
        Some(settings)
    }

    /// Closes the dismissable layers of `t` above the root that a press at `x` and `y` of `t` falls
    /// in, but those beside the element that it falls in, down to the first modal root, which
    /// keeps the press: they close as the user leaves them. The layers of other targets stay.
    pub(crate) fn dismiss_outside(&mut self, t: TargetId, x: f32, y: f32) {
        let hit = self.element_at(t, x, y);
        let hit_root = hit.and_then(|id| self.root_of(id));
        let roots = self.roots_heard(t);
        let below = hit_root
            .and_then(|root| roots.iter().position(|&each| each == root))
            .unwrap_or(0);
        let above: Vec<ElementId> = roots.iter().skip(below + 1).copied().collect();
        for root in above.into_iter().rev() {
            // A modal root keeps the press: neither it nor what lies below closes.
            if self
                .node(root)
                .and_then(|node| node.root)
                .is_some_and(|settings| settings.modal)
            {
                return;
            }
            let Some(held) = self.node(root).and_then(|node| node.layer.as_ref()) else {
                continue;
            };
            if !held.layer.dismiss {
                continue;
            }
            // A press on the element that a layer stands beside reaches it, which closes the
            // layer as it likes; a layer at a point or floating has no such element.
            let opener = match held.layer.place {
                Place::Beside { element, .. } => Some(element),
                _ => held.owner.filter(|_| held.declared.is_some()),
            };
            if let Some(opener) = opener
                && hit.is_some_and(|hit| self.within(hit, opener))
            {
                continue;
            }
            self.leave_layer(root);
        }
    }

    /// Closes `t`'s top layer that closes as the user leaves it, for Escape, while `t`'s focus is
    /// in it, on what opened it, or nowhere: whether one did. An agent closes none that is the
    /// person's alone.
    pub(crate) fn dismiss_top(&mut self, t: TargetId) -> bool {
        let focus = self.interaction.of(t).focus;
        for root in self.roots_heard(t).into_iter().rev() {
            let Some(held) = self.node(root).and_then(|node| node.layer.as_ref()) else {
                if self
                    .node(root)
                    .and_then(|node| node.root)
                    .is_some_and(|root| root.modal)
                {
                    return false;
                }
                continue;
            };
            if !held.layer.dismiss {
                continue;
            }
            let opener = held.layer.place.anchor();
            let reaches = focus.is_none_or(|focus| {
                self.root_of(focus) == Some(root) || self.within(focus, opener)
            });
            return reaches && self.leave_layer(root);
        }
        false
    }

    /// Closes the layer `root` as the user leaves it, with those that stand over what it holds: not
    /// for an agent, where one of them is the person's alone. Gives whether it closed.
    pub(super) fn leave_layer(&mut self, root: ElementId) -> bool {
        let layers = self.with_layers_over(root);
        let reached = layers.into_iter().all(|layer| self.agent_reaches(layer));
        let held = self.node(root).and_then(|node| node.layer.as_ref());
        let asks = held.is_some_and(|held| held.declared.is_some_and(|opens| opens.asks));
        if reached && asks {
            self.tell_left(root, false);
        } else if reached {
            self.close_layer(root, true);
        }
        reached
    }

    /// The person left the declared layer `root`: the element that declares it is told.
    fn tell_left(&mut self, root: ElementId, closed: bool) {
        let Some(node) = self.node(root) else {
            return;
        };
        let (key, owner) = (
            self.layer_named(root).unwrap_or(&node.key).clone(),
            node.layer.as_ref().and_then(|held| held.owner),
        );
        if owner.is_some_and(|owner| self.node(owner).is_some()) {
            self.queue(owner, ActionKind::LayerLeft { key, closed });
        }
    }

    /// Closes the layer `root` and the layers that stand over what it holds, the focus going back
    /// to what held it as it opened, or to nothing from a floating panel; `dismissed` when the
    /// user left it, which tells the program, for a layer that it opened.
    pub(crate) fn close_layer(&mut self, root: ElementId, dismissed: bool) {
        if self.layer_place(root).is_none() {
            return;
        }
        let closing = self.with_layers_over(root);
        // A color well's picker gives the well what was typed or dragged in it first.
        for &layer in closing.iter().rev() {
            self.picker_closing(layer);
        }
        let t = self.input_target(root);
        let input = self.interaction.of(t);
        let focused = input.focus.and_then(|focus| self.root_of(focus));
        let left = dismissed || focused.is_some_and(|focused| closing.contains(&focused));
        // An agent that closes its own keeps no more waiting than what it covered: it would keep
        // the person from answering, again and again.
        let tooltip = input.tooltip;
        if tooltip != Some(root) {
            if left && !self.acting().is_agent() {
                let menus = match self.layer_place(root) {
                    Some(Place::Beside { element, .. }) if self.is_menu_item(element) => {
                        self.menus_to(element)
                    }
                    _ => Vec::new(),
                };
                self.guards_wait_again(t, &menus);
            } else {
                for layer in closing.into_iter().filter(|&layer| Some(layer) != tooltip) {
                    self.guards_wait_under(t, layer);
                }
            }
        }
        self.take_layer_away(root, dismissed);
    }

    /// What [`Ui::close_layer`] does once what is guarded waits as it must.
    fn take_layer_away(&mut self, root: ElementId, dismissed: bool) {
        let declared = self
            .node(root)
            .and_then(|node| node.layer.as_ref())
            .and_then(|layer| Some((layer.declared?, layer.named.clone()?)));
        let Some(held) = self.node_mut(root).and_then(|node| node.layer.take()) else {
            return;
        };
        // What stands over what it holds goes with it, from the top.
        for other in self.layers().into_iter().rev() {
            let anchor = self
                .node(other)
                .and_then(|node| node.layer.as_ref())
                .map(|held| held.layer.place.anchor());
            if anchor.is_some_and(|anchor| self.root_of(anchor) == Some(root)) {
                self.take_layer_away(other, dismissed);
            }
        }
        let t = self.input_target(root);
        let focused_inside = self
            .interaction
            .of(t)
            .focus
            .is_some_and(|focus| self.root_of(focus) == Some(root));
        self.remove(root);
        if focused_inside {
            // A floating panel took the focus from no one as it opened, and gives it to no one.
            let back = match held.layer.place {
                Place::Floating { .. } => None,
                _ => held
                    .before
                    .filter(|&(before, _)| self.focusable(before))
                    .or_else(|| {
                        let anchor = held.layer.place.anchor();
                        self.focusable(anchor).then_some((anchor, held.by))
                    }),
            };
            self.focus_back(t, back);
        }
        if held.quiet {
            self.forget_own_layer(root);
            return;
        }
        if let Place::Beside { element, .. } = held.layer.place
            && held.owner.is_none()
            && self.opens_layers(element)
        {
            self.change_state(element, |state| state.expanded = false);
        }
        match held.owner {
            Some(owner) => {
                self.owned_layer_closed(owner);
                if let Some((_, key)) = declared.filter(|_| dismissed)
                    && let Some(node) = self.node_mut(owner)
                {
                    // The program gives it still, until it is told: it does not open again.
                    node.left.push(key.clone());
                    self.queue(Some(owner), ActionKind::LayerLeft { key, closed: true });
                }
            }
            None if dismissed => self.queue(Some(root), ActionKind::Dismissed),
            None => {}
        }
    }

    /// Gives the first element of each of `t`'s layers that opened by the keyboard the focus, once
    /// its builder has given it elements.
    pub(crate) fn focus_new_layers(&mut self, t: TargetId) {
        for root in self.layers() {
            let wanted = self
                .node(root)
                .filter(|node| node.drawn_on == t)
                .and_then(|node| node.layer.as_ref())
                .filter(|held| held.focus_first)
                .map(|held| held.by);
            let Some(by) = wanted.filter(|_| !self.children(root).is_empty()) else {
                continue;
            };
            if let Some(held) = self.node_mut(root).and_then(|node| node.layer.as_mut()) {
                held.focus_first = false;
            }
            self.focus_first_of(self.input_target(root), root, by);
        }
    }

    /// The first element below `root`, in the order of the tree, that can hold the focus.
    pub(crate) fn first_focusable(&self, root: ElementId) -> Option<ElementId> {
        let mut stack = vec![root];
        while let Some(id) = stack.pop() {
            let node = self.node(id)?;
            if id != root && self.focusable(id) {
                return Some(id);
            }
            if !matches!(node.element.kind, Kind::List { .. }) || id == root {
                stack.extend(node.children.iter().rev().copied());
            }
        }
        None
    }

    /// Whether `id` is a button or an item of a menu, which shows that the layer open beside it is
    /// open.
    fn opens_layers(&self, id: ElementId) -> bool {
        self.node(id).is_some_and(|node| {
            matches!(
                node.element.kind,
                Kind::Button { .. } | Kind::MenuItem { .. }
            ) || node
                .element
                .kind
                .behaviour()
                .is_some_and(|behaviour| behaviour.0.kind().press)
        })
    }

    /// What a widget does as the layer that it owns closes: it is no longer open.
    fn owned_layer_closed(&mut self, owner: ElementId) {
        self.change_state(owner, |state| state.expanded = false);
        self.forget_picker(owner);
    }

    /// Whether `id` is `ancestor` or lies below it.
    pub(crate) fn within(&self, id: ElementId, ancestor: ElementId) -> bool {
        let mut at = Some(id);
        while let Some(each) = at {
            if each == ancestor {
                return true;
            }
            at = self.node(each).and_then(|node| node.parent);
        }
        false
    }
}

/// The top left corner of a layer of `size` beside `anchor`, on `side`, along its `along` edge,
/// `gap` apart, turned to the other side where `bounds` leave no room, and kept within `bounds`.
fn beside(
    anchor: Rect,
    size: [f32; 2],
    bounds: Rect,
    side: Side,
    along: Along,
    gap: f32,
    rtl: bool,
) -> [f32; 2] {
    let (right, bottom) = (bounds.x + bounds.width, bounds.y + bounds.height);
    // Start and end from the root's direction: a side across the line, and the alignment along
    // it of a layer above or below; beside its start or end, the alignment runs from top to bottom.
    let (side, along) = if rtl {
        let side = match side {
            Side::Start => Side::End,
            Side::End => Side::Start,
            other => other,
        };
        let along = match (side, along) {
            (Side::Below | Side::Above, Along::Start) => Along::End,
            (Side::Below | Side::Above, Along::End) => Along::Start,
            (_, other) => other,
        };
        (side, along)
    } else {
        (side, along)
    };
    let line_up = |start: f32, length: f32, own: f32| match along {
        Along::Start => start,
        Along::Center => start + (length - own) / 2.0,
        Along::End => start + length - own,
    };
    let origin = match side {
        Side::Below | Side::Above => {
            let below = anchor.y + anchor.height + gap;
            let above = anchor.y - gap - size[1];
            let y = match side {
                Side::Below if below + size[1] > bottom && above >= bounds.y => above,
                Side::Above if above < bounds.y && below + size[1] <= bottom => below,
                Side::Below => below,
                _ => above,
            };
            [line_up(anchor.x, anchor.width, size[0]), y]
        }
        Side::Start | Side::End => {
            let after = anchor.x + anchor.width + gap;
            let before = anchor.x - gap - size[0];
            let x = match side {
                Side::End if after + size[0] > right && before >= bounds.x => before,
                Side::Start if before < bounds.x && after + size[0] <= right => after,
                Side::End => after,
                _ => before,
            };
            [x, line_up(anchor.y, anchor.height, size[1])]
        }
    };
    within(origin, size, bounds)
}

/// `origin` moved as little as keeps a box of `size` within `bounds`, its top left corner first
/// where it is larger.
fn within(origin: [f32; 2], size: [f32; 2], bounds: Rect) -> [f32; 2] {
    let x = origin[0]
        .min(bounds.x + bounds.width - size[0])
        .max(bounds.x);
    let y = origin[1]
        .min(bounds.y + bounds.height - size[1])
        .max(bounds.y);
    [x, y]
}
