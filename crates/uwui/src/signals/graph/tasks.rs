//! The tasks of a graph: each a node, which what started it owns, so that it goes with it.

use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::Arc;
use std::task::{Context, Waker};

use super::cause::Cause;
use super::nodes::{Kind, Node, node, node_mut};
use super::within::Within;
use super::{At, Graph, Handle, Id, Reader, Work};
use crate::tasks::woken::TaskWaker;
use crate::tree::ElementId;

type TaskFuture = Pin<Box<dyn Future<Output = ()>>>;

pub(super) struct Task {
    /// Out of its place while it is polled.
    future: Option<TaskFuture>,
    /// Made once, so that a poll allocates nothing; none until the task has its id.
    waker: Option<(Arc<TaskWaker>, Waker)>,
    /// What started it, whose what it makes is too.
    owner: Id,
    place: Option<ElementId>,
    /// The round that last polled it.
    polled: u32,
    /// The least trusted of the cause that started it and of those that it met since: what follows an
    /// `await` is the work of who caused what precedes it.
    cause: Cause,
    /// The moment that it started at.
    began: u32,
}

/// Puts the future of a task back as its poll ends, by a panic too: nothing of the program's is dropped
/// while it unwinds.
struct Polled<'a> {
    graph: &'a Graph,
    id: Id,
    future: Option<TaskFuture>,
}

impl Drop for Polled<'_> {
    fn drop(&mut self) {
        let mut slots = self.graph.slots.borrow_mut();
        if let Some(Kind::Task(task)) = node_mut(&mut slots, self.id).map(|node| &mut node.kind) {
            task.future = self.future.take();
        } else if std::thread::panicking() {
            std::mem::forget(self.future.take());
        }
    }
}

impl Graph {
    /// Starts `future`, a task made at `made` that belongs to what runs now; none while a builder is tried.
    pub(crate) fn spawn(&self, future: TaskFuture, made: At) {
        if self.tries() {
            return;
        }
        let (cause, began) = self.begins();
        let task = Task {
            future: Some(future),
            waker: None,
            owner: self.owner(),
            place: self.within.get().place,
            polled: self.tasks.round_of_a_new_one(),
            cause,
            began,
        };
        let kind = Kind::Task(Box::new(task));
        let id = self.own(Node { made, kind });
        let waker = TaskWaker::new(id, Arc::clone(&self.tasks.woken));
        if let Some(Kind::Task(task)) =
            node_mut(&mut self.slots.borrow_mut(), id).map(|node| &mut node.kind)
        {
            task.waker = Some((Arc::clone(&waker), Waker::from(waker)));
        }
        self.tasks.queue(id);
        // One started while the interface rests, by the program's own step, asks for its first poll.
        self.tasks.woken.ask();
    }

    /// The next task to poll, with the element that it belongs to; none once each was polled in this round,
    /// or the round's share of the time is spent.
    pub(crate) fn next_task(&self) -> Option<(Id, Option<ElementId>)> {
        loop {
            let id = self.tasks.next()?;
            let slots = self.slots.borrow();
            let Some(Kind::Task(task)) = node(&slots, id).map(|node| &node.kind) else {
                continue;
            };
            if task.polled != self.tasks.round() {
                return Some((id, task.place));
            }
            self.tasks.wait_for_the_next(id);
        }
    }

    /// Whether what waits has to run before the task `id` goes on: else each would answer for the other.
    pub(crate) fn turns_for_task(&self, id: Id) -> bool {
        let slots = self.slots.borrow();
        let Some(Kind::Task(task)) = node(&slots, id).map(|node| &node.kind) else {
            return false;
        };
        self.turns_for(self.task_cause(task.cause, task.began))
    }

