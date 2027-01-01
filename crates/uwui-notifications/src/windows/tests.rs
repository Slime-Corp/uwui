//! What the crate tells Windows and hears of it, without Windows: its toasts are shown, and pressed, by the tests of uwui's host.

use std::cell::{Cell, RefCell};
use std::fs;
use std::pin::pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::task::Wake;

use uwui_system::Answer;
use windows::Win32::Foundation::E_ACCESSDENIED;

use super::board::{Images, bitmap, pressed_of, written};
use super::*;
use crate::{Image, Notification, Notifications};

/// A program whose thread that shows is played by the test.
fn stage() -> Notifications {
    let system = System::new(Identity::new("org.example.Notes").expect("an identity"));
    let notifications = Notifications::new(&system, "Notes");
    notifications.0.shared.lock().runs = true;
    notifications
}

fn note(title: &str) -> Notification {
    Notification::new(title).button("yes", "Yes")
}

/// What the thread is to show, taken as shown: its title, its place and which one it is.
fn shows(notifications: &Notifications) -> Option<(String, u32, u64)> {
    match notifications.0.shared.lock().todo() {
        Some(Todo::Show {
            place,
            ask,
            asked,
            mut promise,
        }) => {
            // Told once the state is free, as the thread does.
            promise.tell(Ok(()));
            Some((asked.title, place, ask, promise))
        }
        _ => None,
    }
    .map(|(title, place, ask, _promise)| (title, place, ask))
}

fn removes(notifications: &Notifications) -> Option<u32> {
    match notifications.0.shared.lock().todo() {
        Some(Todo::Remove(place)) => Some(place),
        _ => None,
    }
}

fn pressed(notifications: &Notifications) -> Option<Press> {
    let mut context = Context::from_waker(Waker::noop());
    match pin!(notifications.pressed()).poll(&mut context) {
        Poll::Ready(press) => Some(press),
        Poll::Pending => None,
    }
}

fn given(answer: Answer<Shown>) -> Option<Shown> {
    let mut context = Context::from_waker(Waker::noop());
    match pin!(answer).poll(&mut context) {
        Poll::Ready(given) => Some(given),
        Poll::Pending => None,
    }
}

/// The thread ends, so that the program does not wait for it.
fn over(notifications: &Notifications) {
    notifications.0.shared.end(|| NotificationError::Gone);
}

#[test]
fn a_press_names_its_notification_and_its_button_and_ends_it() {
    let notifications = stage();
    let answer = notifications.show("list", note("Keep it?").button("no", "No"));
    let (title, place, ask) = shows(&notifications).expect("one to show");
    assert_eq!((&*title, place), ("Keep it?", 1));
    assert!(matches!(given(answer), Some(Ok(()))));
    let shared = &notifications.0.shared;
    shared.press(ask, "2");
    shared.press(ask, "yes");
    assert_eq!(pressed(&notifications), None, "it has no such button");
    shared.press(ask, "1");
    shared.press(ask, "1");
    let press = pressed(&notifications).expect("a press");
    assert_eq!((press.notification(), press.button()), ("list", Some("no")));
    assert_eq!(pressed(&notifications), None, "pressed once");
    assert_eq!(removes(&notifications), Some(1));

    let _answer = notifications.show("list", note("Again?"));
    let (_, place, ask) = shows(&notifications).expect("one to show");
    assert_eq!(place, 2, "another place: the former is on its way out");
    shared.press(ask, "");
    let press = pressed(&notifications).expect("a press");
    assert_eq!((press.notification(), press.button()), ("list", None));
    over(&notifications);
}

