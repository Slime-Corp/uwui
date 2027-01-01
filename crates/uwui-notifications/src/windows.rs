//! Windows: toasts.
//!
//! Windows takes up to a second for a program's first, and some milliseconds for each of the next: a thread of the crate's asks it,
//! from the first notification on, and sleeps in between. It is told no order but what is to show ([`State`]), so that a system
//! that hangs is owed no more than what the program shows. Windows tells of the presses on threads of its own.

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};
use std::thread;
use std::time::{Duration, Instant};

use uwui_system::{ActivationToken, Identity, Promise, System};
use windows::Win32::Foundation::WPN_E_PLATFORM_UNAVAILABLE;

use self::board::Board;
use crate::{Asked, MOST, NotificationError, Press, Shown};

mod board;
mod class;

/// How long a program that ends waits for what it showed to be withdrawn: far above what Windows takes, some ten milliseconds.
const PARTING: Duration = Duration::from_secs(1);

/// How long Windows may say that its notifications are not there before it is believed: they start again as a person turns "do not
/// disturb" on or off, for one, which took 2 to 4 s on two processors.
const STARTING: Duration = Duration::from_secs(10);

/// How long a press on a notification waits for one on its button. Windows may tell of both for a single press on the button, in either
/// order: it did for 348 of 480 presses, each the first that its shell took, and they came 8 ms apart at most, on GitHub's machines.
const BUTTON: Duration = Duration::from_millis(100);

/// How long the thread that shows sleeps before it asks again.
const AGAIN: Duration = Duration::from_millis(250);

pub(crate) struct Desk {
    system: System,
    program: String,
    shared: Arc<Shared>,
}

/// What the program, its thread that shows and Windows' threads that tell of the presses share.
#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    /// The thread that shows has something to do, or has ended.
    changed: Condvar,
}

#[derive(Default)]
struct State {
    /// What is to show, the oldest first.
    live: VecDeque<Live>,
    /// The places on Windows' side that hold what is to show no more.
    left: Vec<u32>,
    /// How many places were given, and how many notifications were asked: the number of the last.
    places: u32,
    asks: u64,
    /// The presses that the program did not take yet, the last [`MOST`].
    presses: VecDeque<Press>,
    waker: Option<Waker>,
    /// Whether the thread that shows is there.
    runs: bool,
    /// The program shows no more.
    closed: bool,
}

/// A notification of the program's.
struct Live {
    name: String,
    /// What Windows calls it: another shown there replaces it.
    place: u32,
    /// Which one shows there: a press of a former is not its own.
    ask: u64,
    /// What the program calls its buttons.
    buttons: Vec<String>,
    /// What the thread is to show, and who awaits it.
    next: Option<(Asked, Promise<Shown>)>,
    /// Whether the thread took one of that place, which Windows may then hold.
    taken: bool,
    /// Whether Windows told of a press on it, which may wait for that of its button.
    pressed: bool,
}

/// What the thread that shows is to do.
enum Todo {
    Show {
        place: u32,
        ask: u64,
        asked: Asked,
        promise: Promise<Shown>,
    },
    Remove(u32),
    End,
}

/// Those whose notification gave way before the system had it: told so as they are dropped, once nothing is held that a waker may
/// look at.
#[derive(Default)]
struct GaveWay(Vec<Promise<Shown>>);

impl Drop for GaveWay {
    fn drop(&mut self) {
        for promise in &mut self.0 {
            promise.tell(Ok(()));
        }
    }
}

impl Desk {
    pub(crate) fn new(system: &System, program: String) -> Self {
        Self {
            system: system.clone(),
            program,
            shared: Arc::default(),
        }
    }

