//! An element as a builder describes it.

use std::panic::Location;
use std::rc::Rc;

use super::live::{Bound, Followed, Handler};
use super::{ChoiceOption, Class, ItemMark, Kind, Role, StyleBuilder, Tooltip, Ui, Units};
use crate::action::Action;
use crate::color::Color;
use crate::declaration::Call;
use crate::signals::{Given, Value};
use crate::style::OwnStyle;

/// An element as a builder describes it: what it is, its classes and its style. The tree keeps
/// the element it built before for the same key and kind, and redoes of it only what changed.
///
/// Its style starts from its kind's defaults, whose colors the themes' roles give; then come the
/// rules that select it, in their order, then its own style, which its code writes
/// ([`Element::style`]), in the *mask order* ([`Ui::set_style`]): what the code sets is kept,
/// whatever its value, but where the last rule that set a field names a state, which the code's
/// base gives way to; the code's own states come last. A color, a list and an option are each one
/// field, set whole; an array's elements are each one: a width set leaves the height alone.
///
/// Its text, its value, its name are given as they are, or by a closure that reads
/// [signals](crate::signals), run again each time that one of them changes ([`Given`]).
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Element {
    /// What it is.
    pub kind: Kind,
    /// The classes that rules select it by.
    pub classes: Vec<Class>,
    /// What its code wrote of its style ([`Element::style`]).
    pub style: OwnStyle,
    /// What it is to whoever reads the interface without seeing it; `None` for what its kind
    /// makes it ([`Ui::meaning`]).
    pub role: Option<Role>,
    /// Its name to whoever reads the interface without seeing it; `None` for a button's label or a
    /// text's, or no name.
    pub name: Option<String>,
    /// What shows below it once the pointer has rested on it for half a second of the interface's
    /// clock, or once the keys gave it the focus, and that screen readers read as its description
    /// (`docs/adr/0150-layers.md`); `None` for none.
    pub tooltip: Option<Tooltip>,
    /// The text that a field shows, in its control's track color, while it holds nothing, and that
    /// screen readers read as its placeholder (`docs/adr/0151-rich-widgets.md`); `None` for none,
    /// and for an element that is no field.
    pub placeholder: Option<String>,
    /// Its level in a tree, from 1 for the tree's top items, which screen readers read
    /// (`docs/adr/0167-the-hierarchy.md`); `None` for an element that has none.
    pub level: Option<usize>,
    /// Whether it opens and closes, open or not as its state says
    /// ([`ElementState::expanded`](super::ElementState::expanded)), as an item of a tree that holds others: screen readers say so of it.
    pub expandable: bool,
    /// Whether the pointer drags it once pressed and moved a few pixels, rather than press it
    /// (`docs/adr/0168-rearranging-the-hierarchy.md`).
    pub draggable: bool,
    /// Whether what is dragged drops on it ([`ActionKind::Dropped`](crate::action::ActionKind::Dropped)).
    pub drop_target: bool,
    /// Whether it is a pane, one of the places of its root that F6 moves the focus between
    /// (`docs/adr/0172-regions-of-tabs.md`).
    pub pane: bool,
    /// The number of the answer that it and what it holds ask of the person alone, whom no agent
    /// answers for ([`Element::guarded`]); `None` for an element that asks nothing so.
    pub guard: Option<u64>,
    /// The action that a press of it runs ([`Element::runs`]); `None` for an element whose press
    /// the program reads itself.
    pub runs: Option<Box<Call>>,
    /// What it was given to run, until the tree holds it.
    pub(super) bound: Option<Box<Bound>>,
}

impl Element {
    /// A box that holds others.
    pub fn container() -> Self {
        Self::of(Kind::Container)
    }

    /// A text.
    #[track_caller]
    pub fn label<M>(text: impl Given<String, M>) -> Self {
        Self::of(Kind::Label(String::new())).with_value(text, put_text)
    }

    /// A button with its label.
    #[track_caller]
    pub fn button<M>(label: impl Given<String, M>) -> Self {
        let kind = Kind::Button {
            label: String::new(),
        };
        Self::of(kind).with_value(label, put_text)
    }

