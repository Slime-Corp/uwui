//! Windows: a mutex of the session, which one start holds, and a window never shown, on a thread of its own, to which the others
//! send what they were given.
//!
//! The mutex says who is the first: Windows gives it to the next start as the first one's process ends, however it does. The
//! window's thread hears the others while the program's own is busy, and sleeps otherwise. Each start waits on events of its own,
//! by which the first tells it that it was taken, or that it takes no more; and on the first one's process, which may end before.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::ffi::{OsStr, OsString};
use std::io;
use std::marker::PhantomData;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc};
use std::task::{Context, Poll, Waker};
use std::thread;
use std::time::Duration;

use uwui_system::windows::Speaker;
use uwui_system::{ActivationToken, Identity, System};
use windows_sys::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, ERROR_CLASS_ALREADY_EXISTS, ERROR_INVALID_HANDLE,
    ERROR_SUCCESS, ERROR_TIMEOUT, GetLastError, HANDLE, HWND, LPARAM, LRESULT, SetLastError,
    WAIT_ABANDONED, WAIT_OBJECT_0, WPARAM,
};
use windows_sys::Win32::System::DataExchange::COPYDATASTRUCT;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{
    CreateEventW, CreateMutexW, EVENT_MODIFY_STATE, OpenEventW, OpenProcess, PROCESS_SYNCHRONIZE,
    ReleaseMutex, SetEvent, WaitForMultipleObjects, WaitForSingleObject,
};
use windows_sys::Win32::System::WindowsProgramming::QueryUnbiasedInterruptTime;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    FindWindowExW, GetMessageW, GetWindowThreadProcessId, HWND_MESSAGE, MSG, PostMessageW,
    RegisterClassExW, SMTO_ERRORONEXIT, SendMessageTimeoutW, WM_CLOSE, WM_COPYDATA, WM_NULL,
    WNDCLASSEXW,
};
use windows_sys::core::PCWSTR;
use windows_sys::w;

use self::given::Given;
use crate::start::{LONGEST, MARGIN, MOST, WAITING};
use crate::{Alone, Claim, Patience, Start};

mod given;

/// The class of the windows by which starts meet; each one's title is the program's name, as [`title_of`] writes it.
const CLASS: PCWSTR = w!("uwui-one-instance");

/// What marks a [`Given`] among what programs send each other, its last digit its version.
const GIVEN: usize = 0x7577_0001;

/// The most bytes that a [`Given`] within bounds is written in.
const LONGEST_GIVEN: usize = 16 + 2 * LONGEST + 4 * (MOST + 1);

/// What the first one's window answers: 0 is that of a window that does not know the question.
const HELD: usize = 1;
const REFUSED: usize = 2;
const CLOSED: usize = 3;

/// How long a start that found the name held, but nobody to hear it, waits before it looks again: a first that starts has its
/// window within this, and one that ends leaves the name.
const PACE: Duration = Duration::from_millis(10);

pub(crate) fn claim(system: &System, start: Start, patience: Patience) -> Claim {
    if system.is_absent() {
        return Claim::Alone(Alone::Unavailable);
    }
    let name = system.identity();
    let mut place = match Place::of(name) {
        Ok(place) => place,
        Err(why) => return Claim::Alone(why),
    };
    if place.take(Duration::ZERO) {
        return first(system, place);
    }
    if !start.is_bounded() {
        return Claim::Alone(Alone::TooLong);
    }
    let begun = moment();
    let end = begun.saturating_add(milliseconds(patience.first));
    let until = begun.saturating_add(milliseconds(patience.first.saturating_sub(MARGIN)));
    loop {
        // Too late to be taken, it only waits for the first to end.
        let pause = if moment() < until {
            match give(name, &start, until, end) {
                Ok(Answer::Taken) => return Claim::Given,
                Ok(Answer::Gone) => PACE.min(left(end)),
                Err(why) => return Claim::Alone(why),
            }
        } else {
            left(end)
        };
        if place.take(pause) {
            return first(system, place);
        }
        if left(end).is_zero() {
            return Claim::Alone(Alone::Unanswered);
        }
    }
}

/// The program is the first, with `place`: it hears the others from now on.
fn first(system: &System, place: Place) -> Claim {
    match Starts::listen(system, place) {
        Ok(starts) => Claim::First(crate::Starts(starts)),
        Err(error) => {
            tracing::warn!(%error, "the program cannot hear its other starts");
            Claim::Alone(Alone::Unavailable)
        }
    }
}

