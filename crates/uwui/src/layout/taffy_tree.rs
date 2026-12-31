//! The tree as taffy sees it: what its traits ask of an element, and the size of what is no box, a
//! text or a control.

use taffy::prelude::{AvailableSpace, Layout, NodeId, Size};
use taffy::{
    CacheTree, LayoutInput, LayoutOutput, RoundTree, RunMode, TraversePartialTree, TraverseTree,
    compute_cached_layout, compute_flexbox_layout, compute_grid_layout, compute_hidden_layout,
    compute_leaf_layout, compute_root_layout, round_layout,
};

use crate::behaviour::Room;
use crate::text::{TextBounds, TextStyle};
use crate::tree::{ChoiceOption, ElementId, Kind, Ui};

/// The tree as taffy walks it, at the scale of the root it lays out.
pub(super) struct Tree<'a> {
    ui: &'a mut Ui,
    scale: f32,
    /// How many elements it visited: each one measured or left out of the layout, once for each time
    /// that taffy asks, whether its cache answers or not, and each one rounded.
    visited: usize,
}

/// The children that taffy lays out: none for a list, whose rows are laid out apart.
pub(crate) struct Children<'a> {
    ids: std::slice::Iter<'a, ElementId>,
}

impl Iterator for Children<'_> {
    type Item = NodeId;

    fn next(&mut self) -> Option<NodeId> {
        self.ids.next().map(|&id| NodeId::from(id.index()))
    }
}

impl<'a> Tree<'a> {
    /// Lays out each of `starts` alone, with what lies below it, in the space `available`, its boxes
    /// on whole pixels. Gives how many elements it visited.
    pub(super) fn lay_out(
        ui: &'a mut Ui,
        scale: f32,
        starts: impl IntoIterator<Item = ElementId>,
        available: Size<AvailableSpace>,
    ) -> usize {
        let mut tree = Self {
            ui,
            scale,
            visited: 0,
        };
        for start in starts {
            let node = NodeId::from(start.index());
            compute_root_layout(&mut tree, node, available);
            round_layout(&mut tree, node);
        }
        tree.visited
    }

    /// The label of the widest of `options`, written in `style`; empty where there is none.
    fn widest(&mut self, options: Vec<ChoiceOption>, style: &TextStyle) -> String {
        let mut widest = (0.0, String::new());
        for ChoiceOption { label, .. } in options {
            let bounds = TextBounds::default();
            let ui = &mut *self.ui;
            let layout = ui
                .texts
                .get(&mut ui.fonts, &label, style, self.scale, bounds);
            if layout.width() > widest.0 {
                widest = (layout.width(), label);
            }
        }
        widest.1
    }

    fn laid_out_children(&self, node: NodeId) -> &[ElementId] {
        let node = self.ui.node_at(usize::from(node));
        match node.element.kind {
            Kind::List { .. } => &[],
            _ => &node.children,
        }
    }
}

impl TraversePartialTree for Tree<'_> {
    type ChildIter<'b>
        = Children<'b>
    where
        Self: 'b;

    fn child_ids(&self, node: NodeId) -> Self::ChildIter<'_> {
        Children {
            ids: self.laid_out_children(node).iter(),
        }
    }

    fn child_count(&self, node: NodeId) -> usize {
        self.laid_out_children(node).len()
    }

    fn get_child_id(&self, node: NodeId, index: usize) -> NodeId {
        NodeId::from(self.laid_out_children(node)[index].index())
    }
}

impl TraverseTree for Tree<'_> {}

/// The room that taffy gives an element's content, across a line.
fn room(known: Size<Option<f32>>, available: Size<AvailableSpace>) -> Room {
    match (known.width, available.width) {
        (Some(width), _) | (None, AvailableSpace::Definite(width)) => Room::Width(width),
        (None, AvailableSpace::MinContent) => Room::Least,
        (None, AvailableSpace::MaxContent) => Room::Most,
    }
}

/// Lays out `id`, whose behaviour measures its content.
fn measure_behaviour(
    ui: &mut Ui,
    id: ElementId,
    inputs: LayoutInput,
    style: &taffy::Style,
) -> LayoutOutput {
    compute_leaf_layout(
        inputs,
        style,
        |_, _| 0.0,
        |known, available| {
            let [width, height] = ui.measure_behaviour(id, room(known, available)).size;
            Size { width, height }
        },
    )
}