    /// A box whose children scroll inside it.
    pub fn scroll() -> Self {
        Self::of(Kind::Scroll)
    }

    /// A list of `rows` rows of `row_height` logical pixels, of which only those that show are
    /// built. Its rows grow with the user's size of text at the list's own text, each whole in
    /// pixels of the screen ([`Ui::set_preferences`]).
    #[track_caller]
    pub fn list<M>(rows: impl Given<usize, M>, row_height: f32) -> Self {
        Self::of(Kind::List {
            rows: 0,
            row_height,
        })
        .with_value(rows, |kind, given| {
            if let Kind::List { rows, .. } = kind {
                *rows = given;
            }
        })
    }

    /// A field of one line of text, holding `text`.
    #[track_caller]
    pub fn text_field<M>(text: impl Given<String, M>) -> Self {
        let kind = Kind::TextField {
            text: String::new(),
            multiline: false,
            search: false,
            secret: false,
        };
        Self::of(kind).with_value(text, put_text)
    }

    /// A field of several lines of text, holding `text`.
    #[track_caller]
    pub fn text_area<M>(text: impl Given<String, M>) -> Self {
        let kind = Kind::TextField {
            text: String::new(),
            multiline: true,
            search: false,
            secret: false,
        };
        Self::of(kind).with_value(text, put_text)
    }

    /// A field of search, of one line, holding `text`.
    #[track_caller]
    pub fn search_field<M>(text: impl Given<String, M>) -> Self {
        let kind = Kind::TextField {
            text: String::new(),
            multiline: false,
            search: true,
            secret: false,
        };
        Self::of(kind).with_value(text, put_text)
    }

    /// A field of one line of a secret, holding `text`, as a password: drawn masked, its text read
    /// by the program alone ([`Kind::TextField`]'s `secret`). To show it, as the person asks, build
    /// an [`Element::text_field`] in its place under the same key: the input method is still told a
    /// secret, which it is not of a field that was never one.
    #[track_caller]
    pub fn secret_field<M>(text: impl Given<String, M>) -> Self {
        let kind = Kind::TextField {
            text: String::new(),
            multiline: false,
            search: false,
            secret: true,
        };
        Self::of(kind).with_value(text, put_text)
    }

    /// A field of a number, holding `value`, which a drag of one logical pixel changes by `step`.
    /// What the user types reads as an expression: the four operations, parentheses, a sign, `pi`,
    /// and `sqrt`, `sin`, `cos`, `abs`, `min` and `max`, whose angles are in radians. Its decimals follow a point,
    /// or a comma where the application's [locale](crate::text::Locale) has one: `2,5` reads there, `2.5` does
    /// everywhere, and a semicolon parts the arguments of a function, `max(1,5; 2)`.
    #[track_caller]
    pub fn number_field<M>(value: impl Given<f64, M>, step: f64) -> Self {
        let kind = Kind::NumberField {
            value: 0.0,
            step,
            prefix: String::new(),
            units: Units::None,
            single_precision: false,
        };
        Self::of(kind).with_value(value, put_number)
    }

    /// A bar of tabs, the tab at `chosen` among those that its builder adds chosen.
    #[track_caller]
    pub fn tab_bar<M>(chosen: impl Given<usize, M>) -> Self {
        Self::of(Kind::TabBar { chosen: 0 }).with_value(chosen, put_chosen)
    }

    /// A tab of a bar of tabs, with its title.
    #[track_caller]
    pub fn tab<M>(title: impl Given<String, M>) -> Self {
        let kind = Kind::Tab {
            title: String::new(),
            count: None,
        };
        Self::of(kind).with_value(title, put_text)
    }

    /// A tab of a bar of tabs, with its title and the count that it shows after it.
    #[track_caller]
    pub fn counted_tab<M, N>(title: impl Given<String, M>, count: impl Given<u64, N>) -> Self {
        Self::tab(title).with_value(count, |kind, given| {
            if let Kind::Tab { count, .. } = kind {
                *count = Some(given);
            }
        })
    }

    /// A button that stays pressed, with its label, on or off.
    #[track_caller]
    pub fn toggle_button<L, O>(label: impl Given<String, L>, on: impl Given<bool, O>) -> Self {
        let kind = Kind::ToggleButton {
            label: String::new(),
            on: false,
        };
        Self::of(kind)
            .with_value(label, put_text)
            .with_value(on, put_on)
    }