/// Now, in milliseconds, on the clock that every program of the machine reads alike, and that a suspend stops as it stops their
/// waits.
fn moment() -> u64 {
    let mut now = 0;
    #[expect(unsafe_code, reason = "a call of Win32")]
    // SAFETY: a live place for the time, in tenths of a microsecond. It fails for no other reason.
    unsafe {
        QueryUnbiasedInterruptTime(&raw mut now);
    }
    now / 10_000
}

/// How long from now to `end`.
fn left(end: u64) -> Duration {
    Duration::from_millis(end.saturating_sub(moment()))
}

fn milliseconds(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

/// `duration` as Windows' waits take it, never without end.
fn wait_of(duration: Duration) -> u32 {
    u32::try_from(duration.as_millis())
        .unwrap_or(u32::MAX)
        .min(u32::MAX - 1)
}

/// `text` as Windows takes it, a zero after it.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// The handle that a call of Windows just made, or why it made none.
fn owned(handle: HANDLE) -> io::Result<OwnedHandle> {
    if handle.is_null() {
        return Err(io::Error::last_os_error());
    }
    #[expect(unsafe_code, reason = "a handle of Win32 owned")]
    // SAFETY: each caller gives what a call that makes a handle to close returned, once.
    Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
}

fn is(error: &io::Error, code: u32) -> bool {
    error.raw_os_error() == Some(code.cast_signed())
}

/// The program's place, which one start holds: the thread that took it, until it gives it up or ends.
struct Place {
    mutex: OwnedHandle,
    held: bool,
    /// The thread that took it alone may give it up.
    _here: PhantomData<*const ()>,
}

impl Place {
    fn of(name: &Identity) -> Result<Self, Alone> {
        let name = wide(&format!(r"Local\uwui-one-instance.{}", name.as_str()));
        #[expect(unsafe_code, reason = "a call of Win32")]
        // SAFETY: a wide string ended by a null, which the call copies.
        let mutex = owned(unsafe { CreateMutexW(null(), 0, name.as_ptr()) });
        match mutex {
            Ok(mutex) => Ok(Self {
                mutex,
                held: false,
                _here: PhantomData,
            }),
            Err(error) => {
                tracing::warn!(%error, "Windows does not give the program its name");
                // Held by one with more rights, as an administrator's, or by another program for something else.
                let taken = is(&error, ERROR_ACCESS_DENIED) || is(&error, ERROR_INVALID_HANDLE);
                Err(if taken {
                    Alone::Refused
                } else {
                    Alone::Unavailable
                })
            }
        }
    }

    /// Whether it is this start's, within `patience`: the one that had it gave it up, or ended.
    fn take(&mut self, patience: Duration) -> bool {
        #[expect(unsafe_code, reason = "a call of Win32")]
        // SAFETY: the live mutex's handle.
        let waited = unsafe { WaitForSingleObject(self.mutex.as_raw_handle(), wait_of(patience)) };
        self.held = matches!(waited, WAIT_OBJECT_0 | WAIT_ABANDONED);
        self.held
    }

    fn give_up(&mut self) {
        if std::mem::take(&mut self.held) {
            #[expect(unsafe_code, reason = "a call of Win32")]
            // SAFETY: the live mutex's handle, which this thread took: `Place` never leaves it.
            unsafe {
                ReleaseMutex(self.mutex.as_raw_handle());
            }
        }
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        self.give_up();
    }
}

/// What the first tells a start, by its events.
#[derive(Clone, Copy)]
enum Answer {
    Taken,
    /// It is no longer the first.
    Gone,
}

/// The name of the event by which the question `question` of the process `process` hears `answer`. It begins as the program's own do, so that
/// what a program sends never has another program's event set.
fn event_name(name: &Identity, process: u32, question: u32, answer: Answer) -> Vec<u16> {
    let answer = match answer {
        Answer::Taken => "taken",
        Answer::Gone => "gone",
    };
    let name = name.as_str();
    wide(&format!(
        r"Local\uwui-one-instance.{name}.{process}.{question}.{answer}"
    ))
}

/// The events by which a question hears its answers, *taken* then *gone*, and its number: apart in each, since an answer to one given up
/// says nothing of the next.
fn ask(name: &Identity) -> Result<(u32, OwnedHandle, OwnedHandle), Alone> {
    static QUESTIONS: AtomicU32 = AtomicU32::new(0);
    /// The most that a first may still hold of an earlier process with the same number.
    const TRIES: u32 = 64;

    let event = |question, answer| {
        let name = event_name(name, std::process::id(), question, answer);
        #[expect(unsafe_code, reason = "calls of Win32")]
        // SAFETY: a wide string ended by a null, which the call copies. Once set, the event stays so. The error of a call that made a
        // handle says whether another had made the event; one from before is put away first.
        unsafe {
            SetLastError(ERROR_SUCCESS);
            let event = CreateEventW(null(), 1, 0, name.as_ptr());
            let is_new = GetLastError() != ERROR_ALREADY_EXISTS;
            owned(event).map(|event| is_new.then_some(event))
        }
    };
    let failed = |error| {
        tracing::warn!(%error, "Windows makes no event by which to hear the program that runs");
        Alone::Unavailable
    };
    for _ in 0..TRIES {
        let question = QUESTIONS.fetch_add(1, Ordering::Relaxed);
        let taken = event(question, Answer::Taken).map_err(failed)?;
        let gone = event(question, Answer::Gone).map_err(failed)?;
        if let (Some(taken), Some(gone)) = (taken, gone) {
            return Ok((question, taken, gone));
        }
    }
    tracing::warn!("other programs hold the events by which to hear the one that runs");
    Err(Alone::Unavailable)
}

/// Gives the program that holds `name` what `start` was given, and waits until `end` at most for what it says.
fn give(name: &Identity, start: &Start, until: u64, end: u64) -> Result<Answer, Alone> {
    let Some((window, process, id)) = holder(name)? else {
        return Ok(Answer::Gone);
    };
    let (question, taken, gone) = ask(name)?;
    #[expect(unsafe_code, reason = "a call of Win32")]
    // SAFETY: it takes any number. This start, which the person used last, lends its right to come to the front; one that has none
    // to lend is refused, and the program asks for attention.
    unsafe {
        AllowSetForegroundWindow(id);
    }
    let folder = start.folder.as_ref().map(|each| each.as_os_str());
    let units = |text: &OsStr| text.encode_wide().collect::<Vec<u16>>();
    let given = Given {
        until,
        process: std::process::id(),
        question,
        folder: folder.map_or_else(Vec::new, units),
        arguments: start.arguments.iter().map(|each| units(each)).collect(),
    };
    match send(window, &given.write(), left(end)) {
        Ok(HELD) => {}
        Ok(CLOSED) => return Ok(Answer::Gone),
        Ok(_) => return Err(Alone::Refused),
        Err(error) if is(&error, ERROR_TIMEOUT) => return Err(Alone::Unanswered),
        Err(error) if is(&error, ERROR_ACCESS_DENIED) => return Err(Alone::Refused),
        // Its window went, which Windows may tell by no error at all.
        Err(_) => return Ok(Answer::Gone),
    }
    // In the order in which they count where several came: a first that took it, then ended, took it.
    let awaited = [&taken, &gone, &process].map(AsRawHandle::as_raw_handle);
    #[expect(unsafe_code, reason = "a call of Win32")]
    // SAFETY: three live handles, as their number says.
    let waited = unsafe { WaitForMultipleObjects(3, awaited.as_ptr(), 0, wait_of(left(end))) };
    match waited.wrapping_sub(WAIT_OBJECT_0) {
        0 => Ok(Answer::Taken),
        1 | 2 => Ok(Answer::Gone),
        _ => Err(Alone::Unanswered),
    }
}

/// The title of the window of the program that `name` names: Windows looks for one whatever its case, by which names may differ.
fn title_of(name: &Identity) -> Vec<u16> {
    let mut title = String::new();
    for letter in name.as_str().chars() {
        if letter.is_ascii_uppercase() {
            title.push('^');
        }
        title.push(letter);
    }
    wide(&title)
}

/// The window of the program that holds `name`, its process and that one's id; none while it has no window, or no longer.
fn holder(name: &Identity) -> Result<Option<(HWND, OwnedHandle, u32)>, Alone> {
    let title = title_of(name);
    let mut id = 0;
    #[expect(unsafe_code, reason = "calls of Win32")]
    // SAFETY: wide strings ended by a null, that outlive the call; then the window that it found, which the next refuses if it
    // went, and a live place for the id.
    let window = unsafe {
        let window = FindWindowExW(HWND_MESSAGE, null_mut(), CLASS, title.as_ptr());
        GetWindowThreadProcessId(window, &raw mut id);
        window
    };
    if window.is_null() || id == 0 {
        return Ok(None);
    }
    #[expect(unsafe_code, reason = "a call of Win32")]
    // SAFETY: it takes any number, and gives a handle to close.
    match owned(unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, id) }) {
        Ok(process) => Ok(Some((window, process, id))),
        Err(error) if is(&error, ERROR_ACCESS_DENIED) => Err(Alone::Refused),
        Err(_) => Ok(None),
    }
}