    pub(crate) fn show(&self, name: String, asked: Asked, promise: Promise<Shown>) {
        if self.system.is_absent() {
            return;
        }
        let mut gave_way = GaveWay::default();
        let mut state = self.shared.lock();
        state.show(name, asked, promise, &mut gave_way);
        let runs = std::mem::replace(&mut state.runs, true);
        drop(state);
        drop(gave_way);
        if runs {
            self.shared.changed.notify_all();
            return;
        }
        let shared = Arc::clone(&self.shared);
        let identity = self.system.identity().clone();
        let program = self.program.clone();
        let started = thread::Builder::new()
            .name("uwui-notifications".to_owned())
            .spawn(move || shared.serve(&identity, &program));
        if let Err(error) = started {
            tracing::warn!(%error, "no thread to show the notifications");
            self.shared
                .end(|| NotificationError::Refused("no thread to show the notifications".into()));
        }
    }

    pub(crate) fn withdraw(&self, name: &str) {
        let mut gave_way = GaveWay::default();
        self.shared.lock().withdraw(name, &mut gave_way);
        self.shared.changed.notify_all();
    }

    pub(crate) fn poll_pressed(&self, context: &mut Context<'_>) -> Poll<Press> {
        let mut state = self.shared.lock();
        if let Some(press) = state.presses.pop_front() {
            return Poll::Ready(press);
        }
        state.waker = Some(context.waker().clone());
        Poll::Pending
    }
}

impl Drop for Desk {
    /// The program most often ends next, and its thread with it: what shows is withdrawn before.
    fn drop(&mut self) {
        let mut gave_way = GaveWay::default();
        let mut state = self.shared.lock();
        state.closed = true;
        for live in std::mem::take(&mut state.live) {
            state.leave(live, &mut gave_way);
        }
        self.shared.changed.notify_all();
        let waited = (self.shared.changed).wait_timeout_while(state, PARTING, |state| state.runs);
        let (state, waited) = waited.unwrap_or_else(PoisonError::into_inner);
        drop(state);
        if waited.timed_out() {
            tracing::warn!("Windows is late to withdraw the notifications: they may stay");
        }
    }
}

impl std::fmt::Debug for Desk {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Desk")
            .field("program", &self.program)
            .finish_non_exhaustive()
    }
}

impl State {
    fn show(
        &mut self,
        name: String,
        asked: Asked,
        promise: Promise<Shown>,
        gave_way: &mut GaveWay,
    ) {
        self.forget_presses(&name);
        let held = self.live.iter().position(|each| each.name == name);
        // The one replaced counts as new.
        let mut live = held
            .and_then(|held| self.live.remove(held))
            .unwrap_or_else(|| {
                self.places += 1;
                Live {
                    name,
                    place: self.places,
                    ask: 0,
                    buttons: Vec::new(),
                    next: None,
                    taken: false,
                    pressed: false,
                }
            });
        self.asks += 1;
        live.ask = self.asks;
        live.pressed = false;
        live.buttons.clone_from(&asked.names);
        let former = live.next.replace((asked, promise));
        gave_way.0.extend(former.map(|(_, promise)| promise));
        self.live.push_back(live);
        // One that the person just pressed waits for them no more, and ends with its press.
        let waits = |each: &Live| !each.pressed;
        if self.live.iter().filter(|each| waits(each)).count() > MOST
            && let Some(oldest) = self.live.iter().position(waits)
            && let Some(oldest) = self.live.remove(oldest)
        {
            self.leave(oldest, gave_way);
        }
    }

    fn withdraw(&mut self, name: &str, gave_way: &mut GaveWay) {
        self.forget_presses(name);
        let held = self.live.iter().position(|each| each.name == name);
        if let Some(live) = held.and_then(|held| self.live.remove(held)) {
            self.leave(live, gave_way);
        }
    }

    /// `live` is to show no more.
    fn leave(&mut self, live: Live, gave_way: &mut GaveWay) {
        if live.taken {
            self.left.push(live.place);
        }
        gave_way.0.extend(live.next.map(|(_, promise)| promise));
    }

    /// What was pressed under `name` is no longer what shows there, or shows no more.
    fn forget_presses(&mut self, name: &str) {
        self.presses.retain(|press| press.notification != name);
    }