    /// A control of segments, the segment at `chosen` among those that its builder adds chosen.
    #[track_caller]
    pub fn segments<M>(chosen: impl Given<usize, M>) -> Self {
        Self::of(Kind::Segments { chosen: 0 }).with_value(chosen, put_chosen)
    }

    /// A segment of a control of segments, with its title.
    #[track_caller]
    pub fn segment<M>(title: impl Given<String, M>) -> Self {
        let kind = Kind::Segment {
            title: String::new(),
        };
        Self::of(kind).with_value(title, put_text)
    }

    /// A bar of progress at `share`, from 0 to 1, or moving without one, for none. A
    /// [`LiveValue`](crate::live::LiveValue) makes it a meter, drawn at each frame without running anything of
    /// the program's.
    #[track_caller]
    pub fn progress<M>(share: impl Given<Option<f32>, M>) -> Self {
        Self::of(Kind::Progress { share: None }).with_value(share, |kind, given| {
            if let Kind::Progress { share } = kind {
                *share = given;
            }
        })
    }

    /// Two panels side by side, or one above the other, the first taking `share` of its length;
    /// its builder adds them.
    #[track_caller]
    pub fn split<M>(side_by_side: bool, share: impl Given<f32, M>) -> Self {
        let kind = Kind::Split {
            side_by_side,
            share: 0.0,
        };
        Self::of(kind).with_value(share, put_share)
    }

    /// A border between the child of its box before it and the child after it, the two side by
    /// side or one above the other, the first taking `share` of their length
    /// (`docs/adr/0172-regions-of-tabs.md`).
    #[track_caller]
    pub fn splitter<M>(side_by_side: bool, share: impl Given<f32, M>) -> Self {
        let kind = Kind::Splitter {
            side_by_side,
            share: 0.0,
        };
        Self::of(kind).with_value(share, put_share)
    }

    /// The box of a section's header, whose builder adds what it holds.
    pub fn section_header() -> Self {
        Self::of(Kind::SectionHeader)
    }

    /// A section that folds, with its title, open or not.
    #[track_caller]
    pub fn section<T, O>(title: impl Given<String, T>, open: impl Given<bool, O>) -> Self {
        let kind = Kind::Section {
            title: String::new(),
            open: false,
        };
        Self::of(kind)
            .with_value(title, put_text)
            .with_value(open, put_on)
    }

    /// A slider from `min` to `max`, at `value`, by multiples of `step` from `min`, 0 for any
    /// value.
    #[track_caller]
    pub fn slider<M>(value: impl Given<f64, M>, min: f64, max: f64, step: f64) -> Self {
        let kind = Kind::Slider {
            value: min,
            min,
            max,
            step,
            logarithmic: false,
            reversed: false,
        };
        Self::of(kind).with_value(value, put_number)
    }

    /// A menu, whose builder adds its items.
    pub fn menu() -> Self {
        Self::of(Kind::Menu)
    }

    /// A bar of menus, whose builder adds its items, each of [`ItemMark::Submenu`], which opens its
    /// menu: an item of another mark in a bar is pressed as a menu's item is, opening nothing.
    pub fn menu_bar() -> Self {
        Self::of(Kind::MenuBar)
    }

    /// An item of a menu, with its label, the chord of its shortcut as the user reads it, empty for
    /// none, and its mark. It stands in an [`Element::menu`] or an [`Element::menu_bar`], which the
    /// arrows move in.
    #[track_caller]
    pub fn menu_item<L, M>(
        label: impl Given<String, L>,
        shortcut: impl Into<String>,
        mark: impl Given<ItemMark, M>,
    ) -> Self {
        let kind = Kind::MenuItem {
            label: String::new(),
            shortcut: shortcut.into(),
            mark: ItemMark::None,
        };
        Self::of(kind)
            .with_value(label, put_text)
            .with_value(mark, |kind, given| {
                if let Kind::MenuItem { mark, .. } = kind {
                    *mark = given;
                }
            })
    }