#[test]
fn a_button_goes_before_its_notification_which_windows_may_tell_of_first() {
    let notifications = stage();
    let shared = &notifications.0.shared;
    let ask = |title| {
        let _ = removes(&notifications);
        let _answer = notifications.show("list", note(title));
        shows(&notifications).expect("one to show").2
    };
    // Windows tells of `key`: whether the press waits, which it does until what comes with it is dropped.
    let tells = |ask, key| {
        let (held, until) = mpsc::channel::<()>();
        let (begins, begun) = mpsc::channel();
        let wait = move || {
            let _ = begins.send(());
            let _ = until.recv();
        };
        shared.pressed(ask, key, wait, || {});
        // An error once `wait` is dropped without a call.
        (begun.recv().is_ok(), held)
    };
    // Each press that waits holds the state.
    let all_told = || {
        while Arc::strong_count(shared) > 1 {
            thread::sleep(Duration::from_millis(1));
        }
    };
    let button = || pressed(&notifications).map(|press| press.button().map(str::to_owned));

    // Twice each, as Windows tells of them: to the class and by the event.
    for (keys, first_waits) in [(["", "0", "0", ""], true), (["0", "", "", "0"], false)] {
        let ask = ask("Its button");
        let held = keys.map(|key| tells(ask, key));
        let waits = held.each_ref().map(|(waits, _)| *waits);
        assert_eq!(waits, [first_waits, false, false, false], "{keys:?}");
        assert_eq!(button(), Some(Some("yes".to_owned())), "{keys:?}");
        drop(held);
        all_told();
        assert_eq!(button(), None, "pressed once");
    }

    // Itself alone, which Windows says is gone meanwhile.
    let alone = ask("Itself");
    let held = ["", ""].map(|key| tells(alone, key));
    shared.leave(alone);
    assert_eq!(button(), None, "its button may come");
    drop(held);
    all_told();
    assert_eq!(button(), Some(None));
    assert_eq!(button(), None, "pressed once");

    let former = ask("Replaced while its press waits");
    let held = tells(former, "");
    let _answer = notifications.show("list", note("Another"));
    drop(held);
    all_told();
    assert_eq!(button(), None, "the person saw another");
    let (_, _, another) = shows(&notifications).expect("one to show");
    drop(tells(another, ""));
    all_told();
    assert_eq!(button(), Some(None), "another, pressed too");

    // Without a button, there is nothing to wait for.
    let _ = removes(&notifications);
    let _answer = notifications.show("list", Notification::new("Saved"));
    let (_, _, saved) = shows(&notifications).expect("one to show");
    assert!(!tells(saved, "").0);
    assert_eq!(button(), Some(None));

    // One that is pressed neither gives way, though the oldest, nor has another give way.
    let oldest = ask("The oldest");
    let held = tells(oldest, "");
    for each in 0..=MOST {
        let _answer = notifications.show(each.to_string(), note("more"));
        let first = shared.lock().live[1].name.clone();
        assert_eq!(first, if each < MOST { "0" } else { "1" });
    }
    drop(held);
    all_told();
    assert_eq!(button(), Some(None), "pressed before it had to give way");
    over(&notifications);
}

#[test]
fn one_replaced_keeps_its_place_and_no_press_of_the_former_counts() {
    let notifications = stage();
    let shared = &notifications.0.shared;
    let _answer = notifications.show("run", note("Run ls?"));
    let (_, place, former) = shows(&notifications).expect("one to show");
    // Heard, and not taken by the program before it asks something else.
    shared.press(former, "0");
    let second = notifications.show("run", note("Run mv?"));
    assert_eq!(pressed(&notifications), None);
    assert_eq!(removes(&notifications), Some(place));
    // Another before the thread took it: the last alone shows.
    let third = notifications.show("run", note("Run rm?"));
    assert!(matches!(given(second), Some(Ok(()))));
    let (title, place, former) = shows(&notifications).expect("one to show");
    assert_eq!((&*title, place), ("Run rm?", 2));
    assert!(matches!(given(third), Some(Ok(()))));

    let _answer = notifications.show("run", note("Run cat?"));
    shared.press(former, "0");
    assert_eq!(pressed(&notifications), None, "the person saw another");
    let (title, place, ask) = shows(&notifications).expect("one to show");
    assert_eq!((&*title, place), ("Run cat?", 2));
    shared.press(former, "0");
    shared.leave(former);
    assert_eq!(pressed(&notifications), None);
    shared.press(ask, "0");
    assert!(pressed(&notifications).is_some());
    over(&notifications);
}