    /// The notification `ask` is over, where the program did not ask something else of it since.
    fn end(&mut self, ask: u64) -> Option<Live> {
        let place = self.live.iter().position(|each| each.ask == ask)?;
        let live = self.live.remove(place)?;
        self.left.push(live.place);
        Some(live)
    }

    /// The person pressed `key` of the notification `ask`: nothing for the notification itself, the place of the button else.
    fn press(&mut self, ask: u64, key: &str) -> Option<Waker> {
        let live = self.live.iter().find(|each| each.ask == ask)?;
        let button = if key.is_empty() {
            None
        } else {
            let place = key.parse::<usize>().ok();
            let Some(name) = place.and_then(|place| live.buttons.get(place)) else {
                tracing::debug!("a button that the notification does not have is pressed");
                return None;
            };
            Some(name.clone())
        };
        let notification = self.end(ask)?.name;
        if self.presses.len() == MOST {
            self.presses.pop_front();
        }
        self.presses.push_back(Press {
            notification,
            button,
            // The program took the right to come to the front right before: no word hands it over.
            token: ActivationToken::none(),
        });
        self.waker.take()
    }

    /// What the thread that shows is to do now, if anything.
    fn todo(&mut self) -> Option<Todo> {
        if self.closed {
            return Some(Todo::End);
        }
        if let Some(place) = self.left.pop() {
            return Some(Todo::Remove(place));
        }
        self.live.iter_mut().find_map(|live| {
            let (asked, promise) = live.next.take()?;
            live.taken = true;
            Some(Todo::Show {
                place: live.place,
                ask: live.ask,
                asked,
                promise,
            })
        })
    }
}

impl Shared {
    /// A thread that panicked holding it leaves values that are whole.
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Shows what the program asks until it closes: the thread that shows.
    fn serve(self: Arc<Self>, identity: &Identity, program: &str) {
        /// Has the next notification start another thread, though this one panicked.
        struct Ending(Arc<Shared>);
        impl Drop for Ending {
            fn drop(&mut self) {
                self.0.end(|| NotificationError::Gone);
            }
        }
        let ending = Ending(self);
        let shared = &ending.0;
        // Dropped before `ending`: a program that ends waits for what it showed to be withdrawn.
        let mut board = None;
        let mut absent = None;
        loop {
            let next = shared.lock().todo();
            let next = next.unwrap_or_else(|| {
                // What comes later has a wait of its own.
                absent = None;
                shared.wait()
            });
            match next {
                Todo::Show {
                    place,
                    ask,
                    asked,
                    mut promise,
                } => {
                    // Whatever happens to this thread.
                    promise.tell(Err(NotificationError::Gone));
                    let shown = shared.give(
                        ask,
                        &mut absent,
                        &mut board,
                        || Board::open(identity, program, shared),
                        |board| board.show(place, ask, &asked, shared),
                    );
                    if let Err(error) = &shown {
                        tracing::warn!(%error, "Windows shows no notification");
                        // The one that it was to replace may still show, and would answer for it.
                        shared.lock().end(ask);
                    }
                    promise.tell(shown.map_err(board::refusal));
                }
                Todo::Remove(place) => {
                    let removed = shared.insist(&mut absent, || {
                        board.as_mut().map_or(Ok(()), |board| board.remove(place))
                    });
                    if let Err(error) = removed {
                        tracing::warn!(%error, "a notification that was withdrawn stays");
                    }
                }
                Todo::End => return,
            }
        }
    }

    /// Has `show` show the notification `ask` on the `board`, which `open` makes first: neither is called for one that gave way
    /// meanwhile, which would show for an instant.
    fn give<B>(
        &self,
        ask: u64,
        absent: &mut Option<Instant>,
        board: &mut Option<B>,
        mut open: impl FnMut() -> windows::core::Result<B>,
        mut show: impl FnMut(&mut B) -> windows::core::Result<()>,
    ) -> windows::core::Result<()> {
        let given = self.insist(absent, || {
            if !self.shows(ask) {
                return Ok(());
            }
            let board = match &mut *board {
                Some(board) => board,
                none => none.insert(open()?),
            };
            // A program's first call of Windows takes up to a second.
            if !self.shows(ask) {
                return Ok(());
            }
            show(board)
        });
        if !self.shows(ask) {
            return Ok(());
        }
        if given.is_ok() {
            // Windows took it: its notifications are there.
            *absent = None;
        }
        given
    }