    /// A panel that floats over a window, with its title, open or not.
    #[track_caller]
    pub fn floating_panel<T, O>(title: impl Given<String, T>, open: impl Given<bool, O>) -> Self {
        let kind = Kind::FloatingPanel {
            title: String::new(),
            open: false,
        };
        Self::of(kind)
            .with_value(title, put_text)
            .with_value(open, put_on)
    }

    /// A color well of `color` ([`Kind::ColorWell`]).
    #[track_caller]
    pub fn color_well<M>(color: impl Given<Color, M>) -> Self {
        let kind = Kind::ColorWell {
            color: Color::TRANSPARENT,
        };
        Self::of(kind).with_value(color, |kind, given| {
            if let Kind::ColorWell { color } = kind {
                *color = given;
            }
        })
    }

    /// A list to choose from, of `options`, the one at `chosen` chosen: each a label, or a
    /// [`ChoiceOption`] that may be disabled and carry help.
    #[track_caller]
    pub fn choice<M>(
        options: impl IntoIterator<Item = impl Into<ChoiceOption>>,
        chosen: impl Given<usize, M>,
    ) -> Self {
        let options = options.into_iter().map(Into::into).collect();
        Self::of(Kind::Choice { options, chosen: 0 }).with_value(chosen, put_chosen)
    }

    /// An element of `kind`, of no class and no style of its own.
    pub fn of(kind: Kind) -> Self {
        Self {
            kind,
            classes: Vec::new(),
            style: OwnStyle::default(),
            role: None,
            name: None,
            tooltip: None,
            placeholder: None,
            level: None,
            expandable: false,
            draggable: false,
            drop_target: false,
            pane: false,
            guard: None,
            runs: None,
            bound: None,
        }
    }

    /// The element, its own style written by `write` after what it held: the declarations that
    /// `write` sets, whatever their values, for its base and its states, with the place of this
    /// call ([`OwnStyle`], `docs/adr/0231-an-elements-own-style-written-in-code.md`).
    #[must_use]
    #[track_caller]
    pub fn style(mut self, write: impl FnOnce(StyleBuilder) -> StyleBuilder) -> Self {
        self.style
            .extend(write(StyleBuilder::new(Location::caller())));
        self
    }

    /// The element, holding the class `class` too. A style sheet's rule never selects a class that
    /// starts with `$`, which there begins the name of a theme's value. A debug build tells of any other that no rule and no scope of the shortcuts names ([`Ui::problems`]).
    #[must_use]
    #[track_caller]
    pub fn class(mut self, class: impl Into<String>) -> Self {
        self.classes
            .push(Class::given(class.into(), Location::caller()));
        self
    }

    /// The element, which uwui itself shows, holding the class `class` too.
    pub(crate) fn own_class(mut self, class: &str) -> Self {
        self.classes.push(Class::own(class));
        self
    }

    /// Whether it holds the class `name`.
    pub(super) fn has_class(&self, name: &str) -> bool {
        self.classes.iter().any(|class| class.name() == name)
    }

    /// The element, holding the class `class` while `holds` says so: most often a closure that reads a
    /// [signal](crate::signals), `move || chosen.get() == song`.
    #[must_use]
    #[track_caller]
    pub fn class_if<M>(mut self, class: impl Into<String>, holds: impl Given<bool, M>) -> Self {
        match holds.value() {
            Value::Still(true) => return self.class(class),
            Value::Still(false) => {}
            Value::Follows(holds) => self.follow(Followed::class(&class.into(), holds)),
            Value::Live(..) => unreachable!("a number"),
        }
        self
    }

    /// The element, a button or an item of a menu, whose press, by the person or by an agent, runs `run`
    /// in place of being given to the program ([`Ui::take_actions`]). What it reads of a
    /// [signal](crate::signals) is its value of the moment. It acts on the interface as who pressed does
    /// ([`Ui::as_origin`]). Given twice, both run, in their order. What `run` makes, a signal, an effect,
    /// lasts as long as the element: made at each press, they pile up.
    ///
    /// ```
    /// # use uwui::signals::Signal;
    /// # use uwui::tree::Element;
    /// # fn add(count: Signal<u32>) -> Element {
    /// Element::button("Add").on_press(move |_| count.update(|count| *count += 1))
    /// # }
    /// ```
    #[must_use]
    #[track_caller]
    pub fn on_press(mut self, run: impl Fn(&mut Ui) + 'static) -> Self {
        self.handle(Handler::Press {
            run: Rc::new(run),
            made: Location::caller(),
        });
        self
    }

