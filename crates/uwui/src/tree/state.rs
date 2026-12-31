//! The state of an element that its builder does not give.

/// The state of an element that its builder does not give: whether the pointer is over it, it is
/// pressed, disabled or holds the focus. The interface's input sets whether it is hovered, pressed
/// and focused, the action that it runs whether it is unavailable, and the program whether it is
/// disabled ([`Ui::set_state`](super::Ui::set_state)); rules select elements by it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct ElementState {
    /// The pointer is over it.
    pub hovered: bool,
    /// It is pressed.
    pub pressed: bool,
    /// The program disabled it: it takes no input ([`ElementState::shows_disabled`]).
    pub disabled: bool,
    /// The action that it runs cannot run now ([`Ui::set_unavailable`](super::Ui::set_unavailable)): it takes no input either.
    /// The interface sets it.
    pub unavailable: bool,
    /// It is a control of a prompt of the person's that just showed, which answers nothing for
    /// [half a second](super::PERSON_ROOT_DELAY). The interface sets it.
    pub waits: bool,
    /// It holds the focus: the keys reach it first. The interface sets it ([`Ui::set_focus`](super::Ui::set_focus)).
    pub focused: bool,
    /// It holds a focus that shows: one that the keyboard, an agent or the program gave, not a
    /// press of the pointer (`docs/adr/0149-the-looks-foundations.md`). The interface sets it.
    pub focus_visible: bool,
    /// It is checked: a check box, as the program gave it or the user toggled it.
    pub checked: bool,
    /// It is open: a section, as the program gave it or the user opened it.
    pub expanded: bool,
    /// It is the chosen tab of its bar.
    pub selected: bool,
    /// Those that its kind has of its own and that hold ([`KindSpec::states`]), a bit for each: its widget says
    /// which.
    ///
    /// [`KindSpec::states`]: crate::behaviour::KindSpec::states
    pub(crate) own: u32,
}

impl ElementState {
    /// Whether it takes no input, and shows so: the program disabled it, the action that it runs
    /// cannot run now, or its prompt just showed.
    pub fn shows_disabled(&self) -> bool {
        self.disabled || self.unavailable || self.waits
    }

    /// The state, the pointer over the element or not.
    #[must_use]
    pub fn hovered(mut self, hovered: bool) -> Self {
        self.hovered = hovered;
        self
    }

    /// The state, the element pressed or not.
    #[must_use]
    pub fn pressed(mut self, pressed: bool) -> Self {
        self.pressed = pressed;
        self
    }

    /// The state, the element disabled by the program or not.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// The state, the element checked or not.
    #[must_use]
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    /// The state, the element open or not.
    #[must_use]
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded;
        self
    }

    /// The state, the element the chosen tab of its bar or not.
    #[must_use]
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }
}
