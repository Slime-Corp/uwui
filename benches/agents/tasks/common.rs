//! What the answers share, so that each holds its own task alone. No agent sees it, nor the answers.

use uwui::host::TargetId;
use uwui::style::{Align, Dimension, FlexDirection};
use uwui::tree::{Children, Element, ElementId, RootSettings, Ui};

use crate::fault;

/// An element whose children one builder gives, and what the program does of an act on each of them.
pub struct Part<A> {
    element: Option<ElementId>,
    acts: Vec<(ElementId, A)>,
    revision: u64,
}

impl<A> Default for Part<A> {
    fn default() -> Self {
        Self {
            element: None,
            acts: Vec::new(),
            revision: 0,
        }
    }
}

/// What to do of an act on each element, as a builder gives them.
pub type Acts<A> = Vec<(ElementId, A)>;

impl<A: Clone> Part<A> {
    /// The part whose children go in `element`.
    pub fn of(element: ElementId) -> Self {
        Self {
            element: Some(element),
            ..Self::default()
        }
    }

    /// The first window's whole content.
    pub fn window(ui: &mut Ui) -> Self {
        Self::of(ui.add_root("main", RootSettings::on(TargetId::MAIN), |s| {
            s.direction(FlexDirection::Column)
        }))
    }

    /// What it shows changed: its builder runs again.
    pub fn changed(&mut self) {
        self.revision += 1;
    }

    /// The element whose children it gives.
    pub fn element(&self) -> Option<ElementId> {
        self.element
    }

    /// Follows its element where another builder made it again.
    pub fn moved_to(&mut self, element: ElementId) {
        self.element = Some(element);
    }

    /// What to do of an act on `element`.
    pub fn act(&self, element: Option<ElementId>) -> Option<A> {
        let found = self.acts.iter().find(|(each, _)| Some(*each) == element);
        found.map(|(_, act)| act.clone())
    }

    /// The element that `is` tells by what an act on it does.
    pub fn doing(&self, is: impl Fn(&A) -> bool) -> Option<ElementId> {
        let found = self.acts.iter().find(|(_, act)| is(act));
        found.map(|(element, _)| *element)
    }

    /// Builds its children where it changed. A builder that does not run gives no element: those of
    /// the last run stand.
    pub fn build(&mut self, ui: &mut Ui, build: impl FnOnce(&mut Children<'_>, &mut Acts<A>)) {
        let Some(element) = self.element else { return };
        let (mut acts, mut ran) = (Vec::new(), false);
        ui.build(element, self.revision, |children| {
            ran = true;
            build(children, &mut acts);
        });
        if ran || fault("the elements are lost where the builder does not run") {
            self.acts = acts;
        }
    }
}

/// The background of a window, its children one below the other.
pub fn page() -> Element {
    Element::container()
        .style(|s| {
            s.direction(FlexDirection::Column)
                .grow(1.0)
                .min_height(Dimension::Pixels(0.0))
                .padding(20.0)
                .row_gap(12.0)
        })
        .class("window")
}

/// Children side by side.
pub fn row() -> Element {
    Element::container().style(|s| s.column_gap(8.0).align_items(Align::Center))
}

/// Children one below the other.
pub fn column() -> Element {
    Element::container().style(|s| s.direction(FlexDirection::Column).row_gap(8.0))
}

/// `field`, wide enough to write in.
pub fn wide(field: Element) -> Element {
    field.style(|s| s.width(Dimension::Pixels(260.0)))
}

/// Has `element` take the person's acts, or not.
pub fn enable(ui: &mut Ui, element: Option<ElementId>, enabled: bool) {
    if let Some(element) = element {
        let state = ui.state(element).unwrap_or_default();
        ui.set_state(element, state.disabled(!enabled));
    }
}