/// What `window` answers to `given`, within `left`.
fn send(window: HWND, given: &[u8], left: Duration) -> io::Result<usize> {
    let data = COPYDATASTRUCT {
        dwData: GIVEN,
        cbData: u32::try_from(given.len()).unwrap_or(u32::MAX),
        lpData: given.as_ptr().cast_mut().cast(),
    };
    let mut answer = 0;
    #[expect(unsafe_code, reason = "a call of Win32")]
    // SAFETY: a structure that says the bytes that it leads to, both live during the call, in which Windows copies them to the
    // other program, which only reads them; and a live place for the answer. The call may fail without an error: one from before is
    // put away first.
    let sent = unsafe {
        SetLastError(ERROR_SUCCESS);
        SendMessageTimeoutW(
            window,
            WM_COPYDATA,
            0,
            (&raw const data) as LPARAM,
            SMTO_ERRORONEXIT,
            // Zero may mean without end.
            wait_of(left).max(1),
            &raw mut answer,
        )
    };
    if sent == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(answer)
}

/// A start that waits for the program to take it, or that it took: told that the program is gone if nothing else is.
struct Asking {
    taken: OwnedHandle,
    gone: OwnedHandle,
    told: bool,
}

impl Asking {
    /// None where the start waits no more.
    fn of(name: &Identity, given: &Given) -> Option<Self> {
        let event = |answer| {
            let name = event_name(name, given.process, given.question, answer);
            #[expect(unsafe_code, reason = "a call of Win32")]
            // SAFETY: a wide string ended by a null, that outlives the call.
            owned(unsafe { OpenEventW(EVENT_MODIFY_STATE, 0, name.as_ptr()) }).ok()
        };
        Some(Self {
            taken: event(Answer::Taken)?,
            gone: event(Answer::Gone)?,
            told: false,
        })
    }

