//! A widget that writes a signal in one of its calls: what that opens is whose act the call answers.

use uwui::behaviour::{
    Act, ActCx, Behaviour, DrawCx, Event, GivenCx, Handled, InputCx, KindSpec, LaidCx, Lent,
    MeaningCx, MountCx, Refused,
};

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum In {
    Mount,
    Given,
    LaidOut,
    Input,
    FocusLost,
    Act,
    Task,
    Timer,
    Unmount,
}

/// A widget that opens the dialog in its call `within`.
#[derive(Clone, Debug, PartialEq)]
struct Tells {
    open: Signal<bool>,
    within: In,
    given: u32,
}

/// What a widget keeps: the last description's number, and whether it was pressed.
struct Kept {
    given: u32,
    pressed: bool,
}

static TELLS: KindSpec = KindSpec::new("ways.tells").focus().press();

impl Tells {
    fn tell(&self, within: In) {
        if self.within == within {
            self.open.set(true);
        }
    }
}

impl Behaviour for Tells {
    type State = Kept;
    const KIND: &'static KindSpec = &TELLS;

    fn mount(&self, _: &mut MountCx<'_>) -> Kept {
        self.tell(In::Mount);
        Kept {
            given: self.given,
            pressed: false,
        }
    }

    fn given(&self, kept: &mut Lent<'_, Kept>, _: &mut GivenCx<'_>) {
        if kept.given != self.given {
            kept.given = self.given;
            self.tell(In::Given);
        }
    }

    fn laid_out(&self, kept: &mut Lent<'_, Kept>, _: &mut LaidCx<'_>) {
        if kept.pressed {
            self.tell(In::LaidOut);
        }
    }

    fn draw(&self, _: &Kept, _: &mut DrawCx<'_>) {}

    fn meaning(&self, _: &Kept, _: &mut MeaningCx<'_>) {}

    fn input(&self, _: &mut Lent<'_, Kept>, event: &Event<'_>, _: &mut InputCx<'_>) -> Handled {
        match event {
            Event::FocusLost => self.tell(In::FocusLost),
            Event::Key(_) => self.tell(In::Input),
            _ => {}
        }
        Handled::No
    }

    fn act(
        &self,
        kept: &mut Lent<'_, Kept>,
        _: &Act<'_>,
        _: &mut ActCx<'_>,
    ) -> Result<(), Refused> {
        kept.pressed = true;
        self.tell(In::Act);
        let open = self.open;
        match self.within {
            In::Task => spawn(async move { open.set(true) }),
            In::Timer => spawn(async move {
                sleep(Duration::from_millis(50)).await;
                open.set(true);
            }),
            _ => {}
        }
        Ok(())
    }

    fn unmount(&self, _: &mut Lent<'_, Kept>, _: &mut ActCx<'_>) {
        self.tell(In::Unmount);
    }
}

fn tells(open: Signal<bool>, within: In, given: u32) -> Element {
    let tells = Tells {
        open,
        within,
        given,
    };
    Element::behaviour(tells, |values| values).style(sized)
}

/// What `by` has the widget tell from its call `within`, and what the person's next key finds.
fn told_from(by: Origin, within: In) -> (bool, usize) {
    let (mut app, open) = with_dialog();
    let slot = app.id("main");
    let mut built = 0;
    let mut give = |app: &mut App, by, given: Option<u32>| {
        built += 1;
        app.ui.as_origin(by, |ui| {
            ui.build(slot, built, |children| {
                children.add("other", button("Other"), |_| {});
                if let Some(given) = given {
                    children.add("tells", tells(open, within, given), |_| {});
                }
            });
        });
    };
    if within != In::Mount {
        give(&mut app, PERSON, Some(1));
        app.after(FRAME);
    }
    match within {
        In::Mount => give(&mut app, by, Some(1)),
        In::Given => give(&mut app, by, Some(2)),
        In::Unmount => give(&mut app, by, None),
        In::FocusLost => {
            let (it, other) = (app.id("main/tells"), app.id("main/other"));
            app.ui.set_focus(Some(it));
            app.after(FRAME);
            app.ui.as_origin(by, |ui| ui.set_focus(Some(other)));
        }
        In::Input => {
            // No agent has a key: one is the person's, whatever an agent did just before.
            let it = app.id("main/tells");
            app.ui.as_origin(by, |ui| ui.set_focus(Some(it)));
            typed(&mut app.ui, "a");
        }
        In::LaidOut | In::Act | In::Task | In::Timer => app.press(by, "main/tells"),
    }
    for _ in 0..3 {
        app.after(Duration::from_millis(60));
    }
    app.next_key()
}

#[test]
fn a_signal_written_in_each_call_of_a_widget_is_whose_act_it_answers() {
    for within in [
        In::Mount,
        In::Given,
        In::LaidOut,
        In::FocusLost,
        In::Act,
        In::Task,
        In::Timer,
        In::Unmount,
    ] {
        assert_eq!(
            told_from(PERSON, within),
            THEIRS,
            "in {within:?}, the person's"
        );
        assert_eq!(
            told_from(AGENT, within),
            NOTHING,
            "in {within:?}, an agent's"
        );
    }
    for by in [PERSON, AGENT] {
        assert_eq!(told_from(by, In::Input), THEIRS, "the person's key");
    }
}

/// The same `mount`, in a build of an effect that an agent's write woke.
#[test]
fn a_widget_made_by_an_effect_that_an_agent_woke_writes_in_its_name() {
    let (mut app, open) = with_dialog();
    let (main, asked) = (app.id("main"), app.signal(false));
    let built = Cell::new(0);
    app.ui.in_scope(|| {
        effect(move |ui| {
            built.set(built.get() + 1);
            let asked = asked.get();
            ui.build(main, built.get(), |children| {
                if asked {
                    children.add("tells", tells(open, In::Mount, 1), |_| {});
                }
            });
        });
    });
    app.after(FRAME);
    app.caused_by(AGENT, || asked.set(true));
    for _ in 0..3 {
        app.after(FRAME);
    }
    assert_eq!(app.next_key(), NOTHING);
}

/// The same `unmount`, as a layer that holds the widget goes.
#[test]
fn a_widget_that_goes_with_the_layer_that_an_agent_closes_writes_in_its_name() {
    for (by, expected) in [(PERSON, THEIRS), (AGENT, NOTHING)] {
        let (mut app, open) = with_dialog();
        let main = app.id("main");
        let place = Place::Beside {
            element: main,
            side: Side::Below,
            along: Along::Start,
        };
        let layer = app.ui.open_layer("sheet", Layer::new(place), |s| s);
        app.ui.view(layer, |children| {
            children.add("tells", tells(open, In::Unmount, 1), |_| {});
        });
        app.after(FRAME);
        app.ui.as_origin(by, |ui| ui.remove(layer));
        app.after(FRAME);
        app.after(FRAME);
        assert_eq!(app.next_key(), expected, "{by:?}");
    }
}