impl taffy::LayoutPartialTree for Tree<'_> {
    type CustomIdent = String;

    type CoreContainerStyle<'b>
        = &'b taffy::Style
    where
        Self: 'b;

    fn get_core_container_style(&self, node: NodeId) -> Self::CoreContainerStyle<'_> {
        &self.ui.node_at(usize::from(node)).taffy
    }

    fn set_unrounded_layout(&mut self, node: NodeId, layout: &Layout) {
        self.ui.node_at_mut(usize::from(node)).unrounded = *layout;
    }

    fn compute_child_layout(&mut self, node: NodeId, inputs: LayoutInput) -> LayoutOutput {
        self.visited += 1;
        // Below an element whose display is none, nothing takes space.
        if inputs.run_mode == RunMode::PerformHiddenLayout {
            return compute_hidden_layout(self, node);
        }
        compute_cached_layout(self, node, inputs, |tree, node, inputs| {
            let at = tree.ui.node_at(usize::from(node));
            let display = at.taffy.display;
            if display == taffy::Display::None {
                return compute_hidden_layout(tree, node);
            }
            // What a control lays out besides its text: a check box's box and the gap after it,
            // as wide as half of it; a slider is eight thumbs wide, a thumb tall; an item of a
            // menu, its mark and its chevron, each with its gap, whether it shows them or not, so
            // that a menu's labels line up, and its shortcut, two marks after its label, unless a
            // bar of menus holds it; a list to choose from, its mark and the gap before it; a bar
            // of progress, eight marks wide, half a mark tall; a tab, its count's box.
            let control = at.style.control.size * tree.scale;
            // An item of a bar of menus lays out its label alone.
            let in_bar = at
                .parent
                .and_then(|parent| tree.ui.node(parent))
                .is_some_and(|parent| matches!(parent.element.kind, Kind::MenuBar));
            let (mut beside, least) = match at.element.kind {
                Kind::CheckBox { .. } => (control * 1.5, control),
                Kind::Slider { .. } => (control * 8.0, control),
                Kind::MenuItem { .. } if in_bar => (0.0, 0.0),
                Kind::MenuItem { .. } => (control * 3.0, control),
                Kind::Choice { .. } => (control * 1.5, control),
                Kind::Progress { .. } => (control * 8.0, control / 2.0),
                Kind::ColorWell { .. } => (control * 2.5, control),
                _ => (0.0, 0.0),
            };
            if let Kind::MenuItem { shortcut, .. } = &at.element.kind
                && !shortcut.is_empty()
                && !in_bar
            {
                let (shortcut, text_style, scale) =
                    (shortcut.clone(), at.style.text.style.clone(), tree.scale);
                let ui = &mut *tree.ui;
                let width = ui
                    .texts
                    .get(
                        &mut ui.fonts,
                        &shortcut,
                        &text_style,
                        scale,
                        TextBounds::default(),
                    )
                    .width();
                beside += control * 2.0 + width.ceil();
            }
            // A tab's count, after its title, in a box half a mark wider than its digits.
            let at = tree.ui.node_at(usize::from(node));
            if let Kind::Tab {
                count: Some(count), ..
            } = at.element.kind
            {
                let (text_style, scale) = (at.style.text.style.clone(), tree.scale);
                let ui = &mut *tree.ui;
                let width = ui
                    .texts
                    .get(
                        &mut ui.fonts,
                        &count.to_string(),
                        &text_style,
                        scale,
                        TextBounds::default(),
                    )
                    .width();
                beside += width.ceil() + control;
            }
            // A list to choose from is as wide as its widest option.
            let at = tree.ui.node_at(usize::from(node));
            let widest = match &at.element.kind {
                Kind::Choice { options, .. } => {
                    let (options, text_style) = (options.clone(), at.style.text.style.clone());
                    Some(tree.widest(options, &text_style))
                }
                _ => None,
            };
            let at = tree.ui.node_at(usize::from(node));
            let text = match &at.element.kind {
                Kind::Choice { .. } => widest,
                Kind::Label(text) => Some(text.clone()),
                Kind::Button { label, .. }
                | Kind::CheckBox { label, .. }
                | Kind::Tab { title: label, .. }
                | Kind::MenuItem { label, .. }
                | Kind::ToggleButton { label, .. }
                | Kind::Segment { title: label } => Some(label.clone()),
                // A field as tall as a line of its text, even empty.
                Kind::TextField { .. } | Kind::NumberField { .. } => {
                    at.field.as_ref().map(|field| match field.shown().as_ref() {
                        "" => " ".to_owned(),
                        text => text.to_owned(),
                    })
                }
                _ => None,
            };
            // A field of one line does not break its text: it scrolls it; nor does an item of a
            // menu, nor a list to choose from.
            let breaks = !matches!(
                at.element.kind,
                Kind::TextField {
                    multiline: false,
                    ..
                } | Kind::NumberField { .. }
                    | Kind::MenuItem { .. }
                    | Kind::Choice { .. }
            );
            if !tree.laid_out_children(node).is_empty() {
                return match display {
                    taffy::Display::Grid => compute_grid_layout(tree, node, inputs),
                    _ => compute_flexbox_layout(tree, node, inputs),
                };
            }
            let style = at.taffy.clone();
            if let Some(id) = tree.ui.living_at(usize::from(node)) {
                return measure_behaviour(tree.ui, id, inputs, &style);
            }
            let text_style = at.style.text.style.clone();
            let scale = tree.scale;
            compute_leaf_layout(
                inputs,
                &style,
                |_, _| 0.0,
                |known, available| {
                    let Some(text) = text else {
                        return Size {
                            width: beside,
                            height: least,
                        };
                    };
                    let width = match room(known, available) {
                        Room::Width(width) => Some((width - beside).max(0.0)),
                        Room::Least => Some(0.0),
                        Room::Most => None,
                    };
                    let bounds = width
                        .filter(|_| breaks)
                        .map_or(TextBounds::default(), |width| {
                            TextBounds::width(width / scale)
                        });
                    let ui = &mut *tree.ui;
                    let layout = ui
                        .texts
                        .get(&mut ui.fonts, &text, &text_style, scale, bounds);
                    Size {
                        width: layout.width().ceil() + beside,
                        height: layout.height().ceil().max(least),
                    }
                },
            )
        })
    }
}

