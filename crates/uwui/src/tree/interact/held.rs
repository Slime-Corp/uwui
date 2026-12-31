//! What an element does with the pointer that it holds, from its press to its end: a control follows it, and
//! a [behaviour](crate::behaviour) is told of it.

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

    /// Tells the behaviour that the pointer pressed on `t` that it lost it, where it did: whatever took the
    /// pointer from it, a drag, a press given up, a window closed, the wait for the person, is found here,
    /// once each event is done and as a frame begins.
    pub(in crate::tree) fn settle_behaviours_press(&mut self, t: TargetId) {
        let input = self.interaction.of(t);
        let Some((pressed, _)) = input.behaviour else {
            return;
        };
        let dragged = input.drag.is_some_and(|(_, _, started)| started);
        if input.captured != Some(pressed)
            || dragged
            || !self.focusable(pressed)
            || !self.may_change(pressed)
        {
            self.interaction.of_mut(t).behaviour = None;
            self.behaviour_input(pressed, &Event::PressLost);
        }
    }

    /// The same as a frame of `t` begins, because of the agent that changed something there, or else for the
    /// program.
    pub(super) fn settle_behaviours_press_in_a_frame(&mut self, t: TargetId) {
        if let Some((pressed, _)) = self.interaction.of(t).behaviour {
            let by = self.changed_because_of(t, pressed);
            self.as_caused_by(by, |ui| ui.settle_behaviours_press(t));
        }
    }
}