    fn tell(&mut self, answer: Answer) {
        self.told = true;
        let event = match answer {
            Answer::Taken => &self.taken,
            Answer::Gone => &self.gone,
        };
        #[expect(unsafe_code, reason = "a call of Win32")]
        // SAFETY: the live event's handle, opened to be set.
        let set = unsafe { SetEvent(event.as_raw_handle()) };
        if set == 0 {
            let error = io::Error::last_os_error();
            tracing::warn!(%error, "another start of the program is not answered: it runs too");
        }
    }
}

impl Drop for Asking {
    fn drop(&mut self) {
        if !self.told {
            self.tell(Answer::Gone);
        }
    }
}

struct Call {
    start: Start,
    until: u64,
    asking: Asking,
}

/// What the program and the thread that hears its other starts share.
struct Shared {
    name: Identity,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    waiting: VecDeque<Call>,
    waker: Option<Waker>,
    /// The program takes no more starts.
    closed: bool,
    /// The thread ended: no more start comes.
    over: bool,
}

impl State {
    /// Forgets the starts that wait no more: they run by themselves.
    fn leave_out_the_late(&mut self) {
        // The clock is read for a start alone.
        if !self.waiting.is_empty() {
            let now = moment();
            self.waiting.retain(|call| now < call.until);
        }
    }
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        // Nothing is left half done where a thread panics.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Takes what another start sent, `bytes`: what its window answers.
    fn hear(&self, bytes: &[u8]) -> usize {
        let Some(given) = Given::read(bytes) else {
            tracing::debug!("what another program sends as a start does not read");
            return REFUSED;
        };
        let folder = PathBuf::from(OsString::from_wide(&given.folder));
        let arguments = given.arguments.iter();
        let start = Start {
            arguments: arguments.map(|each| OsString::from_wide(each)).collect(),
            folder: Some(folder).filter(|folder| folder.is_absolute()),
            token: ActivationToken::none(),
        };
        let Some(asking) = Asking::of(&self.name, &given).filter(|_| start.is_bounded()) else {
            return REFUSED;
        };
        let waker = {
            let mut state = self.state();
            if state.closed {
                return CLOSED;
            }
            state.leave_out_the_late();
            let held: usize = state.waiting.iter().map(|call| call.start.cost()).sum();
            if held + start.cost() > WAITING {
                tracing::debug!("another start is refused: too many wait already");
                return REFUSED;
            }
            state.waiting.push_back(Call {
                start,
                until: given.until,
                asking,
            });
            state.waker.take()
        };
        // Once the state is free: a waker may look at it.
        if let Some(waker) = waker {
            waker.wake();
        }
        HELD
    }
}

