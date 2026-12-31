//! Which rules of the style sheets select an element.

use super::bases::kind_name;
use super::key::named;
use super::{ElementId, Ui, holds};
use crate::theme::Rule;

impl Ui {
    /// Puts in `selected` the rules that select `id`, in their order.
    pub(super) fn select(&self, id: ElementId, selected: &mut Vec<u32>) {
        selected.clear();
        let Some(node) = self.node(id) else {
            return;
        };
        let (kind, classes) = (kind_name(&node.element.kind), &node.element.classes);
        self.rules
            .that_may_select(kind, &node.key, classes, selected);
        selected.retain(|&rule| self.selects(&self.rules[rule as usize], id));
    }

    /// Whether `rule` selects `id`.
    pub(super) fn selects(&self, rule: &Rule, id: ElementId) -> bool {
        let Some(node) = self.node(id) else {
            return false;
        };
        let selector = &rule.selector;
        let kind = kind_name(&node.element.kind);
        if selector.kind.is_some_and(|wanted| wanted != kind)
            || !selector
                .classes
                .iter()
                .all(|class| node.element.has_class(class))
            || selector
                .key
                .as_ref()
                .is_some_and(|key| !named(&node.key, key))
            || !selector
                .states
                .iter()
                .all(|&state| holds(&node.state, state))
            || node.state.own & selector.own_states != selector.own_states
        {
            return false;
        }
        let Some(ancestor) = &selector.inside else {
            return true;
        };
        let mut at = node.parent;
        while let Some(id) = at {
            let Some(node) = self.node(id) else {
                return false;
            };
            if ancestor
                .kind
                .is_none_or(|wanted| wanted == kind_name(&node.element.kind))
                && ancestor
                    .class
                    .as_ref()
                    .is_none_or(|class| node.element.has_class(class))
            {
                return true;
            }
            at = node.parent;
        }
        false
    }
}
