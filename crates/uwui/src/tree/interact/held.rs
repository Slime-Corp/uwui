//! What an element does with the pointer that it holds, from its press to its end: a control follows it, and
//! a [behaviour](crate::behaviour) is told of it.

use crate::action::{ActionKind, Origin, SurfaceInput};
use crate::behaviour::{Act, Event};
use crate::host::TargetId;
use crate::tree::{ElementId, Kind, Ui};

impl Ui {
    /// The pointer pressed `target` on `t`, at `at`. A slider's thumb comes under it, wherever it pressed the
    /// track; a part of a color's picker takes the color under it; a behaviour is told so.
    pub(super) fn press_on(&mut self, t: TargetId, target: ElementId, at: [f32; 2]) {
        self.slider_drag(target, at[0]);
        self.part_drag(target, at[0], at[1]);
        if self.lives(target) {
            self.interaction.of_mut(t).behaviour = Some((target, at));
            let at = self.in_box(target, at);
            self.behaviour_input(target, &Event::Pressed { at });
        }
    }

    /// The pointer that `held` holds on `t` moved to `at`.
    pub(super) fn drag_held(&mut self, t: TargetId, held: ElementId, at: [f32; 2]) {
        let [x, y] = at;
        match self.node(held).map(|node| &node.element.kind) {
            Some(Kind::TextField { .. } | Kind::NumberField { .. }) => self.field_drag(held, x, y),
            Some(Kind::Slider { .. }) => self.slider_drag(held, x),
            Some(Kind::ColorPart(_)) => self.part_drag(held, x, y),
            Some(Kind::Split { .. }) => self.split_drag(held, x, y),
            Some(Kind::Splitter { .. }) => self.splitter_drag(held, x, y),
            Some(Kind::Behaviour(_)) => self.behaviour_dragged(t, at),
            _ => {}
        }
    }

    /// Presses `id`, which has a behaviour: what it refuses is the program's.
    pub(super) fn press_behaviour(&mut self, id: ElementId) {
        match self.behaviour_act(id, &Act::Press) {
            Ok(()) => self.tell_press_taken(id),
            Err(_) => self.give_press(id),
        }
    }

    /// The pointer that a behaviour of `t` holds moved to `at`.
    fn behaviour_dragged(&mut self, t: TargetId, at: [f32; 2]) {
        self.settle_behaviours_press(t);
        if let Some((pressed, from)) = self.interaction.of(t).behaviour {
            let event = Event::Dragged {
                at: self.in_box(pressed, at),
                moved: [at[0] - from[0], at[1] - from[1]],
            };
            self.behaviour_input(pressed, &event);
        }
    }

    /// The pointer that `captured` held on `t` was let go, `over` it or not: its behaviour, if it was told
    /// of the press and of no end yet, is told so.
    pub(super) fn behaviour_released(&mut self, t: TargetId, captured: ElementId, over: bool) {
        if let Some((pressed, from)) = self.interaction.of(t).behaviour
            && pressed == captured
            && self.focusable(pressed)
            && self.may_change(pressed)
        {
            let input = self.interaction.of_mut(t);
            input.behaviour = None;
            // Where it was pressed, for a pointer that left without a word since.
            let at = input.pointer.unwrap_or(from);
            let at = self.in_box(pressed, at);
            self.behaviour_input(pressed, &Event::Released { at, over });
        }
    }

    /// Tells the behaviour that the pointer pressed on `t` that it lost it, where it did, and lets go of the
    /// pointer that it held: once each event is done, as a frame begins, and as a modal root or another window
    /// takes it. It comes of who had the element take no input any more, before this event or not, or else of
    /// who acts now.
    pub(in crate::tree) fn settle_behaviours_press(&mut self, t: TargetId) {
        let input = self.interaction.of(t);
        let Some((pressed, _)) = input.behaviour else {
            return;
        };
        let captured = input.captured == Some(pressed);
        let dragged = input.drag.is_some_and(|(_, _, started)| started);
        let refused = !self.focusable(pressed) || !self.takes_action(pressed, Origin::Person);
        if captured && !dragged && !refused && self.reached_by_focus(pressed) {
            return;
        }
        let input = self.interaction.of_mut(t);
        input.behaviour = None;
        if !dragged {
            input.captured = input.captured.filter(|&held| held != pressed);
            // Nor does it become a drag.
            input.drag = input.drag.filter(|&(source, ..)| source != pressed);
        }
        // What a guard makes wait again may be because of what went from over it, in another root.
        let guarded = self.focusable(pressed);
        let by = refused.then(|| {
            if guarded {
                self.changed_because_of_any(t)
            } else {
                self.changed_because_of(t, pressed)
            }
        });
        self.because_of(by, |ui| {
            ui.change_state(pressed, |state| state.pressed = false);
            ui.behaviour_input(pressed, &Event::PressLost);
        });
    }