#[test]
fn one_withdrawn_or_closed_by_the_person_is_taken_back() {
    let notifications = stage();
    let shared = &notifications.0.shared;
    // Before the thread took it: Windows never had it.
    let answer = notifications.show("a", note("A"));
    notifications.withdraw("a");
    assert!(matches!(given(answer), Some(Ok(()))));
    assert!(shared.lock().todo().is_none());

    let _answer = notifications.show("a", note("A"));
    let (_, place, ask) = shows(&notifications).expect("one to show");
    shared.press(ask, "0");
    notifications.withdraw("a");
    assert_eq!(pressed(&notifications), None, "withdrawn since");
    assert_eq!(removes(&notifications), Some(place));

    let _answer = notifications.show("a", note("A"));
    let (_, place, ask) = shows(&notifications).expect("one to show");
    shared.leave(ask);
    assert_eq!(removes(&notifications), Some(place));
    shared.press(ask, "0");
    assert_eq!(pressed(&notifications), None);
    assert!(shared.lock().todo().is_none());
    over(&notifications);
}

#[test]
fn the_oldest_gives_way_and_a_system_that_hangs_is_owed_no_more() {
    let notifications = stage();
    let _answer = notifications.show("0", note("0"));
    let (_, first, _) = shows(&notifications).expect("one to show");
    let mut answers: Vec<_> = (1..5 * MOST)
        .map(|each| notifications.show(each.to_string(), note("more")))
        .collect();
    assert_eq!(notifications.0.shared.lock().live.len(), MOST);
    let last = answers.pop().expect("the last");
    assert!(given(last).is_none(), "it waits");
    let gave_way = answers.swap_remove(0);
    assert!(matches!(given(gave_way), Some(Ok(()))));
    assert_eq!(removes(&notifications), Some(first));
    let shown = std::iter::from_fn(|| shows(&notifications)).count();
    assert_eq!(shown, MOST);
    over(&notifications);
}

#[test]
fn of_the_presses_that_nobody_takes_the_last_wait() {
    let notifications = stage();
    for each in 0..=MOST {
        let _answer = notifications.show(each.to_string(), note("more"));
        let (_, _, ask) = shows(&notifications).expect("one to show");
        notifications.0.shared.press(ask, "");
        assert!(removes(&notifications).is_some());
    }
    let press = pressed(&notifications).expect("a press");
    assert_eq!(press.notification(), "1");
    over(&notifications);
}

/// Asks again of the program as it is woken, as a task may that runs at once.
struct Asks(Arc<Shared>, AtomicUsize);

impl Wake for Asks {
    fn wake(self: Arc<Self>) {
        let state = self.0.state.try_lock();
        assert!(state.is_ok(), "woken while the state is held");
        self.1.fetch_add(1, Ordering::Relaxed);
    }
}

#[test]
fn who_waits_is_woken_once_the_state_is_free() {
    let notifications = stage();
    let shared = &notifications.0.shared;
    let wakes = Arc::new(Asks(Arc::clone(shared), AtomicUsize::new(0)));
    let waker = Waker::from(Arc::clone(&wakes));
    let mut context = Context::from_waker(&waker);
    let count = || wakes.1.load(Ordering::Relaxed);

    let mut press = pin!(notifications.pressed());
    assert!(press.as_mut().poll(&mut context).is_pending());
    let _answer = notifications.show("a", note("A"));
    let (_, _, ask) = shows(&notifications).expect("one to show");
    shared.press(ask, "");
    assert_eq!(count(), 1);
    assert!(press.as_mut().poll(&mut context).is_ready());

    for gives_way in [
        |all: &Notifications| drop(all.show("b", note("C"))),
        |all: &Notifications| all.withdraw("b"),
        |all: &Notifications| over(all),
    ] {
        let mut answer = pin!(notifications.show("b", note("B")));
        assert!(answer.as_mut().poll(&mut context).is_pending());
        let before = count();
        gives_way(&notifications);
        assert_eq!(count(), before + 1);
        assert!(answer.as_mut().poll(&mut context).is_ready());
    }
}

#[test]
fn a_thread_that_is_no_more_leaves_nobody_waiting() {
    let notifications = stage();
    let answer = notifications.show("a", note("A"));
    over(&notifications);
    assert!(matches!(given(answer), Some(Err(NotificationError::Gone))));
    assert!(
        !notifications.0.shared.lock().runs,
        "the next starts another"
    );
}

