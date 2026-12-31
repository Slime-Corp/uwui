//! Programs drawn at random, against a model that follows the agent's hand by the values themselves.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use uwui::action::Origin;
use uwui::signals::{Memo, Signal, cause, effect};
use uwui::tasks::{sleep, spawn};

use super::{AGENT, App, PERSON, PROGRAM};

/// A value that says itself whether an agent had a hand in it, and in which step it was written.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Held {
    number: u64,
    agents: bool,
    step: u32,
}

/// Numbers that look random.
#[derive(Clone)]
struct Random(Rc<Cell<u64>>);

impl Random {
    fn below(&self, most: u64) -> u64 {
        let seed = self.0.get().wrapping_mul(6364136223846793005);
        self.0.set(seed.wrapping_add(1442695040888963407));
        (self.0.get() >> 33) % most
    }

    fn origin(&self) -> Origin {
        [PERSON, PROGRAM, AGENT][self.below(3) as usize]
    }
}

/// What the model knows beside the values.
#[derive(Clone)]
struct Model {
    random: Random,
    /// The step under way: what is written between two frames, and what follows it.
    step: Rc<Cell<u32>>,
    /// Whether an agent wrote or made anything in it.
    agent_acted: Rc<Cell<bool>>,
    tasks_ran: Rc<Cell<bool>>,
    /// Whether the person did anything in it themselves.
    person_acted: Rc<Cell<bool>>,
    /// The step in which began the last of the person's tasks that wrote in it.
    persons_task_began: Rc<Cell<u32>>,
    /// Whether anything of the person's that an agent made, or that read an agent's value, wrote in it: theirs,
    /// but the agent's for what answers the program too.
    asked_on_agents: Rc<Cell<bool>>,
}

impl Model {
    /// What ran under `cause` read `read`: checks the cause, and gives the value that it writes. `met` says
    /// that an agent's hand was known already.
    fn ran(&self, name: &str, cause: Origin, met: bool, read: &[Held]) -> Held {
        let step = self.step.get();
        // What waits answers all that was written since anything last ran, which tasks do in turn; an act,
        // itself alone.
        self.tasks_ran
            .set(self.tasks_ran.get() || name.ends_with("task"));
        let waited = name == "an effect" && !self.tasks_ran.get();
        let now = waited && read.iter().any(|held| held.agents && held.step == step);
        let before = read.iter().any(|held| held.agents);
        // What the person asks on an agent's older value is theirs, by a task too, which goes on as no less.
        let asked = cause == PERSON || name == "a person's task";
        // But where their tasks alone wrote, what an agent wrote since the last of them began is not.
        let later = |held: &Held| held.agents && held.step > self.persons_task_began.get();
        let since = name == "an effect" && !self.person_acted.get() && read.iter().any(later);
        let must = met || now || since || (before && !asked);
        assert!(
            cause.is_agent() || !must,
            "{name} ran as {cause:?} in step {step}, met {met}, on {read:?}"
        );
        assert!(
            !cause.is_agent()
                || met
                || before
                || self.agent_acted.get()
                || (name == "an effect" && self.asked_on_agents.get()),
            "{name} ran as {cause:?} in step {step} though no agent had a hand in it: {read:?}"
        );
        if cause.is_agent() {
            self.agent_acted.set(true);
        }
        if before && cause == PERSON {
            self.asked_on_agents.set(true);
        }
        Held {
            number: read.iter().map(|held| held.number).sum::<u64>() % 1000 + 1,
            agents: cause.is_agent(),
            step,
        }
    }

    /// Two of `among`, drawn now.
    fn two<T: Copy>(&self, among: &[T]) -> [T; 2] {
        [(); 2].map(|()| among[self.random.below(among.len() as u64) as usize])
    }
}

/// A source that something reads.
#[derive(Clone, Copy)]
enum Source {
    Signal(Signal<Held>),
    Memo(Memo<Held>),
}

impl Source {
    fn get(self) -> Held {
        match self {
            Self::Signal(signal) => signal.get(),
            Self::Memo(memo) => memo.get(),
        }
    }
}

/// An effect that reads two of `sources`, which one it reads second told by the first, and writes `to`.
fn copies(model: &Model, sources: &[Source], to: Signal<Held>, made_by_agent: bool) {
    let [first, second] = model.two(sources);
    let third = model.two(sources)[0];
    let model = model.clone();
    effect(move |_| {
        let one = first.get();
        let other = if one.number % 2 == 0 { second } else { third };
        let read = [one, other.get()];
        let met = made_by_agent && cause() != PERSON;
        if made_by_agent {
            model.asked_on_agents.set(true);
        }
        let written = model.ran("an effect", cause(), met, &read);
        to.set(written);
    });
}