    /// The element, whose actions run `run` in place of being given to the program
    /// ([`Ui::take_actions`]): what a field's text became, a box checked, a menu asked for. Two stay the
    /// program's, though they name the element that holds the focus: an action that it declared, which a
    /// shortcut or [`Element::runs`] runs, and an [`Intent`](crate::action::Intent), Escape, or Enter where it neither presses nor commits. Where
    /// [`Element::on_press`] is given too, a press runs both. What it reads of a
    /// [signal](crate::signals) is its value of the moment. It acts on the interface as who did the action does ([`Ui::as_origin`]).
    ///
    /// To correct what a field holds, write the signal that its text follows, by
    /// [`Signal::update`](crate::signals::Signal::update): [`Ui::set_value`] commits, which runs `run`
    /// again. What `run` makes, a signal, an effect, lasts as long as the element.
    ///
    /// ```
    /// # use uwui::action::{ActionKind, FieldValue};
    /// # use uwui::signals::Signal;
    /// # use uwui::tree::Element;
    /// # fn loops(looped: Signal<bool>) -> Element {
    /// Element::toggle_button("Loop", move || looped.get()).on_action(move |_, action| {
    ///     if let ActionKind::Changed(FieldValue::Checked(on)) = action.kind {
    ///         looped.set(on);
    ///     }
    /// })
    /// # }
    /// ```
    #[must_use]
    #[track_caller]
    pub fn on_action(mut self, run: impl Fn(&mut Ui, &Action) + 'static) -> Self {
        self.handle(Handler::Action {
            run: Rc::new(run),
            made: Location::caller(),
        });
        self
    }

    /// The element, of the role `role` ([`Ui::meaning`]).
    #[must_use]
    pub fn role(mut self, role: Role) -> Self {
        self.role = Some(role);
        self
    }

    /// The element at `level` in a tree, from 1 for the tree's top items, as an item of a tree
    /// ([`Role::TreeItem`]) is: screen readers read it (`docs/adr/0167-the-hierarchy.md`).
    #[must_use]
    pub fn level(mut self, level: usize) -> Self {
        self.level = Some(level);
        self
    }

    /// The element, which the pointer drags once pressed and moved a few pixels, rather than press
    /// it, onto an element that takes drops ([`Element::drop_target`], [`Ui::dragging`]); agents
    /// drop it through [`Ui::drop`] (`docs/adr/0168-rearranging-the-hierarchy.md`).
    #[must_use]
    pub fn draggable(mut self) -> Self {
        self.draggable = true;
        self
    }

    /// The element, a pane: one of the places of its root that F6 moves the focus between, to its
    /// first element that takes the focus (`docs/adr/0172-regions-of-tabs.md`).
    #[must_use]
    pub fn pane(mut self) -> Self {
        self.pane = true;
        self
    }