    /// The focus of `t` leaves `focus`, whose root goes to another window: no window keeps the focus of what
    /// another shows, even where who moves it may not take it, an agent from what is guarded.
    fn focus_leaves(&mut self, t: TargetId, focus: ElementId) {
        if self.lives(focus) {
            self.interaction.of_mut(t).focus = None;
            self.change_state(focus, |state| {
                state.focused = false;
                state.focus_visible = false;
            });
            self.tell_focus_lost(t, focus);
        } else {
            // What a field commits is the person's, and what the program does of it comes of who moves it, and
            // of an agent that changed it before, as in `settle_focus`.
            let (before, now) = (self.interaction.actions.len(), self.lives.graph.acts_now());
            let agents = self.frame_record(t).focus_agents;
            let by = agents.map_or(now, |by| by.least(now));
            self.as_given_by(Origin::Person, |ui| ui.focus_on(t, None));
            self.come_of(before, by);
        }
    }

    /// Tells the behaviour of `id`, if it has one, that the focus of `t` left it: because of who had it hold no
    /// focus any more, before this or not, or else of who acts now.
    pub(super) fn tell_focus_lost(&mut self, t: TargetId, id: ElementId) {
        if self.lives(id) {
            let by = (!self.focusable(id)).then(|| self.changed_because_of(t, id));
            self.because_of(by, |ui| ui.behaviour_input(id, &Event::FocusLost));
        }
    }

    /// `going`, a root and the layers that stand over what it holds, leave the target `from`
    /// for another: what `from`'s input held in them lets go, as if that input had left them. A
    /// held control commits, a surface is told its buttons were let go, a field that held the
    /// focus commits and its input ends, and the hover and the rest leave them.
    pub(super) fn leave_target(&mut self, from: TargetId, going: &[ElementId]) {
        let inside =
            |ui: &Self, id: ElementId| ui.root_of(id).is_some_and(|root| going.contains(&root));
        let input = self.interaction.of(from);
        let (captured, drag, bar, panel, surface, hovered, focus, tooltip) = (
            input.captured,
            input.drag,
            input.bar,
            input.panel,
            input.surface.clone(),
            input.hovered,
            input.focus,
            input.tooltip,
        );
        let rest = self.resting_on(from);
        if let Some(captured) = captured.filter(|&id| inside(self, id)) {
            self.interaction.of_mut(from).captured = None;
            self.change_state(captured, |state| state.pressed = false);
            self.field_press_lost(captured);
            if let Some(value) = self.slider_value(captured) {
                self.set_slider(captured, value, true);
            }
            let _ = self.part_release(captured) || self.splitter_release(captured);
        }
        if drag.is_some_and(|(id, _, _)| inside(self, id)) {
            self.interaction.of_mut(from).drag = None;
        }
        self.settle_behaviours_press(from);
        if bar.is_some_and(|held| inside(self, held.element)) {
            self.interaction.of_mut(from).bar = None;
        }
        if let Some(grab) = panel.filter(|grab| going.contains(&grab.root)) {
            self.interaction.of_mut(from).panel = None;
            self.panel_placed(grab);
        }
        if let Some((element, buttons)) = surface.filter(|(id, _)| inside(self, *id)) {
            let at = self.interaction.of(from).surface_at;
            self.interaction.of_mut(from).surface = None;
            for button in buttons {
                self.queue(
                    Some(element),
                    ActionKind::Surface(SurfaceInput::Released { button, at }),
                );
            }
        }
        if let Some(hovered) = hovered.filter(|&id| inside(self, id)) {
            self.interaction.of_mut(from).hovered = None;
            self.change_state(hovered, |state| state.hovered = false);
        }
        if let Some(focus) = focus.filter(|&id| inside(self, id)) {
            self.focus_leaves(from, focus);
        }
        if tooltip.is_some_and(|tip| going.contains(&tip)) {
            self.hide_tooltip(from);
        }
        if rest.is_some_and(|id| inside(self, id)) {
            self.interaction.of_mut(from).rest = crate::tree::tooltip::Rest::default();
        }
    }
}