/// The starts that the program took, which its loop answers once it goes on: a program that ends in the very turn where it took one
/// leaves it its place.
#[derive(Default)]
struct Took(RefCell<Vec<Asking>>);

impl Speaker for Took {
    fn has_to_speak(&self) -> bool {
        !self.0.borrow().is_empty()
    }

    fn speak(&self) {
        for mut asking in self.0.take() {
            asking.tell(Answer::Taken);
        }
    }
}

pub(crate) struct Starts {
    shared: Arc<Shared>,
    took: Rc<Took>,
    /// The window that hears the others, on its own thread.
    window: HWND,
    place: Place,
}

impl Starts {
    fn listen(system: &System, place: Place) -> io::Result<Self> {
        let shared = Arc::new(Shared {
            name: system.identity().clone(),
            state: Mutex::default(),
        });
        let (tell, told) = mpsc::sync_channel(1);
        thread::Builder::new()
            .name("uwui-one-instance".to_owned())
            .spawn({
                let shared = Arc::clone(&shared);
                move || {
                    let window = Window::open(&shared);
                    let handle = window.as_ref().map(|window| window.0.expose_provenance());
                    // None is left to hear it where the program's thread panicked.
                    let _ = tell.send(handle.map_err(|error| io::Error::from(error.kind())));
                    if let Ok(window) = window {
                        window.hear(&shared);
                    }
                }
            })?;
        let window = told
            .recv()
            .map_err(|_| io::Error::other("its thread ended"))??;
        let took = Rc::new(Took::default());
        system.heed(&took);
        Ok(Self {
            shared,
            took,
            window: std::ptr::with_exposed_provenance_mut(window),
            place,
        })
    }

    pub(crate) fn poll_next(&mut self, context: &mut Context<'_>) -> Poll<Option<Start>> {
        let mut state = self.shared.state();
        state.leave_out_the_late();
        if let Some(call) = state.waiting.pop_front() {
            self.took.0.borrow_mut().push(call.asking);
            return Poll::Ready(Some(call.start));
        }
        if state.over {
            return Poll::Ready(None);
        }
        state.waker = Some(context.waker().clone());
        Poll::Pending
    }
}

impl Drop for Starts {
    /// The program goes on without being the first, or ends: the starts that wait try again, and one takes its place.
    fn drop(&mut self) {
        let waiting = {
            let mut state = self.shared.state();
            state.closed = true;
            state.waker = None;
            std::mem::take(&mut state.waiting)
        };
        // Before the answers, so that the place is free as they come.
        self.place.give_up();
        drop(waiting);
        drop(self.took.0.take());
        #[expect(unsafe_code, reason = "a call of Win32")]
        // SAFETY: a message without content, to the window, or to one that went, which the call refuses. It wakes the thread, which
        // sees that it is to end.
        unsafe {
            PostMessageW(self.window, WM_NULL, 0, 0);
        }
    }
}

impl std::fmt::Debug for Starts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Starts")
            .field("waiting", &self.shared.state().waiting.len())
            .finish_non_exhaustive()
    }
}

thread_local! {
    /// What the window of this thread hears for.
    static HEARS: RefCell<Option<Arc<Shared>>> = const { RefCell::new(None) };
}

/// The window never shown, a message-only one: no list of the system's names it, and what Windows tells every window does not
/// wake it. Its thread alone has it, and destroys it.
struct Window(HWND);