    /// The element, which asks something of the person alone, through the buttons that it holds: a
    /// change that an agent proposes, to keep or to refuse. No agent acts on it nor on what it
    /// holds, nor moves the focus into it, though it reads them as any element. It holds the layers
    /// that stand beside or over it, or over what it holds, too: the list of a choice, the picker of
    /// a color well, the menu of a button; no agent acts in one whose opener is gone either, which the
    /// next frame closes. The person's presses there act only once half a second passed
    /// ([`PERSON_ROOT_DELAY`](super::PERSON_ROOT_DELAY)) since it first showed, moved, asked for another
    /// answer, since its window took the focus, since what covered it was pressed, moved or went, or since a layer
    /// of its window, a tooltip aside, was dismissed or gave the focus back, so that a click or a key
    /// meant for something else answers nothing: nor does a press begun before then, however late it
    /// is let go, nor a key held, nor what a press dragged. A submenu that closes keeps the menus that
    /// led to it at work, not what lies beside them; and a layer that it holds, pressed or gone where
    /// it covered the element, has only the pointer on the element itself wait, not what the person
    /// does in its layers. A layer that an agent closes makes only what it covered wait, and what
    /// takes the focus back: an agent whose own list lies over the element can still keep it waiting,
    /// by opening and closing it, never answer it.
    /// A layer has no half second of its own: its buttons act as soon as it shows or is uncovered,
    /// where the element's own time passed. A program that opens one under the pointer by itself
    /// guards what it holds. A control that takes no action yet keeps what it shows; a field keeps
    /// what the person types there, which a later commit gives; a code typed in a color's picker that
    /// closes meanwhile is given up. The program's own calls set at any time what only the interface
    /// keeps, an open section, the share of two panels ([`Ui::set_open`], [`Ui::set_share`]): an
    /// agent's never do. `answer` names what is asked:
    /// the program gives another number whenever what a press would answer changes, or what the
    /// element holds moves inside it. One guarded element may hold another, which then counts its own
    /// half second alone.
    ///
    /// Unlike a root of the person's ([`RootSettings::person`](super::RootSettings::person)), it stands
    /// among the program's elements, below its dialogs and its menus, and its actions are the program's
    /// ([`Ui::take_actions`])
    /// (`docs/adr/0377-an-agent-proposes-a-step-shown-on-a-copy-of-the-world-kept-whole-by-the-person-alone.md`).
    #[must_use]
    pub fn guarded(mut self, answer: u64) -> Self {
        self.guard = Some(answer);
        self
    }

    /// The element, a button or an item of a menu, whose press runs `call`: the program reads
    /// [`ActionKind::Run`](crate::action::ActionKind::Run) in place of a press. It shows disabled
    /// while the program says that the action cannot run ([`Ui::set_unavailable`]). Where the action
    /// asks the person ([`Asks::Person`](crate::declaration::Asks)), it is guarded as
    /// [`Element::guarded`] says, in a program that serves agents (the feature `unstable-agents`):
    /// no agent presses it nor gives it the focus, for the person's next key to press, and the
    /// person's own press waits for its half second.
    /// An item that opens a submenu, and any other element, is pressed as without it.
    #[must_use]
    pub fn runs(mut self, call: Call) -> Self {
        self.runs = Some(Box::new(call));
        self
    }

    /// The element, on which what is dragged drops, as
    /// [`ActionKind::Dropped`](crate::action::ActionKind::Dropped) gives it
    /// (`docs/adr/0168-rearranging-the-hierarchy.md`).
    #[must_use]
    pub fn drop_target(mut self) -> Self {
        self.drop_target = true;
        self
    }

    /// The element, which opens and closes, open or not as its state says
    /// ([`ElementState::expanded`](super::ElementState::expanded)), as an item of a tree that
    /// holds others: screen readers say so of it (`docs/adr/0167-the-hierarchy.md`).
    #[must_use]
    pub fn expandable(mut self) -> Self {
        self.expandable = true;
        self
    }

    /// The element, named `name` for whoever reads the interface without seeing it: a container
    /// so named means something, a [`Role::Group`] unless it has another role ([`Ui::meaning`]).
    #[must_use]
    #[track_caller]
    pub fn named<M>(mut self, name: impl Given<String, M>) -> Self {
        match name.value() {
            Value::Still(name) => self.name = Some(name),
            Value::Follows(name) => self.follow(Followed::Name(name)),
            Value::Live(..) => unreachable!("a number"),
        }
        self
    }

    /// The element, with a tooltip of `text` (the field [`tooltip`](Self::tooltip)): the
    /// interface shows it in a layer below the element, which the pointer passes through, a
    /// container of the class `tooltip` holding a label.
    #[must_use]
    #[track_caller]
    pub fn tooltip<M>(mut self, text: impl Given<String, M>) -> Self {
        match text.value() {
            Value::Still(text) => self.tooltip = Some(Tooltip::new("", text)),
            Value::Follows(text) => self.follow(Followed::Tooltip(text)),
            Value::Live(..) => unreachable!("a number"),
        }
        self
    }

