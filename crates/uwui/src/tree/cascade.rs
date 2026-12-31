//! The style that rules and an element's own style make, in the mask order.

use std::rc::Rc;
use std::sync::Arc;

use super::Ui;
use crate::behaviour::{MOST_PROPERTIES, PartStyle, PartStyles};
use crate::style::{OWN_STATES, OwnStyle, Style, StyleDeclaration, TextLookDeclaration, state_bit};
use crate::text::TextStyleDeclaration;
use crate::theme::KindRef;

/// A set of a style's leaves, by their numbers: its fields', then those of its kind's own properties.
#[derive(Default)]
struct Leaves([u128; 2]);

const _: () = assert!(
    Style::LEAVES + MOST_PROPERTIES <= 256,
    "a style's leaves fit in a mask of 256"
);

impl Leaves {
    fn set(&mut self, leaf: usize, held: bool) {
        let bit = 1 << (leaf % 128);
        if held {
            self.0[leaf / 128] |= bit;
        } else {
            self.0[leaf / 128] &= !bit;
        }
    }

    fn has(&self, leaf: usize) -> bool {
        self.0[leaf / 128] & (1 << (leaf % 128)) != 0
    }
}

impl Ui {
    /// The style that the rules `selected` and `own`, in the own states `held`, make over the base
    /// of the place `base`, in the mask order
    /// (`docs/adr/0231-an-elements-own-style-written-in-code.md`): the rules' declarations in their
    /// order; then the own base's, each where the last rule that set its leaf names no state; then
    /// the own states' that hold, in the order of [`OWN_STATES`]; then the user's size of text
    /// (`docs/adr/0237-the-users-text-size-and-less-motion-density-and-contrast-by-names.md`).
    /// Gives the style and what the size of text multiplied its text by.
    ///
    /// An element of a person's root (`persons`) takes nothing from the rules but its text's fonts,
    /// those of the rules that name no state, followed by every family registered: no rule of the program's draws, moves or hides a
    /// question put to the person, and a font that the rules forget leaves it no blank words
    /// (`docs/adr/0336-m6d9a3a2c2b-the-persons-roots-drawn-apart-one-consent-for-both-hosts-in-the-looks-colors.md`).
    pub(super) fn compose(
        &self,
        base: u16,
        selected: &[u32],
        own: &OwnStyle,
        held: u8,
        persons: bool,
    ) -> (Style, f32) {
        let mut style = self.bases[usize::from(base)].clone();
        // The leaves that a rule naming a state set last.
        let mut by_state = Leaves::default();
        for &rule in selected {
            let rule = &self.rules[rule as usize];
            if rule.selector.part.is_some() {
                continue;
            }
            let stateful = rule.selector.has_states();
            for declaration in &rule.declarations {
                if persons && (stateful || !sets_fonts(declaration)) {
                    continue;
                }
                declaration.apply(&mut style);
                by_state.set(declaration.leaf(), stateful);
            }
        }
        if persons {
            let fonts = &mut style.text.style.fonts;
            for family in self.fonts.registered() {
                if !fonts.contains(family) {
                    fonts.push(family.clone());
                }
            }
        }
        for declaration in own.base() {
            if !by_state.has(declaration.leaf()) {
                own.declaration(declaration, &self.tokens).apply(&mut style);
            }
        }
        for state in OWN_STATES {
            if held & state_bit(state) != 0 {
                for declaration in own.in_state(state) {
                    own.declaration(declaration, &self.tokens).apply(&mut style);
                }
            }
        }
        let ratio = self.text_ratio(&style);
        if ratio != 1.0 {
            style.text.style.size *= ratio;
        }
        (style, ratio)
    }

    /// How the rules `selected`, those of a widget of `kind` whose style is `widget`, its text multiplied by
    /// `widgets_ratio`, style its parts, and the pieces that the look draws it with: none where the look gives none and no rule names a part of that
    /// kind, whatever it asks for besides.
    pub(super) fn compose_parts(
        &mut self,
        kind: KindRef,
        selected: &[u32],
        (widget, widgets_ratio): (&Arc<Style>, f32),
    ) -> Option<Rc<PartStyles>> {
        let tree = self.look_parts_of(kind);
        if tree.is_none() && !self.rules.style_parts_of(kind) {
            return None;
        }
        let rules = Rc::clone(&self.rules);
        let of_parts = selected.iter().filter_map(|&rule| {
            let rule = &rules[rule as usize];
            Some((rule.selector.part?, &rule.declarations))
        });
        let mut styled: Vec<PartStyle> = Vec::new();
        for (name, declarations) in of_parts {
            let at = styled.iter().position(|part| part.name == name);
            let at = at.unwrap_or_else(|| {
                styled.push(PartStyle::new(name, widget));
                styled.len() - 1
            });
            let part = &mut styled[at];
            let style = Arc::make_mut(&mut part.style);
            for declaration in declarations {
                match declaration {
                    StyleDeclaration::Paint(_) => part.paint.push(declaration.clone()),
                    _ => {
                        declaration.apply(style);
                        if !declaration.lays_out() {
                            part.colors.push(declaration.clone());
                        }
                    }
                }
                // Its widget's has the person's size of text already.
                part.sized |= sets_size(declaration);
            }
        }
        for part in &mut styled {
            if part.sized || is_icon(&part.style) != is_icon(widget) {
                let style = Arc::make_mut(&mut part.style);
                if !part.sized {
                    style.text.style.size /= widgets_ratio;
                }
                let ratio = self.text_ratio(style);
                style.text.style.size *= ratio;
            }
            part.fontless = self.fonts.lack(&part.style.text.style.fonts);
        }
        Some(Rc::new(PartStyles::new(Arc::clone(widget), styled, tree)))
    }

    /// What the user's size of text multiplies the text of `style` by: 1 for an icon, a text whose
    /// first font is the style's font of icons, which stays in its box.
    fn text_ratio(&self, style: &Style) -> f32 {
        match &self.preferences.text_size {
            Some(text_size) if !is_icon(style) && !text_size.is_identity() => {
                text_size.ratio(style.text.style.size)
            }
            _ => 1.0,
        }
    }
}

/// Whether a text of `style` is an icon: in the style's font of icons.
fn is_icon(style: &Style) -> bool {
    let icons = &style.icons.font;
    !icons.is_empty() && style.text.style.fonts.first() == Some(icons)
}

/// Whether `declaration` sets a text's size.
fn sets_size(declaration: &StyleDeclaration) -> bool {
    matches!(
        declaration,
        StyleDeclaration::Text(TextLookDeclaration::Style(TextStyleDeclaration::Size(_)))
    )
}

/// Whether `declaration` sets a text's fonts, all that a person's root takes from a rule.
fn sets_fonts(declaration: &StyleDeclaration) -> bool {
    matches!(
        declaration,
        StyleDeclaration::Text(TextLookDeclaration::Style(TextStyleDeclaration::Fonts(_)))
    )
}

#[cfg(test)]
mod tests {
    use super::Leaves;

    #[test]
    fn each_leaf_of_the_256_is_set_apart_from_the_others() {
        for leaf in 0..256 {
            let mut leaves = Leaves::default();
            leaves.set(leaf, true);
            assert!((0..256).all(|other| leaves.has(other) == (other == leaf)));
            leaves.set((leaf + 128) % 256, false);
            assert!(leaves.has(leaf));
            leaves.set(leaf, false);
            assert!(!leaves.has(leaf));
        }
    }
}