impl Window {
    fn open(shared: &Arc<Shared>) -> io::Result<Self> {
        #[expect(unsafe_code, reason = "a call of Win32")]
        // SAFETY: no name: the program's own module, which stays.
        let module = unsafe { GetModuleHandleW(null()) };
        let class = WNDCLASSEXW {
            cbSize: u32::try_from(size_of::<WNDCLASSEXW>()).unwrap_or(u32::MAX),
            lpfnWndProc: Some(heard),
            hInstance: module,
            lpszClassName: CLASS,
            ..Default::default()
        };
        #[expect(unsafe_code, reason = "a call of Win32")]
        // SAFETY: a live structure whose size its field says, whose name is constant and whose function lives as long as the
        // program.
        let registered = unsafe { RegisterClassExW(&raw const class) };
        if registered == 0 {
            let error = io::Error::last_os_error();
            // By this crate, for a first that ended before in the same process.
            if !is(&error, ERROR_CLASS_ALREADY_EXISTS) {
                return Err(error);
            }
        }
        HEARS.set(Some(Arc::clone(shared)));
        let title = title_of(&shared.name);
        #[expect(unsafe_code, reason = "a call of Win32")]
        // SAFETY: the class registered above, and a wide string ended by a null, which the call copies.
        let window = unsafe {
            CreateWindowExW(
                0,
                CLASS,
                title.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                null_mut(),
                module,
                null(),
            )
        };
        if window.is_null() {
            return Err(io::Error::last_os_error());
        }
        Ok(Self(window))
    }

    /// Hears the other starts until the program takes no more.
    fn hear(self, shared: &Shared) {
        let _over = Over(shared);
        let mut message = MSG::default();
        while !shared.state().closed {
            #[expect(unsafe_code, reason = "a call of Win32")]
            // SAFETY: a live place for the message. The call hands the other starts' to `heard` by itself.
            let got = unsafe { GetMessageW(&raw mut message, null_mut(), 0, 0) };
            if got < 0 {
                let error = io::Error::last_os_error();
                tracing::warn!(%error, "the program hears its other starts no more");
                return;
            }
            // Another program may ask the thread to quit, which the program alone decides.
            if got > 0 {
                #[expect(unsafe_code, reason = "a call of Win32")]
                // SAFETY: the message that Windows just gave.
                unsafe {
                    DispatchMessageW(&raw const message);
                }
            }
        }
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        #[expect(unsafe_code, reason = "a call of Win32")]
        // SAFETY: the window that this thread made, destroyed once.
        unsafe {
            DestroyWindow(self.0);
        }
    }
}

/// Says that no more start comes as the thread ends, whatever ends it.
struct Over<'a>(&'a Shared);

impl Drop for Over<'_> {
    fn drop(&mut self) {
        let waker = {
            let mut state = self.0.state();
            state.over = true;
            state.waker.take()
        };
        if let Some(waker) = waker {
            waker.wake();
        }
    }
}

/// What Windows calls for each message to the window, on its thread.
#[expect(unsafe_code, reason = "a function that Windows calls")]
extern "system" fn heard(window: HWND, message: u32, wide: WPARAM, long: LPARAM) -> LRESULT {
    match message {
        WM_COPYDATA => {
            let data: *const COPYDATASTRUCT =
                std::ptr::with_exposed_provenance(long.cast_unsigned());
            // SAFETY: Windows gives this message only by a call that waits for its answer, and leads to its copy of the other
            // program's structure, or to nothing.
            let bytes = unsafe { data.as_ref() }.and_then(|data| {
                let length = usize::try_from(data.cbData).ok()?;
                let ours = data.dwData == GIVEN && length <= LONGEST_GIVEN;
                // SAFETY: as above, for the bytes that the structure says, which are not null.
                (ours && !data.lpData.is_null())
                    .then(|| unsafe { std::slice::from_raw_parts(data.lpData.cast(), length) })
            });
            let answer = bytes.map_or(REFUSED, |bytes| {
                HEARS
                    .with_borrow(|hears| hears.as_ref().map_or(CLOSED, |shared| shared.hear(bytes)))
            });
            answer.cast_signed()
        }
        // Any program may ask it: the first alone ends it.
        WM_CLOSE => 0,
        // SAFETY: what Windows gave this function, whole.
        _ => unsafe { DefWindowProcW(window, message, wide, long) },
    }
}

#[cfg(test)]
mod tests;
