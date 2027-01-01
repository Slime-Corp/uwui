//! What the tree keeps of an element, as it is made.

use std::sync::Arc;

use super::{Changed, Element, ElementState, Key, Node, control, field};
use crate::Rect;
use crate::host::TargetId;
use crate::style::Style;
use crate::text::Decimal;

impl Node {
    /// The node of `element`, drawn on `drawn_on`, which nothing holds yet; `decimal` is what the decimals of a
    /// field of numbers follow.
    pub(super) fn new(key: Key, element: Element, drawn_on: TargetId, decimal: Decimal) -> Self {
        let field = field::given(&element.kind)
            .map(|text| Box::new(field::Field::new(text, &element.kind, decimal)));
        let mut state = ElementState::default();
        let control = control::Control::new(&element.kind, &mut state);
        Self {
            number: 0,
            key,
            parent: None,
            children: Vec::new(),
            style: Arc::new(Style::default()),
            element,
            state,
            root: None,
            drawn_on,
            built: None,
            rebuild: false,
            owner: None,
            rows_built: 0..0,
            scroll: [0.0; 2],
            laid_scroll: [0.0; 2],
            changed: Changed {
                style: true,
                layout: true,
                paint: true,
                meaning: 0,
            },
            taffy: taffy::Style::default(),
            cache: taffy::Cache::new(),
            unrounded: taffy::Layout::with_order(0),
            layout: taffy::Layout::with_order(0),
            rect: Rect::default(),
            clip: None,
            primitives: Vec::new(),
            field,
            control,
            living: None,
            styled: false,
            person_states: 0,
            text_ratio: 1.0,
            motion: None,
            reveal: None,
            layer: None,
            held: None,
            long: None,
        }
    }

    /// The style that it goes to: its own, or the end of its transition under way.
    pub(crate) fn target(&self) -> &Arc<Style> {
        self.motion
            .as_ref()
            .map_or(&self.style, |motion| &motion.target)
    }

    /// Its content box, its box less its padding, in pixels of the screen.
    pub(crate) fn content_box(&self) -> Rect {
        let padding = self.layout.padding;
        Rect::new(
            self.rect.x + padding.left,
            self.rect.y + padding.top,
            self.layout.content_box_width(),
            self.layout.content_box_height(),
        )
    }
}
