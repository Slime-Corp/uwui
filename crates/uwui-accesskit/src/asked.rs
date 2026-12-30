//! What screen readers ask of a window, kept until the host's turn takes it.
//!
//! They ask at any time: on Linux from a thread of the adapter's, on Windows from UI Automation's
//! threads and within the window's procedure. What they ask is kept ([`Kept`]) and the host woken,
//! which answers at its next turn. Until then, the adapter shows the window without what it holds
//! on Windows, and no window on Linux.
//!
//! Three rules keep a fault of AccessKit's from spreading:
//!
//! - The lock of [`Kept`] is never held while an adapter is called, nor while the host is woken;
//!   the adapter's own is held as it calls [`Kept`], so that the two are always taken in one order.
//!   A lock poisoned is taken still.
//! - What decides whether an update must be whole is read within the adapter's lock, by the closure
//!   that gives the update ([`Kept::due`]): a reader may ask again while the host makes one.
//! - The adapters' handlers do nothing that can panic.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::Waker;

use accesskit::{
    ActionHandler, ActionRequest, ActivationHandler, DeactivationHandler, Node, Role, TreeId,
    TreeInfo, TreeUpdate,
};

use crate::tree::WINDOW;

/// The most actions of screen readers that wait for the host's turn: more than a person asks
/// between two turns, and few enough that a client that floods the program fills nothing.
const ACTIONS: usize = 256;

/// What screen readers asked of a window since the host's last turn ([`crate::ScreenReaders::take`]).
#[derive(Debug, Default, PartialEq)]
pub struct Asked {
    /// Whether one reads the window from now on, or none any more: the last word, if any came.
    pub(crate) reads: Option<Reads>,
    /// What they asked to do, in their order: a press, the focus, a value set. At most 256 wait
    /// for a turn; past them, the later ones are dropped.
    pub(crate) actions: Vec<ActionRequest>,
}

impl Asked {
    /// Whether a screen reader reads the window from now on, or none any more; none where neither
    /// was told since the last turn.
    pub fn reads(&self) -> Option<Reads> {
        self.reads
    }

    /// Whether one asked to do something: a press, the focus, a value set.
    pub fn acts(&self) -> bool {
        !self.actions.is_empty()
    }
}

/// Whether a screen reader reads a window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Reads {
    /// One began to, and waits for the window's whole tree.
    Tree,
    /// None does any more: nothing is given until the tree is asked again. Windows never tells it.
    Gone,
}

/// What screen readers ask of one window, kept until the host's turn takes it: the adapter's three
/// handlers, whose clones share it.
#[derive(Clone, Default)]
pub(crate) struct Kept {
    told: Arc<Mutex<Told>>,
}

#[derive(Default)]
struct Told {
    asked: Asked,
    /// Wakes the host, while the window is open.
    waker: Option<Waker>,
    /// Whether a screen reader reads the window.
    reads: bool,
    /// Whether the adapter waits for a whole tree: from its ask until one is given.
    whole_due: bool,
    /// Whether actions were dropped, which is told once.
    dropped: bool,
}

// A system whose screen readers uwui does not serve has no adapter that calls these.
#[cfg_attr(
    not(any(target_os = "linux", windows)),
    allow(
        dead_code,
        reason = "no adapter serves this system's screen readers yet"
    )
)]
impl Kept {
    fn told(&self) -> MutexGuard<'_, Told> {
        self.told.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The window opens: `waker` wakes the host as something is asked.
    pub(crate) fn opens(&self, waker: Waker) {
        self.told().waker = Some(waker);
    }