impl taffy::LayoutContainingBlock for Tree<'_> {
    type OofItemStyle<'b>
        = &'b taffy::Style
    where
        Self: 'b;

    fn get_oof_item_style(&self, node: NodeId) -> Self::OofItemStyle<'_> {
        &self.ui.node_at(usize::from(node)).taffy
    }

    // No element is placed out of its parent's flow: none is hoisted.
    fn clear_hoisted_children(&mut self, _node: NodeId) {}

    fn add_hoisted_children(&mut self, _node: NodeId, _hoisted: &[NodeId]) {}
}

impl CacheTree for Tree<'_> {
    fn cache_get(&mut self, node: NodeId, inputs: &LayoutInput) -> Option<LayoutOutput> {
        self.ui.node_at_mut(usize::from(node)).cache.get(inputs)
    }

    fn cache_store(&mut self, node: NodeId, inputs: &LayoutInput, output: LayoutOutput) {
        self.ui
            .node_at_mut(usize::from(node))
            .cache
            .store(inputs, output);
    }

    fn cache_clear(&mut self, node: NodeId) {
        self.ui.node_at_mut(usize::from(node)).cache.clear();
    }
}

impl taffy::LayoutFlexboxContainer for Tree<'_> {
    type FlexboxContainerStyle<'b>
        = &'b taffy::Style
    where
        Self: 'b;

    type FlexboxItemStyle<'b>
        = &'b taffy::Style
    where
        Self: 'b;

    fn get_flexbox_container_style(&self, node: NodeId) -> Self::FlexboxContainerStyle<'_> {
        &self.ui.node_at(usize::from(node)).taffy
    }

    fn get_flexbox_child_style(&self, child: NodeId) -> Self::FlexboxItemStyle<'_> {
        &self.ui.node_at(usize::from(child)).taffy
    }
}

impl taffy::LayoutGridContainer for Tree<'_> {
    type GridContainerStyle<'b>
        = &'b taffy::Style
    where
        Self: 'b;

    type GridItemStyle<'b>
        = &'b taffy::Style
    where
        Self: 'b;

    fn get_grid_container_style(&self, node: NodeId) -> Self::GridContainerStyle<'_> {
        &self.ui.node_at(usize::from(node)).taffy
    }

    fn get_grid_child_style(&self, child: NodeId) -> Self::GridItemStyle<'_> {
        &self.ui.node_at(usize::from(child)).taffy
    }
}

impl RoundTree for Tree<'_> {
    fn get_unrounded_layout(&self, node: NodeId) -> Layout {
        self.ui.node_at(usize::from(node)).unrounded
    }

    fn set_final_layout(&mut self, node: NodeId, layout: &Layout) {
        self.visited += 1;
        self.ui.node_at_mut(usize::from(node)).layout = *layout;
    }

    fn is_out_of_flow(&self, _node: NodeId) -> bool {
        false
    }

    fn hoisted_child_count(&self, _node: NodeId) -> usize {
        0
    }

    fn get_hoisted_child_id(&self, _node: NodeId, _index: usize) -> NodeId {
        unreachable!("no element is hoisted")
    }
}
