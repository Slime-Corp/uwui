//! What an interface is dressed in: its look, the program's own style over it, and what the person prefers of
//! them.

use std::rc::Rc;

use super::{Kind, TEXT_CACHE_BUDGET, Ui};
use crate::behaviour::{KindSpec, Parts};
use crate::document::DocumentErrors;
use crate::preferences::{Preferences, TextSize};
use crate::problem::{Cause, Problem};
use crate::text::{Locale, TextCache};
use crate::theme::look::Variant;
use crate::theme::rules::Rules;
use crate::theme::{
    self, Erased, KindRef, Look, LookError, StyleSheet, Theme, TokenError, TokenValues, Tokens,
};

/// What an interface is dressed in, read.
#[derive(Default)]
pub(super) struct Dressed {
    look: Look,
    /// The program's own, over its look's.
    sheets: Vec<StyleSheet>,
    themes: Vec<Theme>,
    /// What they give for each scheme and contrast that the look has, all read as they are given: one that does
    /// not read is refused then, never as the evening comes.
    read: Vec<Read>,
    /// Which of them shows.
    shown: Variant,
}

/// What a look and the program's own style give, read.
struct Read {
    variant: Variant,
    rules: Rc<Rules>,
    tokens: Rc<TokenValues>,
    /// The tokens that the themes lack, with what to tell of each.
    lacking: Vec<(&'static str, Problem)>,
}

impl Ui {
    /// An interface dressed in `look`, whose fonts are the look's.
    ///
    /// # Errors
    ///
    /// As [`Ui::set_look`].
    pub fn in_look(look: Look) -> Result<Self, LookError> {
        let mut ui = Self::new(look.new_fonts());
        ui.set_look(look)?;
        Ok(ui)
    }

    /// Dresses the interface in `look`, in place of the one before, under the program's own style
    /// ([`Ui::set_style`]), which stays: every element is styled again at the next [`Ui::frame`]. Its kinds and
    /// its tokens are declared and its fonts registered, beside those that are already, and stay once another
    /// look comes. Of the themes that it gives for light and dark and for more contrast, those that the person
    /// prefers show ([`Ui::set_preferences`]), and change with it.
    ///
    /// The program's own sheets are read with it: one that names a piece of the look before, which this one has not,
    /// is refused. Such a program takes them away first, and gives its own of the new look after.
    ///
    /// # Errors
    ///
    /// [`LookError`], for whichever of its schemes: the interface keeps the look that it had.
    pub fn set_look(&mut self, mut look: Look) -> Result<(), LookError> {
        // Those that the look draws, its sheets name.
        let drawn = look.parts.iter().map(|parts| parts.kind);
        let kinds = each_once(look.kinds.iter().copied().chain(drawn));
        self.check_kinds(&kinds)?;
        let mut declared = self.declared.clone();
        for tokens in &look.tokens {
            declare(&mut declared, tokens)?;
        }
        let names = (declared.as_slice(), kinds.as_slice());
        let read = self.read_look(&look, names, &self.look.sheets, &self.look.themes)?;
        self.fonts
            .register_of_look(look.fonts.iter_mut().map(|font| &mut font.0))?;
        // Nothing refuses it any more.
        self.declare_kinds(&kinds)?;
        self.declared = declared;
        self.look.look = look;
        self.look.read = read;
        self.dress();
        Ok(())
    }