    /// The adapter is lost to a panic, and none takes its place: the host hears that nothing reads
    /// the window any more, so that the interface keeps no change for it.
    #[cfg_attr(
        windows,
        allow(
            dead_code,
            reason = "Windows' adapter is never let go before its window"
        )
    )]
    pub(crate) fn lost(&self) {
        self.ask(|told| {
            // What was asked and not taken goes with who asked it.
            told.asked = Asked {
                reads: Some(Reads::Gone),
                actions: Vec::new(),
            };
            told.reads = false;
            told.whole_due = false;
        });
    }

    /// The window closed: nothing that comes late wakes the host.
    pub(crate) fn closes(&self) {
        let mut told = self.told();
        told.asked = Asked::default();
        told.waker = None;
        told.reads = false;
        told.whole_due = false;
    }

    /// Changes what is kept by `change`, then wakes the host, no lock held.
    fn ask(&self, change: impl FnOnce(&mut Told)) {
        let waker = {
            let mut told = self.told();
            change(&mut told);
            told.waker.clone()
        };
        if let Some(waker) = waker {
            waker.wake();
        }
    }

    /// Whether something waits for the host.
    pub(crate) fn waits(&self) -> bool {
        let told = self.told();
        told.asked.reads.is_some() || told.asked.acts()
    }

    /// Whether a screen reader reads the window.
    pub(crate) fn reads(&self) -> bool {
        self.told().reads
    }

    /// What was asked since the last call, if anything was.
    pub(crate) fn take(&self) -> Option<Asked> {
        let asked = std::mem::take(&mut self.told().asked);
        (asked.reads.is_some() || asked.acts()).then_some(asked)
    }

    /// The update that the adapter is given for `update`: itself, unless the adapter waits for a
    /// whole tree and it is not one, which AccessKit refuses by a panic. The window alone is then
    /// given, and the whole tree follows, as it was asked. Called within the adapter's lock.
    pub(crate) fn due(&self, update: TreeUpdate) -> TreeUpdate {
        let mut told = self.told();
        if update.tree.is_some() {
            told.whole_due = false;
        } else if told.whole_due {
            return lone_window();
        }
        update
    }
}

impl ActivationHandler for Kept {
    /// None: the host gives the tree at its next turn.
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        self.ask(|told| {
            told.asked.reads = Some(Reads::Tree);
            told.reads = true;
            told.whole_due = true;
        });
        None
    }
}

impl DeactivationHandler for Kept {
    fn deactivate_accessibility(&mut self) {
        self.ask(|told| {
            told.asked.reads = Some(Reads::Gone);
            told.reads = false;
            told.whole_due = false;
        });
    }
}

impl ActionHandler for Kept {
    fn do_action(&mut self, request: ActionRequest) {
        let mut first_dropped = false;
        self.ask(|told| {
            if told.asked.actions.len() < ACTIONS {
                told.asked.actions.push(request);
            } else {
                first_dropped = !std::mem::replace(&mut told.dropped, true);
            }
        });
        if first_dropped {
            tracing::warn!("screen readers ask more than the program can do: the rest is dropped");
        }
    }
}

