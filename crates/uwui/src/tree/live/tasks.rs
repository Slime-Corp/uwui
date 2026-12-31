//! The interface's tasks and clocks as its host drives them: a wake that runs them without a frame, the
//! frames that they wait for, and what the host gives of the time.

use std::rc::Rc;
use std::task::Waker;

use super::super::clock::Clock;
use super::Settling;
use crate::host::TargetId;
use crate::time::{Instant, TimeOfDay};
use crate::tree::{ElementId, Ui};

impl Ui {
    /// Gives the interface the host's clock, which it reads as its tasks run: how long they take, which
    /// bounds them to a share of a frame, and the time present, [`now`](crate::clock::now). It must be the
    /// clock of every other time that the host gives. Without one, as in a test whose time stands still, the
    /// present time is the latest that the host gave, and a task takes 16,384 messages at most in one turn.
    pub fn set_clock(&mut self, clock: impl Fn() -> Instant + 'static) {
        self.lives.graph.tasks.set_clock(Rc::new(clock));
    }

    /// Gives the interface what reads the time of day from the system, for the clocks on screen
    /// ([`time_of_day`](crate::clock::time_of_day)): called as something first reads it, then as each second
    /// or minute that something follows starts.
    pub fn set_time_of_day(&mut self, read: impl Fn() -> TimeOfDay + 'static) {
        self.lives.graph.tasks.civil.set_read(Rc::new(read));
    }

    /// The time on the host's clock at which the interface asks for a step without a frame: the first that a
    /// task waits for, or the next turn of tasks that have more to do. The host then gives the time
    /// ([`Ui::set_now`]) and has the interface settle ([`Ui::settle`]), in a window that no one sees too; a
    /// frame follows only where the interface then asks for one ([`Ui::needs_frame`]). None while nothing
    /// waits. What waits only to change the drawing is [`Ui::next_frame_due`]'s.
    pub fn next_wake(&self) -> Option<Instant> {
        self.lives.graph.tasks.next_wake()
    }

    /// Whether the program called its own waker ([`Ui::waker`]) since the host last asked. A host that lets
    /// a wake draw in a window that no one sees asks this first: the wakes of the interface's tasks and of
    /// its live values never do.
    pub fn take_woken_by_the_program(&mut self) -> bool {
        self.lives.graph.tasks.woken.take_by_the_program()
    }

    /// When the window that shows `id` shows its frame: the one under way, or the last, and no earlier than
    /// now. For what a handler starts in step with what moves; a task that runs at each frame is given it
    /// by [`next_frame`](crate::tasks::next_frame).
    pub fn shown_at(&self, id: ElementId) -> Instant {
        let target = self.target_of(id).unwrap_or(TargetId::MAIN);
        self.frame_time(target).max(self.now)
    }

    pub(crate) fn set_host_waker(&mut self, waker: Waker) {
        self.lives.graph.tasks.woken.set_host(waker);
    }

    /// Whether what belongs to `place` shows on `target`; what belongs to none, on the first.
    fn is_on(&self, place: Option<ElementId>, target: TargetId) -> bool {
        place.map_or(Some(TargetId::MAIN), |id| self.target_of(id)) == Some(target)
    }

    /// Whether a task waits for a frame of `target`, or a live value shown there changed.
    pub(crate) fn tasks_need_frame(&self, target: TargetId) -> bool {
        let tasks = &self.lives.graph.tasks;
        tasks.awaits_frame(|place| self.is_on(place, target)) || self.live_values_changed(target)
    }

    /// When a clock on `target` shows another time.
    pub(crate) fn time_of_day_due(&self, target: TargetId) -> Option<Instant> {
        let graph = &self.lives.graph;
        let on = |place| self.is_on(place, target);
        let dues = graph.tasks.civil.dues();
        dues.filter(|&(source, _)| graph.is_followed(source, &on))
            .map(|(_, due)| due)
            .min()
    }

    /// Settles for a frame of `target`: the tasks that wait for it run, and the live values that it shows are
    /// read.
    pub(crate) fn settle_for_frame(&mut self, target: TargetId) {
        if self.interaction.is_removed(target) {
            return self.settle();
        }
        let graph = Rc::clone(&self.lives.graph);
        let last = self.frame_record(target).round;
        let settling = Settling(&graph);
        // Already: the step that the tasks woken below would ask for is this one.
        graph.tasks.woken.settles();
        graph.tasks.begin_for_frame(last);
        let shows = self.frame_time(target);
        let awaited = graph
            .tasks
            .frame_starts(shows, |place| self.is_on(place, target));
        graph.poll_again(&awaited);
        // `settle` has one of its own from here on.
        std::mem::forget(settling);
        self.settle();
        self.frame_record(target).round = graph.tasks.round();
        self.read_live_values(target);
    }

    /// The interface starts to settle.
    pub(super) fn start_settling(&mut self) {
        let graph = &self.lives.graph;
        graph.tasks.settle();
        graph.tasks.civil.settle(graph, graph.tasks.now());
    }

    /// Polls the tasks that wait for it, once in a round each; whether any was.
    pub(super) fn run_tasks(&mut self) -> bool {
        let graph = Rc::clone(&self.lives.graph);
        let mut ran = false;
        while let Some((task, place)) = graph.next_task() {
            if graph.turns_for_task(task) {
                self.run_closures(&graph);
            }
            let clock = place.map_or(Clock::Host, |place| self.root_clock_of(place));
            let root = match clock {
                Clock::Host => None,
                Clock::Root(root) => Some(root),
            };
            graph.poll_task(task, root);
            ran = true;
        }
        ran
    }
}