    /// Polls the task `id`, which follows the clock of `root`; the host's for none.
    pub(crate) fn poll_task(self: &Rc<Self>, id: Id, root: Option<ElementId>) {
        let (future, waker, within, acts) = {
            let mut slots = self.slots.borrow_mut();
            let Some(Kind::Task(task)) = node_mut(&mut slots, id).map(|node| &mut node.kind) else {
                return;
            };
            task.polled = self.tasks.round();
            let (scheduled, waker) = task.waker.as_ref().expect("given as it started");
            scheduled.polled();
            let within = Within {
                scope: task.owner,
                reader: Reader::None,
                around: task.owner,
                place: task.place,
            };
            let acts = self.acts_in_task(task.cause, task.began);
            (task.future.take(), waker.clone(), within, acts)
        };
        let mut polled = Polled {
            graph: self,
            id,
            future,
        };
        let entered = self.enter(within);
        let ended = self.tasks.during(id, within.place, root, || {
            let future = polled.future.as_mut().expect("polled once at a time");
            future.as_mut().poll(&mut Context::from_waker(&waker))
        });
        drop(entered);
        if let Some(Kind::Task(task)) =
            node_mut(&mut self.slots.borrow_mut(), id).map(|node| &mut node.kind)
        {
            task.cause = acts.cause();
        }
        drop(acts);
        if ended.is_ready() {
            self.end_task(id, within.scope);
        }
        // The future of a task that ended, or that its own poll cancelled, goes here.
        let future = polled.future.take_if(|_| !self.is_there(id));
        drop(polled);
        drop(future);
    }

    /// Takes the task `id`, which ended, out of what `owner` owns: one that starts tasks again and again
    /// holds none that is over.
    fn end_task(&self, id: Id, owner: Id) {
        let mut slots = self.slots.borrow_mut();
        let gone = self.empty(&mut slots, id);
        let owned = node_mut(&mut slots, owner).and_then(|node| match &mut node.kind {
            Kind::Scope(scope) => Some(&mut scope.owned),
            Kind::Memo(memo) => Some(&mut memo.owned),
            Kind::Observer(observer) => Some(&mut observer.owned),
            _ => None,
        });
        if let Some(owned) = owned
            && let Some(at) = owned.iter().rposition(|&each| each == id)
        {
            owned.remove(at);
        }
        drop(slots);
        drop(gone);
    }

    /// What `observer` made before its element had an id, tasks, effects and memos, belongs to `element`.
    pub(crate) fn place(&self, observer: Id, element: ElementId) {
        let mut slots = self.slots.borrow_mut();
        let mut left = vec![];
        let mut next = Some(observer);
        while let Some(id) = next {
            if let Some(node) = node_mut(&mut slots, id) {
                let (place, owned) = match &mut node.kind {
                    Kind::Task(task) => (Some(&mut task.place), None),
                    Kind::Observer(observer) => (
                        match &mut observer.work {
                            Some(Work::Effect(_, place)) => Some(place),
                            _ => None,
                        },
                        Some(&observer.owned),
                    ),
                    Kind::Memo(memo) => (Some(&mut memo.place), Some(&memo.owned)),
                    Kind::Scope(scope) => (None, Some(&scope.owned)),
                    Kind::Signal { .. } | Kind::Entry { .. } => (None, None),
                };
                if let Some(place) = place {
                    place.get_or_insert(element);
                }
                left.extend(owned.into_iter().flatten());
            }
            next = left.pop();
        }
    }

    /// Has each of `tasks` polled in this round though it was already: the frame that it awaits is this one.
    pub(crate) fn poll_again(&self, tasks: &[Id]) {
        let before = self.tasks.round().wrapping_sub(1);
        for &id in tasks {
            if let Some(Kind::Task(task)) =
                node_mut(&mut self.slots.borrow_mut(), id).map(|node| &mut node.kind)
            {
                task.polled = before;
            }
            self.tasks.hasten(id);
        }
    }

    // What follows a signal of the interface's own.

    /// Whether something reads `source`.
    pub(crate) fn is_read(&self, source: Handle) -> bool {
        let slots = self.slots.borrow();
        let readers = node(&slots, source.id).and_then(Node::readers);
        readers.is_some_and(|readers| !readers.is_empty())
    }

    /// Whether an element that `on` names follows `source`, through memos or not.
    pub(crate) fn is_followed(
        &self,
        source: Handle,
        on: &impl Fn(Option<ElementId>) -> bool,
    ) -> bool {
        let slots = self.slots.borrow();
        let mut sources = vec![source.id];
        while let Some(source) = sources.pop() {
            let readers = node(&slots, source).and_then(Node::readers);
            for reader in readers.into_iter().flatten() {
                let place = match node(&slots, reader.id).map(|node| &node.kind) {
                    Some(Kind::Observer(observer)) => match &observer.work {
                        Some(Work::Element(id)) => Some(*id),
                        Some(Work::Effect(_, place)) => *place,
                        None => continue,
                    },
                    Some(Kind::Memo(_)) => {
                        sources.push(reader.id);
                        continue;
                    }
                    _ => continue,
                };
                if on(place) {
                    return true;
                }
            }
        }
        false
    }
}