/// A tree of the window's node alone: until the whole one comes, and as a window closes.
#[cfg_attr(
    not(any(target_os = "linux", windows)),
    allow(
        dead_code,
        reason = "no adapter serves this system's screen readers yet"
    )
)]
pub(crate) fn lone_window() -> TreeUpdate {
    TreeUpdate {
        nodes: vec![(WINDOW, Node::new(Role::Window))],
        tree: Some(TreeInfo::new(WINDOW)),
        tree_id: TreeId::ROOT,
        focus: WINDOW,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::task::Wake;

    use accesskit::{Action, NodeId};

    use super::*;

    #[derive(Default)]
    struct Wakes(AtomicUsize);

    impl Wake for Wakes {
        fn wake(self: Arc<Self>) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    fn kept() -> (Kept, Arc<Wakes>) {
        let wakes = Arc::new(Wakes::default());
        let kept = Kept::default();
        kept.opens(Waker::from(Arc::clone(&wakes)));
        (kept, wakes)
    }

    fn press(node: u64) -> ActionRequest {
        ActionRequest {
            action: Action::Click,
            target_tree: TreeId::ROOT,
            target_node: NodeId(node),
            data: None,
        }
    }

    /// An update of what changed, which is no whole tree.
    fn changes() -> TreeUpdate {
        TreeUpdate {
            nodes: vec![(NodeId(7), Node::new(Role::Button))],
            tree: None,
            tree_id: TreeId::ROOT,
            focus: NodeId(7),
        }
    }

    #[test]
    fn what_readers_ask_wakes_the_loop_and_is_taken_once_in_its_order() {
        let (kept, wakes) = kept();
        assert_eq!(kept.take(), None);
        let mut handler = kept.clone();
        assert!(handler.request_initial_tree().is_none());
        handler.do_action(press(3));
        handler.do_action(press(1));
        assert_eq!(wakes.0.load(Ordering::SeqCst), 3);
        let taken = kept.take().expect("asked");
        assert_eq!(taken.reads, Some(Reads::Tree));
        assert_eq!(taken.actions, [press(3), press(1)]);
        assert_eq!(kept.take(), None);
    }

    #[test]
    fn a_window_that_closed_is_asked_nothing_more_and_wakes_no_one() {
        let (kept, wakes) = kept();
        let mut handler = kept.clone();
        handler.request_initial_tree();
        assert!(kept.waits() && kept.reads());
        kept.closes();
        assert!(!kept.waits() && !kept.reads());
        // The adapter's thread may still ask, for as long as it has not heard of the close.
        handler.do_action(press(1));
        assert_eq!(wakes.0.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn an_adapter_lost_tells_the_host_that_nothing_reads_any_more() {
        let (kept, wakes) = kept();
        let mut handler = kept.clone();
        handler.request_initial_tree();
        kept.take();
        handler.do_action(press(1));
        kept.lost();
        assert_eq!(wakes.0.load(Ordering::SeqCst), 3);
        assert!(!kept.reads());
        let taken = kept.take().expect("told");
        assert_eq!((taken.reads(), taken.acts()), (Some(Reads::Gone), false));
    }

    #[test]
    fn a_reader_that_comes_and_goes_within_a_turn_leaves_its_last_word() {
        let (kept, _) = kept();
        let mut handler = kept.clone();
        handler.request_initial_tree();
        handler.deactivate_accessibility();
        assert_eq!(kept.take().and_then(|asked| asked.reads), Some(Reads::Gone));
        handler.deactivate_accessibility();
        handler.request_initial_tree();
        assert_eq!(kept.take().and_then(|asked| asked.reads), Some(Reads::Tree));
    }

    #[test]
    fn a_flood_of_actions_is_bounded_and_the_first_are_kept() {
        let (kept, _) = kept();
        let mut handler = kept.clone();
        for node in 0..=ACTIONS as u64 {
            handler.do_action(press(node));
        }
        let taken = kept.take().expect("asked");
        assert_eq!(taken.actions.len(), ACTIONS);
        assert_eq!(taken.actions[0], press(0));
        // The next turn's are heard again.
        handler.do_action(press(9));
        assert_eq!(kept.take().map(|asked| asked.actions), Some(vec![press(9)]));
    }

    #[test]
    fn the_adapter_that_waits_for_a_whole_tree_is_given_no_other() {
        let (kept, _) = kept();
        // Nothing waits: an update goes as it is.
        assert_eq!(kept.due(changes()), changes());
        let mut handler = kept.clone();
        handler.request_initial_tree();
        // Taken by the host or not, the whole tree is due until one is given.
        kept.take();
        assert_eq!(kept.due(changes()), lone_window());
        assert_eq!(kept.due(changes()), lone_window());
        let whole = TreeUpdate {
            tree: Some(TreeInfo::new(NodeId(7))),
            ..changes()
        };
        assert_eq!(kept.due(whole.clone()), whole);
        assert_eq!(kept.due(changes()), changes());
        // Asked, then no more: nothing is due.
        handler.request_initial_tree();
        handler.deactivate_accessibility();
        assert_eq!(kept.due(changes()), changes());
    }

    #[test]
    fn a_lock_that_a_panic_poisoned_is_taken_still() {
        let (kept, _) = kept();
        let mut handler = kept.clone();
        handler.do_action(press(1));
        let poisoned = kept.clone();
        let panicked = std::thread::spawn(move || {
            let _told = poisoned.told.lock().expect("not poisoned yet");
            panic!("while it holds the lock");
        })
        .join();
        assert!(panicked.is_err());
        assert_eq!(kept.take().map(|asked| asked.actions), Some(vec![press(1)]));
    }
}