    /// The element, with a tooltip of a title and a text (the field [`tooltip`](Self::tooltip)),
    /// as a program gives one from the documentation of what a field edits
    /// (`docs/adr/0151-rich-widgets.md`): the title in a label of the class `tooltip-title`, above
    /// the text.
    #[must_use]
    pub fn help(mut self, title: impl Into<String>, text: impl Into<String>) -> Self {
        self.tooltip = Some(Tooltip::new(title, text));
        self
    }

    /// The element, a field of numbers, with `prefix` before its number, which the pointer drags:
    /// `X` for a vector's first component ([`Kind::NumberField`]). Nothing changes for another
    /// element.
    #[must_use]
    pub fn prefix(mut self, prefix: impl Into<String>) -> Self {
        if let Kind::NumberField { prefix: held, .. } = &mut self.kind {
            *held = prefix.into();
        }
        self
    }

    /// The element, a slider, mapping its values on a logarithmic scale ([`Kind::Slider`]).
    /// Nothing changes for another element.
    #[must_use]
    pub fn logarithmic(mut self) -> Self {
        if let Kind::Slider { logarithmic, .. } = &mut self.kind {
            *logarithmic = true;
        }
        self
    }

    /// The element, a slider, running from its most value to its least ([`Kind::Slider`]).
    /// Nothing changes for another element.
    #[must_use]
    pub fn reversed(mut self) -> Self {
        if let Kind::Slider { reversed, .. } = &mut self.kind {
            *reversed = true;
        }
        self
    }

    /// The element, a field of numbers, of the family of units `units` ([`Kind::NumberField`]).
    /// Nothing changes for another element.
    #[must_use]
    pub fn units(mut self, units: Units) -> Self {
        if let Kind::NumberField { units: held, .. } = &mut self.kind {
            *held = units;
        }
        self
    }

    /// The element, a field of numbers, holding a number that the program keeps in an `f32`
    /// ([`Kind::NumberField`]). Nothing changes for another element.
    #[must_use]
    pub fn single_precision(mut self) -> Self {
        if let Kind::NumberField {
            single_precision, ..
        } = &mut self.kind
        {
            *single_precision = true;
        }
        self
    }

    /// The element, a field, showing `text` while it holds nothing (the field
    /// [`placeholder`](Self::placeholder)).
    #[must_use]
    #[track_caller]
    pub fn placeholder<M>(mut self, text: impl Given<String, M>) -> Self {
        match text.value() {
            Value::Still(text) => self.placeholder = Some(text),
            Value::Follows(text) => self.follow(Followed::Placeholder(text)),
            Value::Live(..) => unreachable!("a number"),
        }
        self
    }
}

/// Puts `text` in what `kind` shows as its text.
fn put_text(kind: &mut Kind, text: String) {
    match kind {
        Kind::Label(held)
        | Kind::Button { label: held }
        | Kind::ToggleButton { label: held, .. }
        | Kind::MenuItem { label: held, .. }
        | Kind::TextField { text: held, .. }
        | Kind::Tab { title: held, .. }
        | Kind::Segment { title: held }
        | Kind::Section { title: held, .. }
        | Kind::FloatingPanel { title: held, .. } => *held = text,
        _ => {}
    }
}

/// Puts `number` in what `kind` holds as its number.
fn put_number(kind: &mut Kind, number: f64) {
    if let Kind::NumberField { value, .. } | Kind::Slider { value, .. } = kind {
        *value = number;
    }
}

/// Puts `on` in `kind`, checked, on or open.
fn put_on(kind: &mut Kind, on: bool) {
    if let Kind::ToggleButton { on: held, .. }
    | Kind::Section { open: held, .. }
    | Kind::FloatingPanel { open: held, .. } = kind
    {
        *held = on;
    }
}

/// Puts `place` in what `kind` holds as the place of the chosen one.
fn put_chosen(kind: &mut Kind, place: usize) {
    if let Kind::TabBar { chosen } | Kind::Segments { chosen } | Kind::Choice { chosen, .. } = kind
    {
        *chosen = place;
    }
}

/// Puts `given` in what `kind` holds as the share of its first panel.
fn put_share(kind: &mut Kind, given: f32) {
    if let Kind::Split { share, .. } | Kind::Splitter { share, .. } = kind {
        *share = given;
    }
}
