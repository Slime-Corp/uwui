//! The stand-in host as a case drives it.

use std::collections::{BTreeMap, VecDeque};
use std::fmt;
use std::mem;
use std::time::Duration;

use uwui_types::time::Instant;

use super::calls::Todo;
use super::interface::Interface;
use super::{Clock, FAILURE, Gpu, GuestState, OWN_PERIOD, Runner, StandInHost};
use crate::cases::{Choice, Counts, HostInCase, NotOpened, Screen, Setup, Shown, Verdict, Way};
use crate::device::GpuHalf;
use crate::door::Refusal;
use crate::guest::{Guest, Target, TargetId};

impl<G: Guest + 'static> HostInCase<G> for StandInHost<G> {
    fn new(setup: Setup, make: impl FnOnce() -> G + Send + 'static) -> Self {
        let clock = Clock::new(setup.real_clock);
        Self {
            gpu: Gpu::new(clock.clone()),
            clock,
            setup,
            guest: GuestState::ToMake(Box::new(make)),
            todo: VecDeque::new(),
            busy: None,
            lending: None,
            device_lost: false,
            lost_images: Vec::new(),
            interfaces: BTreeMap::new(),
            closing: BTreeMap::new(),
            questions: BTreeMap::new(),
            hangs: BTreeMap::new(),
            last_target: 0,
            given_up: None,
            draws_itself: None,
            counts: Counts::default(),
        }
    }

    fn now(&self) -> Instant {
        self.clock.now()
    }

    fn run(&mut self, span: Duration) {
        let end = self.clock.now() + span;
        loop {
            self.work();
            let now = self.clock.now();
            let due = self.next_due(now).filter(|at| *at <= end);
            let until = due.unwrap_or(end);
            if until > now && !self.wait_until(now, until) {
                continue;
            }
            let Some(due) = due else {
                self.work();
                return;
            };
            self.counts.wakes += 1;
            // The machine's clock is always a little past what was due.
            let now = if self.clock.is_real() {
                due
            } else {
                self.clock.now()
            };
            self.do_due(now);
        }
    }

    fn sleep(&mut self, span: Duration) {
        self.clock.advance(span);
    }

    fn set_limit(&mut self, limit: Duration) {
        self.setup.limit = limit;
    }

    fn open(
        &mut self,
        screen: Screen,
        open: impl FnOnce(&mut G, Target) + Send + 'static,
    ) -> Result<Target, NotOpened> {
        G::needs()
            .check(&self.setup.offered)
            .map_err(NotOpened::Lacking)?;
        if self.given_up.is_some() {
            return Err(NotOpened::GivenUp);
        }
        self.guest = match mem::replace(&mut self.guest, GuestState::Ended) {
            GuestState::ToMake(make) => GuestState::Made(match self.setup.way {
                Way::Inline => Runner::inline(make),
                Way::OnATask => Runner::task(make),
            }),
            made => made,
        };
        self.last_target += 1;
        let target = Target {
            id: TargetId(self.last_target),
            gpu: GpuHalf::FIRST,
        };
        self.interfaces
            .insert(target.id, Interface::new(target, screen, self.setup.budget));
        self.todo.push_back(Todo::Lend);
        self.todo.push_back(Todo::Open(
            target,
            Box::new(move |guest| open(guest, target)),
        ));
        self.work();
        Ok(target)
    }

    fn tell(&mut self, target: Target, call: impl FnOnce(&mut G) + Send + 'static) {
        self.todo.push_back(Todo::Tell(target, Box::new(call)));
        self.work();
    }

    fn change_screen(&mut self, target: Target, screen: Screen) {
        if let Some(interface) = self.interfaces.get_mut(&target.id) {
            interface.stale |= interface.screen.size != screen.size;
            interface.stale |= interface.screen.scale.to_bits() != screen.scale.to_bits();
            interface.screen = screen;
        }
    }

    fn close(&mut self, target: Target) {
        self.start_closing(target);
        self.work();
    }

    fn end(&mut self) {
        for target in self
            .interfaces
            .values()
            .map(|open| open.target)
            .collect::<Vec<_>>()
        {
            self.start_closing(target);
        }
        self.todo.push_back(Todo::Release);
        self.work();
        for _ in 0..10_000 {
            if self.is_idle() {
                break;
            }
            self.run(OWN_PERIOD);
        }
        assert!(
            self.is_idle(),
            "the guest still works, or its calls do not end"
        );
        if let GuestState::Made(runner) = mem::replace(&mut self.guest, GuestState::Ended) {
            runner.end();
        }
    }

    fn shown(&self, target: Target) -> Option<Shown> {
        let showing = self.interfaces.get(&target.id)?.showing.as_ref()?;
        Some(showing.shown)
    }

    fn is_open(&self, target: Target) -> bool {
        self.interfaces.contains_key(&target.id)
    }

    fn counts(&self) -> Counts {
        Counts {
            submissions: self.gpu.taken(),
            images: self.gpu.images(),
            ..self.counts
        }
    }

    fn measured(&self, target: Target) -> Option<Duration> {
        self.interfaces.get(&target.id)?.measured
    }

    fn draw_itself(&mut self, draws: bool) {
        self.draws_itself = draws.then(|| self.clock.now());
    }

    fn work_itself(&mut self, takes: Duration) {
        self.gpu.own_work(takes);
    }

    fn gpu_takes(&mut self, takes: Duration) {
        self.gpu.takes(takes);
    }

    fn hold_gpu(&mut self, held: bool) {
        self.gpu.hold(held);
    }

    fn hang_gpu(&mut self, target: Target, devices: u32) {
        self.hangs.insert(target.id, devices);
    }

    fn refuse_submissions(&mut self, refusal: Refusal, times: u32) {
        self.gpu.refuse(refusal, times);
    }

    fn lose_device(&mut self) {
        let cause = self.gpu_works_for();
        self.lose();
        if self.lending.is_some() && self.given_up.is_none() {
            self.lend_again();
        }
        if let Some(target) = cause {
            self.blame(target, FAILURE);
        }
        self.refuse_failed(|_| true);
        self.work();
    }

    fn ask(&mut self, target: Target) {
        if self.is_open(target) {
            self.questions.insert(target.id, Verdict::Open);
        }
    }

    fn verdict(&self, target: Target) -> Option<Verdict> {
        self.questions.get(&target.id).copied()
    }

    fn press(
        &mut self,
        target: Target,
        began: Instant,
        choose: impl FnOnce(&mut G) -> Choice + Send + 'static,
    ) {
        self.todo
            .push_back(Todo::Press(target, began, Box::new(choose)));
        self.work();
    }

    fn refuse(&mut self, target: Target) {
        self.answer(target, Verdict::Refused);
    }

    fn asker_ends(&mut self, target: Target) {
        self.answer(target, Verdict::Refused);
    }

    fn lock(&mut self) {
        self.refuse_all();
    }
}

impl<G: Guest + 'static> fmt::Debug for StandInHost<G> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StandInHost")
            .field("interfaces", &self.interfaces)
            .field("counts", &self.counts)
            .finish_non_exhaustive()
    }
}