    /// What Windows answers to `ask`, asked again for a while where its notifications are not there: `absent` holds since when, so
    /// that what waits meanwhile does not wait for as long again.
    fn insist<T>(
        &self,
        absent: &mut Option<Instant>,
        mut ask: impl FnMut() -> windows::core::Result<T>,
    ) -> windows::core::Result<T> {
        loop {
            let answer = ask();
            let starts =
                (answer.as_ref()).is_err_and(|error| error.code() == WPN_E_PLATFORM_UNAVAILABLE);
            if !starts || absent.get_or_insert_with(Instant::now).elapsed() >= STARTING {
                return answer;
            }
            let slept =
                (self.changed).wait_timeout_while(self.lock(), AGAIN, |state| !state.closed);
            if slept.unwrap_or_else(PoisonError::into_inner).0.closed {
                return answer;
            }
        }
    }

    /// Whether the notification `ask` is still to show.
    fn shows(&self, ask: u64) -> bool {
        self.lock().live.iter().any(|each| each.ask == ask)
    }

    /// The next thing to do, once there is one.
    fn wait(&self) -> Todo {
        let mut state = self.lock();
        loop {
            if let Some(todo) = state.todo() {
                return todo;
            }
            state = (self.changed.wait(state)).unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Windows says that the person pressed `key` of the notification `ask`. It may say so twice, and the first counts. A press on the
    /// notification itself waits, for as long as `wait` does, where it has buttons: one on a button may follow, and is the true one.
    /// `forward` is called right before the program is told.
    fn pressed(
        self: &Arc<Self>,
        ask: u64,
        key: &str,
        wait: impl FnOnce() + Send + 'static,
        forward: fn(),
    ) {
        let tell = move |shared: &Self, key: &str| {
            if shared.shows(ask) {
                forward();
            }
            shared.press(ask, key);
        };
        if !key.is_empty() {
            return tell(self, key);
        }
        let mut state = self.lock();
        let Some(live) = state.live.iter_mut().find(|each| each.ask == ask) else {
            return;
        };
        if std::mem::replace(&mut live.pressed, true) {
            return;
        }
        let buttons = !live.buttons.is_empty();
        drop(state);
        if !buttons {
            return tell(self, "");
        }
        // Not on this thread: Windows may tell of the button once this returns.
        let shared = Arc::clone(self);
        let waits = thread::Builder::new()
            .name("uwui-notifications-press".to_owned())
            .spawn(move || {
                wait();
                tell(&shared, "");
            });
        if let Err(error) = waits {
            tracing::warn!(%error, "no thread to wait for the button of a notification that is pressed");
            tell(self, "");
        }
    }

    /// The person pressed `key` of the notification `ask`.
    fn press(&self, ask: u64, key: &str) {
        let waker = self.lock().press(ask, key);
        self.changed.notify_all();
        if let Some(waker) = waker {
            waker.wake();
        }
    }

    /// Windows says that the notification `ask` shows no more: one that was pressed ends with its press.
    fn leave(&self, ask: u64) {
        let mut state = self.lock();
        if state
            .live
            .iter()
            .any(|each| each.ask == ask && each.pressed)
        {
            return;
        }
        let _live = state.end(ask);
        drop(state);
        self.changed.notify_all();
    }

    /// The thread that shows is no more: what it did not show is refused by `error`.
    fn end(&self, error: impl Fn() -> NotificationError) {
        let mut state = self.lock();
        state.runs = false;
        state.left.clear();
        let live = std::mem::take(&mut state.live);
        drop(state);
        self.changed.notify_all();
        for (_, mut promise) in live.into_iter().filter_map(|each| each.next) {
            promise.tell(Err(error()));
        }
    }
}

#[cfg(test)]
mod tests;