#[test]
fn what_gives_way_while_windows_is_asked_is_not_shown() {
    let notifications = stage();
    let shared = Arc::clone(&notifications.0.shared);
    let starts = || windows::core::Error::from_hresult(WPN_E_PLATFORM_UNAVAILABLE);
    let ask = |title| {
        // The one before is taken back first.
        let _ = removes(&notifications);
        let _answer = notifications.show("a", note(title));
        shows(&notifications).expect("one to show").2
    };
    let mut board = Some(());

    let first = ask("Withdrawn while Windows' notifications start");
    let mut asked = 0;
    let given = shared.give(
        first,
        &mut None,
        &mut board,
        || Ok(()),
        |()| {
            asked += 1;
            notifications.withdraw("a");
            Err(starts())
        },
    );
    assert_eq!((given, asked), (Ok(()), 1));

    let second = ask("Withdrawn during the program's first call");
    let open = || {
        notifications.withdraw("a");
        Ok(())
    };
    let given = shared.give(second, &mut None, &mut None, open, |()| {
        panic!("it shows for an instant")
    });
    assert_eq!(given, Ok(()));

    let refused = ask("Withdrawn as Windows refuses it");
    let given = shared.give(
        refused,
        &mut None,
        &mut board,
        || Ok(()),
        |()| {
            notifications.withdraw("a");
            Err(windows::core::Error::from_hresult(E_ACCESSDENIED))
        },
    );
    assert_eq!(given, Ok(()), "nobody waits for it");

    let third = ask("Still to show");
    let mut shown = 0;
    let mut absent = Some(Instant::now());
    let given = shared.give(
        third,
        &mut absent,
        &mut board,
        || Ok(()),
        |()| {
            shown += 1;
            Ok(())
        },
    );
    assert_eq!((given, shown), (Ok(()), 1));
    assert!(absent.is_none(), "Windows took it");
}

#[test]
fn windows_is_asked_again_while_its_notifications_start_and_no_longer() {
    let shared = Shared::default();
    let starts = || windows::core::Error::from_hresult(WPN_E_PLATFORM_UNAVAILABLE);
    let mut absent = None;
    let mut asked = 0;
    let answer = shared.insist(&mut absent, || {
        asked += 1;
        if asked < 3 { Err(starts()) } else { Ok(asked) }
    });
    assert_eq!(answer.ok(), Some(3));
    assert!(
        absent.is_some(),
        "what waits meanwhile does not wait as long again"
    );

    // Any other refusal is an answer.
    let refused = windows::core::Error::from_hresult(E_ACCESSDENIED);
    let mut asked = 0;
    let answer = shared.insist(&mut absent, || {
        asked += 1;
        Err::<(), _>(refused.clone())
    });
    assert_eq!((answer.err(), asked), (Some(refused), 1));

    // Without them for long, each of those that waited asks once.
    let mut absent = Instant::now().checked_sub(STARTING);
    assert!(absent.is_some(), "the machine started long ago");
    for _ in 0..2 {
        let mut asked = 0;
        let answer = shared.insist(&mut absent, || {
            asked += 1;
            Err::<(), _>(starts())
        });
        assert_eq!((answer.err(), asked), (Some(starts()), 1));
    }

    // A program that ends does not wait for them.
    shared.lock().closed = true;
    let mut asked = 0;
    let answer = shared.insist(&mut None, || {
        asked += 1;
        Err::<(), _>(starts())
    });
    assert_eq!((answer.err(), asked), (Some(starts()), 1));
}

#[test]
fn a_program_without_a_system_shows_nothing() {
    let identity = Identity::new("org.example.Notes").expect("an identity");
    let notifications = Notifications::new(&System::absent(identity), "Notes");
    let answer = notifications.show("a", note("A"));
    assert!(matches!(
        given(answer),
        Some(Err(NotificationError::Unavailable))
    ));
    assert!(!notifications.0.shared.lock().runs);
}

#[test]
fn what_windows_reads_says_what_the_program_gave() {
    let asked = Notification::new("Delete <the list>?")
        .text("Milk & \"bread\"\nand more")
        .button("keep", "Keep \"it\"")
        .button("go", "Go")
        .asked()
        .expect("a good one");
    assert_eq!(
        written(
            &asked,
            Some(std::path::Path::new(r"C:\a & b\é.bmp")),
            "7-0 12"
        ),
        concat!(
            r#"<toast launch="7-0 12"><visual><binding template="ToastGeneric">"#,
            "<text>Delete &lt;the list&gt;?</text><text>Milk &amp; &quot;bread&quot;\nand more</text>",
            r#"<image placement="appLogoOverride" src="C:\a &amp; b\é.bmp"/>"#,
            r#"</binding></visual><actions><action content="Keep &quot;it&quot;" arguments="7-0 12 0"/>"#,
            r#"<action content="Go" arguments="7-0 12 1"/></actions></toast>"#
        )
    );
}