/// A task that reads two of `sources` again and again, and writes `to`, and stays an agent's once it met one.
/// It starts others at times, which go on with what it does since the step `began`, and with whether it has
/// `seen` an agent's value.
fn follows(model: &Model, all: &Rc<[Source]>, to: Signal<Held>, began: u32, mut seen: bool) {
    let (sources, all) = (model.two(all), Rc::clone(all));
    let (model, mut met) = (model.clone(), cause().is_agent());
    let name = if cause() == PERSON {
        "a person's task"
    } else {
        "a task"
    };
    spawn(async move {
        for _ in 0..4 {
            sleep(Duration::from_millis(1 + model.random.below(40))).await;
            let read = sources.map(Source::get);
            // One of the person's lets what an agent wrote before it began be: the program's does not.
            met |= read.iter().any(|held| held.agents && held.step > began);
            // But once it goes on as the program's, all that it read counts.
            seen |= read.iter().any(|held| held.agents);
            met |= seen && cause() != PERSON;
            if cause() == PERSON {
                let last = model.persons_task_began.get().max(began);
                model.persons_task_began.set(last);
                model
                    .asked_on_agents
                    .set(model.asked_on_agents.get() || seen);
            }
            to.set(model.ran(name, cause(), met, &read));
            met |= cause().is_agent();
            if model.random.below(6) == 0 {
                follows(&model, &all, to, began, seen);
            }
        }
    });
}

#[test]
fn programs_drawn_at_random_never_take_an_agent_s_hand_for_another_s() {
    for seed in 0..600 {
        let model = Model {
            random: Random(Rc::new(Cell::new(seed))),
            step: Rc::default(),
            agent_acted: Rc::default(),
            tasks_ran: Rc::default(),
            person_acted: Rc::default(),
            persons_task_began: Rc::default(),
            asked_on_agents: Rc::default(),
        };
        let mut app = App::new(|_| {});
        let signals = [(); 4].map(|()| app.signal(Held::default()));
        // What the effects write, no effect reads: they end.
        let copies_of = [(); 3].map(|()| app.signal(Held::default()));
        let mut sources: Vec<Source> = signals.map(Source::Signal).into();
        app.ui.in_scope(|| {
            for _ in 0..2 {
                let [one, other] = model.two(&sources);
                let memo = Memo::new(move || {
                    let read = [one.get(), other.get()];
                    let by_agent = read.iter().filter(|held| held.agents);
                    Held {
                        number: read[0].number + read[1].number,
                        agents: read.iter().any(|held| held.agents),
                        // When an agent last had a hand in it.
                        step: by_agent.map(|held| held.step).max().unwrap_or(0),
                    }
                });
                sources.push(Source::Memo(memo));
            }
            for to in copies_of {
                copies(&model, &sources, to, false);
            }
        });
        let everything: Rc<[Source]> = (sources.iter().copied())
            .chain(copies_of.map(Source::Signal))
            .collect();
        for _ in 0..30 {
            app.after(Duration::from_millis(model.random.below(30)));
            model.step.set(model.step.get() + 1);
            model.agent_acted.set(false);
            model.tasks_ran.set(false);
            model.person_acted.set(false);
            model.persons_task_began.set(0);
            model.asked_on_agents.set(false);
            for _ in 0..=model.random.below(3) {
                let by = model.random.origin();
                model
                    .agent_acted
                    .set(model.agent_acted.get() || by.is_agent());
                model
                    .person_acted
                    .set(model.person_acted.get() || by == PERSON);
                let [to, copy] = [model.two(&signals)[0], model.two(&copies_of)[0]];
                app.ui.as_origin(by, |ui| {
                    ui.in_scope(|| match model.random.below(5) {
                        0 => copies(&model, &sources, copy, by.is_agent()),
                        1 => follows(&model, &everything, to, model.step.get(), false),
                        2 => {
                            let read = model.two(&everything).map(Source::get);
                            to.set(model.ran("a call", cause(), by.is_agent(), &read));
                        }
                        _ => {
                            let number = model.random.below(9);
                            let step = model.step.get();
                            to.set(Held {
                                number,
                                agents: by.is_agent(),
                                step,
                            });
                        }
                    });
                });
            }
        }
    }
}