    /// Reads `look`, for each scheme that it gives, the program's `sheets` and `themes` over it, which name the
    /// `tokens` and, beside the kinds declared, those of `kinds`.
    fn read_look(
        &self,
        look: &Look,
        (tokens, kinds): (&[Erased], &[&'static KindSpec]),
        sheets: &[StyleSheet],
        themes: &[Theme],
    ) -> Result<Vec<Read>, DocumentErrors> {
        let declared = self.behaviours.declared();
        let kinds = each_once(declared.chain(kinds.iter().copied()));
        let sheets: Vec<StyleSheet> = look.sheets.iter().chain(sheets).cloned().collect();
        let read = |variant| {
            let themes: Vec<Theme> = look.themes_of(variant).chain(themes).cloned().collect();
            let mut values = TokenValues::default();
            let styling = theme::read(
                &sheets,
                &themes,
                tokens,
                kinds.iter().copied(),
                &look.parts,
                &mut values,
            )?;
            let lacking = styling.lacking.iter();
            let lacking = lacking.map(|lacking| (lacking.token.name, lacking.problem(&themes)));
            Ok(Read {
                variant,
                lacking: lacking.collect(),
                rules: Rc::new(styling.rules.into()),
                tokens: Rc::new(values),
            })
        };
        look.variants().into_iter().map(read).collect()
    }

    /// Shows what was read of the look for what the person prefers.
    fn dress(&mut self) {
        let shown = self.look.look.variant(&self.preferences);
        self.look.shown = shown;
        let read = self.look.read.iter().find(|read| read.variant == shown);
        // One without a look nor a style has read nothing.
        let Some(read) = read else {
            return;
        };
        (self.rules, self.tokens) = (Rc::clone(&read.rules), Rc::clone(&read.tokens));
        let told_by_a_call = self.problems.look_changed();
        // Of every scheme, so that who writes the look hears of it, and not the first person who prefers another.
        for (token, problem) in self.look.read.iter().flat_map(|read| &read.lacking) {
            let cause = Cause::Lacking(token);
            self.problems.tell(cause, false, || problem.clone());
        }
        if told_by_a_call {
            self.behaviours_ask_again();
        }
        self.make_bases();
        self.style_all_again();
        // The frame's tokens give the windows' shapes.
        self.reshape_frames();
    }

    /// What the look draws the widgets of `kind` with; none for what their crate does.
    pub(super) fn look_parts_of(&self, kind: KindRef) -> Option<&'static Parts> {
        let KindRef::Declared(kind) = kind else {
            return None;
        };
        let mut parts = self.look.look.parts.iter().rev();
        parts.find(|parts| parts.kind.is(kind)).copied()
    }

    /// Styles the elements with the program's own `sheets` and `themes`, which stack over those of its look
    /// ([`Ui::set_look`]), where it has one, in place of those given before: with the rules, in their order and the order of their
    /// files, their names given the values of the themes, stacked: of the themes that give a name, the
    /// last gives its value, and the values that name it follow it. Every element's style is made
    /// again at the next [`Ui::frame`]. Each *token* that the interface declared
    /// ([`Ui::declare_tokens`]), the core's *roles* among them ([`theme`]), is read here once, in
    /// its kind (`docs/adr/0238-tokens-typed-named-in-code-declared-by-each-crate.md`); a token
    /// that the themes lack takes its fallback, the values that an interface given no theme draws
    /// in, with a warning once for each token, given only when themes are given. An element's style
    /// starts from its kind's defaults, whose colors are the roles' values
    /// (`docs/adr/0230-the-cores-roles-and-each-kinds-defaults.md`). A rule that selects an element sets
    /// the fields of its style that it gives; a later rule, those it gives in turn; then the
    /// element's own style ([`Element::style`](crate::tree::Element::style)), in the *mask order*
    /// (`docs/adr/0231-an-elements-own-style-written-in-code.md`): its base sets each field that
    /// it writes, but where the last rule that set it names a state, then its states that hold
    /// set theirs, in the order hovered, focused, focus shown, pressed, checked, expanded,
    /// selected, disabled; last, the user's size of text scales the text's size
    /// ([`Ui::set_preferences`]). A color, a list and an option are each one field; an array's elements
    /// are each one. The styles made are kept and shared, for up to 64 of a kind's defaults, an
    /// element's own style and its own states that hold, that the same rules select: past them,
    /// the style of such an element is made again each time, more slowly.
    ///
    /// # Errors
    ///
    /// [`DocumentErrors`], each error at its line, the errors of every document gathered: if a
    /// theme or a style sheet is of a later version of its format than this crate reads
    /// ([`Theme::VERSION`](crate::theme::Theme::VERSION),
    /// [`StyleSheet::VERSION`](crate::theme::StyleSheet::VERSION)), which the error keeps
    /// ([`DocumentError::later`](crate::DocumentError::later)), or writes its version wrongly; if
    /// a theme is not a document of KDL, gives a value outside its groups or not of its group's
    /// kind, gives a name twice, or in another group than a theme below it gave it, writes
    /// `#null`, a duration without its unit or negative, a unit on a name, a number that is not
    /// finite or past an `f32`, names a value that no theme gives or of another kind, a chain of
    /// names that comes back to itself or passes its bound, or a color function unknown, given what
    /// it does not take, nested past its bound or computing a color that is no finite number; if a
    /// theme gives a declared token a value of another group; if a style
    /// sheet is not a document of its types, names a value that no theme gives or of a kind that its
    /// field does not hold, sets some of a color's channels and not all, or a rule that names a kind
    /// sets what that kind does not read ([`theme`]): the interface keeps the style it had.
    pub fn set_style(
        &mut self,
        sheets: &[StyleSheet],
        themes: &[Theme],
    ) -> Result<(), DocumentErrors> {
        let names = (self.declared.as_slice(), [].as_slice());
        let read = self.read_look(&self.look.look, names, sheets, themes)?;
        self.look.sheets = sheets.to_vec();
        self.look.themes = themes.to_vec();
        self.look.read = read;
        self.dress();
        Ok(())
    }

    /// Declares the tokens of `tokens`, a crate's list, which [`Ui::set_style`] then reads in their
    /// kinds from the themes that it takes, from its next call
    /// (`docs/adr/0238-tokens-typed-named-in-code-declared-by-each-crate.md`): a program declares
    /// each list once, before it gives its themes; until then, its tokens take their fallbacks. The
    /// core's roles are always declared. A token declared again, of the same name, kind and
    /// fallback, is the same token, and declared once. A token that an own style names and that no
    /// list declared takes its fallback, the themes unread, with one warning: its list was not
    /// declared.
    ///
    /// # Errors
    ///
    /// [`TokenError::DeclaredTwice`] if the list declares a name that a token of another kind or
    /// another fallback already holds, the core's roles among them, or holds such a name twice;
    /// [`TokenError::FallbackCycle`] if a token's fallbacks come back to it, which tokens written as
    /// `static` allow: none of its tokens is declared.
    pub fn declare_tokens(&mut self, tokens: &Tokens) -> Result<(), TokenError> {
        declare(&mut self.declared, tokens)
    }

    /// Applies what the user chose over every look.
    ///
    /// - Light or dark, and more contrast, choose among the themes of its look ([`Ui::set_look`]), every element
    ///   styled again at the next [`Ui::frame`] where they choose others; nothing changes for one that gives no
    ///   others, nor for one styled by [`Ui::set_style`] alone.
    /// - The size of text scales every text's size, whether a rule or the element's own style gave
    ///   it, after the own states, the fourth step of the mask order ([`Ui::set_style`]). A text
    ///   whose first font is its style's font of icons (`icons.font`) keeps its size, so that icons
    ///   stay in their boxes; a control's marks take its control's size. A list's rows grow by
    ///   the curve's ratio at the list's own size of text, each whole in pixels of the screen.
    ///   Other lengths stay: a box of fixed size that holds a text should take a least size instead.
    ///   A change of it styles every element again at the next [`Ui::frame`].
    /// - Less motion ends every transition at once, those under way too, as `prefers-reduced-motion`.
    /// - Less transparency makes every window's frame solid, without margins, shadow or rounded
    ///   corners ([`Ui::window_shape`]), as `prefers-reduced-transparency` asks of a web page.
    pub fn set_preferences(&mut self, preferences: Preferences) {
        // Text at 100 % is drawn as where nothing is said.
        let unsaid = TextSize::factor(1.0).ok();
        let drawn = |given: &Preferences| given.text_size.clone().or(unsaid.clone());
        let text_changed = drawn(&preferences) != drawn(&self.preferences);
        let transparency_changed =
            preferences.reduced_transparency != self.preferences.reduced_transparency;
        let less_motion = |given: &Preferences| given.reduced_motion == Some(true);
        let motion_changed = less_motion(&preferences) != less_motion(&self.preferences);
        self.preferences = preferences;
        if self.look.look.variant(&self.preferences) != self.look.shown {
            self.dress();
        }
        if transparency_changed {
            self.reshape_frames();
        }
        if motion_changed {
            self.behaviours_motion_changed();
        }
        if self.preferences.reduced_motion == Some(true) {
            for id in std::mem::take(&mut self.moving) {
                self.finish_motion(id);
            }
        }
        if text_changed {
            // No text of the size before is asked for again, and those kept would leave no room for the next.
            self.texts = TextCache::new(TEXT_CACHE_BUDGET);
            self.style_all_again();
        }
    }

    /// Writes the interface's texts by `locale`, English of no region until it is given one: what a widget on
    /// [the contract](crate::behaviour) shows and means is written again at the next [`Ui::frame`], and fields of
    /// numbers show theirs with its decimals, what a person was typing there kept. The elements that the program
    /// gives strings show them as they are: it gives them again.
    pub fn set_locale(&mut self, locale: Locale) {
        if locale == self.locale {
            return;
        }
        let (before, now) = (self.locale.decimal(), locale.decimal());
        self.locale = locale;
        self.behaviours_ask_again();
        for slot in &mut self.slots {
            if let Some(node) = &mut slot.node
                && let Some(field) = node.field.as_mut()
                && matches!(node.element.kind, Kind::NumberField { .. })
            {
                field.respell(before, now);
            }
        }
        for root in self.roots.clone() {
            self.mark_all(root);
            self.mark_meaning_below(root);
        }
    }

    /// The locale that its texts are written by ([`Ui::set_locale`]).
    pub fn locale(&self) -> &Locale {
        &self.locale
    }

    /// What the user chose over every look ([`Ui::set_preferences`]).
    pub fn preferences(&self) -> &Preferences {
        &self.preferences
    }
}

/// Adds `tokens` to those of `declared`, whole or not at all.
fn declare(declared: &mut Vec<Erased>, tokens: &Tokens) -> Result<(), TokenError> {
    let mut added: Vec<Erased> = Vec::new();
    for token in tokens.each() {
        let mut before = declared.iter().chain(&added);
        match before.find(|declared| declared.name == token.name) {
            Some(declared) if declared.same(&token) => {}
            Some(_) => return Err(TokenError::DeclaredTwice { name: token.name }),
            None if token.falls_back_in_a_cycle() => {
                return Err(TokenError::FallbackCycle { name: token.name });
            }
            None => added.push(token),
        }
    }
    declared.extend(added);
    Ok(())
}

/// Each of `kinds` once, in their order.
fn each_once(kinds: impl Iterator<Item = &'static KindSpec>) -> Vec<&'static KindSpec> {
    let mut once: Vec<&'static KindSpec> = Vec::new();
    for kind in kinds {
        if !once.iter().any(|known| known.is(kind)) {
            once.push(kind);
        }
    }
    once
}