#[test]
fn a_press_is_read_as_it_was_written_and_that_of_another_start_is_left_out() {
    assert_eq!(pressed_of("7-0", "7-0 12"), Some((12, "")));
    assert_eq!(pressed_of("7-0", "7-0 12 1"), Some((12, "1")));
    for other in [
        "", "7-0", "7-0 ", "7-01 12", "7-1 12", "17-0 12", "7-0 x 1", "7-0  1",
    ] {
        assert_eq!(pressed_of("7-0", other), None, "{other:?}");
    }
}

#[test]
fn a_program_has_the_same_class_in_each_of_its_starts() {
    let of = |name| super::class::of(&Identity::new(name).expect("an identity"));
    // Kept as it is: a start of an older version, which shares the registry's key, registers it too.
    assert_eq!(
        format!("{:?}", of("org.example.Notes")),
        "8BEC4D3E-99B8-8E59-9979-8F8B425B6383"
    );
    assert_ne!(of("org.example.Notes"), of("org.example.Notes2"));
}

#[test]
fn an_image_is_written_from_its_top_with_its_opacity() {
    let image = Image::new(1, 2, [1, 2, 3, 4, 5, 6, 7, 8]).expect("an image");
    let file = bitmap(&image);
    let word = |at: usize| u32::from_le_bytes(file[at..at + 4].try_into().expect("four bytes"));
    assert_eq!(&file[..2], b"BM");
    // The whole, where the pixels begin, the header's length, its sides, its planes and bits, its kind, the pixels' length.
    let said = [2, 10, 14, 18, 22, 26, 30, 34].map(word);
    assert_eq!(said, [146, 138, 124, 1, u32::MAX - 1, 0x0020_0001, 3, 8]);
    assert_eq!(
        [54, 58, 62, 66].map(word),
        [0xff_0000, 0xff00, 0xff, 0xff00_0000]
    );
    assert_eq!(word(70), 0x7352_4742);
    assert_eq!(&file[138..], [3, 2, 1, 4, 7, 6, 5, 8]);
}

#[test]
fn the_images_of_a_start_that_ended_badly_go_and_those_of_one_that_runs_stay() {
    let all = std::env::temp_dir().join(format!("uwui-notifications-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&all);
    // Killed: their files are held no more. The second was killed before its folder was made.
    fs::create_dir_all(all.join("1-0")).expect("a folder");
    fs::write(all.join("1-0.held"), "").expect("a file");
    fs::write(all.join("1-0/7.bmp"), "").expect("a file");
    fs::write(all.join("1-1.held"), "").expect("a file");
    // Not one of ours: it would name the folder above.
    fs::write(all.join("...held"), "").expect("a file");
    let left = RefCell::new(Vec::new());
    let gone = Cell::new(false);
    let open = |mine: &str| {
        let tell = |each: &str| {
            left.borrow_mut().push(each.to_owned());
            gone.get()
        };
        Images::open(&all, mine, tell).expect("a folder")
    };
    let told = || {
        let mut left = left.take();
        left.sort();
        left
    };
    // Windows did not take their notifications back: they wait for the next start.
    let first = open("2-0");
    assert_eq!(told(), ["1-0", "1-1"]);
    assert!(all.join("1-0/7.bmp").exists());
    gone.set(true);
    let second = open("2-1");
    assert_eq!(told(), ["1-0", "1-1"]);
    assert!(!all.join("1-0").exists());
    let mut third = open("2-2");
    assert!(told().is_empty(), "one that runs is left alone");
    assert!(all.join("2-0").exists());
    drop((first, second));
    // Its notifications could not be withdrawn: the next start takes them back.
    third.stays = true;
    drop(third);
    assert!(all.join("2-2").exists());
    drop(open("2-3"));
    assert_eq!(told(), ["2-2"]);
    let rest = fs::read_dir(&all).expect("the folder").count();
    assert_eq!(rest, 1, "the file that is not ours");
    let _ = fs::remove_dir_all(&all);
}
