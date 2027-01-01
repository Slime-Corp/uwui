//! The example's `tell`: a notification of Windows' that the person presses names its button, and brings the window to the front
//! from behind another program's; one replaced keeps its place, and none outlives the example but for one killed, whose next start
//! takes it back.

use windows::UI::Notifications::{ToastNotificationManager, ToastNotificationMode};
use windows::core::HSTRING;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

use super::screen_readers::Client;
use super::{
    Cover, Duration, Example, FOREGROUND, Instant, Keys, SCAN_ESCAPE, SCAN_WINDOWS, bounds, click,
    move_mouse, window_of, within,
};

/// The example's name for Windows.
const NAME: &str = "dev.uwui.Application";

/// Has the test turn off "do not disturb", which GitHub's machines have on and under which no banner shows.
const SETS_QUIET: &str = "UWUI_TEST_SETS_DO_NOT_DISTURB";

const SCAN_N: u16 = 0x31;

/// How long Windows may take to show a program's first notification, its shell on two processors.
const SHOWS: Duration = Duration::from_secs(30);

/// How long a banner is looked for: a little longer than it shows.
const BANNER: Duration = Duration::from_secs(8);

fn disturbs() -> bool {
    let mode = ToastNotificationManager::GetDefault().and_then(|mine| mine.NotificationMode());
    mode.is_ok_and(|mode| mode == ToastNotificationMode::Unrestricted)
}

/// Whether banners show, once "do not disturb" is turned off where the test may.
fn banners(client: &Client) -> bool {
    if disturbs() {
        return true;
    }
    if std::env::var_os(SETS_QUIET).is_none() {
        println!(
            "notification: \"do not disturb\" is on, and {SETS_QUIET} does not let the test turn it off"
        );
        return false;
    }
    opens_the_centre();
    presses_the_bell(client);
    assert!(within(FOREGROUND, disturbs), "the bell changes nothing");
    Keys::default().tap(SCAN_ESCAPE);
    true
}

/// Opens the notification centre, as a person does by the keyboard.
fn opens_the_centre() {
    let mut keys = Keys::default();
    keys.press(SCAN_WINDOWS);
    keys.tap(SCAN_N);
    keys.release(SCAN_WINDOWS);
}

/// Turns "do not disturb" on or off in the notification centre.
fn presses_the_bell(client: &Client) {
    // Beside the bell, a text says the same in other letters.
    let bell = client.on_screen(SHOWS, |name, _| name == "Do Not Disturb");
    presses(bell.expect("a bell"));
}

fn presses(at: [i32; 2]) {
    move_mouse(at);
    std::thread::sleep(Duration::from_millis(200));
    click();
}

/// The titles of the example's notifications that Windows holds.
fn held() -> usize {
    let held = ToastNotificationManager::History()
        .and_then(|all| all.GetHistoryWithId(&HSTRING::from(NAME)))
        .and_then(|all| all.Size())
        .expect("Windows' history");
    usize::try_from(held).expect("a few")
}

fn holds(count: usize) -> bool {
    within(FOREGROUND, || held() == count)
}

/// Finds the example at rest: a whole watch of ten seconds without a wake-up, of three at most. Another is made only where threads
/// without a name ran, Windows' own, which end what a press or a reading of the screen began: each of the example's has one.
fn rests(example: &Example, when: &str) {
    for watch in 1..=3 {
        let Err(woke) = example.at_rest() else {
            return;
        };
        // Before the threads that ended, which are named too.
        let ran = woke.split(", threads ended").next().unwrap_or_default();
        let [all, unnamed] = [" cycles\"", "\\\"?\\\" from "].map(|each| ran.matches(each).count());
        assert!(
            watch < 3 && all > 0 && all == unnamed,
            "{when}, the example wakes at rest: {woke}"
        );
        println!("notification: {when}, Windows' threads ran in the example: {woke}");
    }
}

/// The files of the example's images.
fn images() -> usize {
    let all = std::env::temp_dir().join(format!("uwui-notifications.{NAME}"));
    let folders = std::fs::read_dir(all).into_iter().flatten().flatten();
    let files = folders.flat_map(|each| std::fs::read_dir(each.path()).into_iter().flatten());
    let images = files
        .flatten()
        .filter(|each| each.path().extension().is_some_and(|kind| kind == "bmp"));
    images.count()
}

fn next(example: &Example) -> String {
    let line = example.lines.recv_timeout(SHOWS);
    line.expect("the example says something")
}

/// Whether `window` comes to the front.
fn front(window: HWND) -> bool {
    // SAFETY: a plain read.
    within(FOREGROUND, || unsafe { GetForegroundWindow() } == window)
}

#[test]
fn a_notification_pressed_names_its_button_and_brings_the_window_to_the_front() {
    let client = Client::new();
    let shows = banners(&client);
    let mut example = Example::start("notification", &["--commands"]);
    let window = window_of(example.pid());
    let begun = Instant::now();
    example.command("tell list Keep the list?", "telling of list");
    assert_eq!(next(&example), "told of list");
    println!(
        "notification: Windows has the first in {:?}",
        begun.elapsed()
    );
    assert!(holds(1), "Windows holds {}", held());
    let begun = Instant::now();
    example.command("tell list Remove the list?", "telling of list");
    assert_eq!(next(&example), "told of list");
    println!(
        "notification: Windows has the next in {:?}",
        begun.elapsed()
    );
    assert!(holds(1), "one replaced keeps its place: {}", held());
    assert!(within(FOREGROUND, || images() == 1), "{} images", images());

    if shows {
        // Pressed while another program's window has the keyboard, over the example's.
        let [left, top, right, bottom] = bounds(window);
        let other = Cover::over([left + 40, top + 40, right, bottom]);
        other.takes_the_front();
        move_mouse([(left + right) / 2, (top + bottom) / 2]);
        click();
        assert!(front(other.hwnd()), "the other window is not in front");
        let pid = example.pid();
        // A banner leaves after some seconds, which a busy machine takes to look over its screen: another comes then.
        let mut button = Err(Vec::new());
        for _ in 0..4 {
            example.command("tell list Remove it?", "telling of list");
            assert_eq!(next(&example), "told of list");
            // Its title first: the banner of the one before may still be leaving.
            let shown = |wanted: &str| {
                client.on_screen(BANNER, |name, process| name == wanted && process != pid)
            };
            button = shown("Remove it?").and_then(|_| shown("Remove"));
            if button.is_ok() {
                break;
            }
        }
        presses(button.expect("a banner with the button"));
        assert_eq!(next(&example), "pressed remove of list");
        assert!(front(window), "the window stays behind");
        println!("notification: a press on its button brings the window to the front");
    } else {
        example.command("untell list", "telling of list no more");
    }
    assert!(holds(0), "Windows still holds {}", held());
    assert!(within(FOREGROUND, || images() == 0), "{} images", images());

    rests(&example, "once its notifications are gone");
    // Its thread sleeps while one shows too.
    example.command("tell other Still there?", "telling of other");
    assert_eq!(next(&example), "told of other");
    rests(&example, "while its notification shows");
    example.close();
    let (success, rest) = example.ended();
    assert!(success, "{rest:?}");
    assert!(holds(0), "{} outlive the example", held());
    assert_eq!(images(), 0, "an image outlives the example");

    // Killed, it leaves its own, which the next start takes back with its image.
    let mut killed = Example::start("notification-killed", &["--commands"]);
    killed.command("tell left Anybody?", "telling of left");
    assert_eq!(next(&killed), "told of left");
    drop(killed);
    assert!(holds(1), "Windows holds {}", held());
    assert_eq!(images(), 1, "nothing is left to take back");
    let mut later = Example::start("notification-later", &["--commands"]);
    later.command("tell mine Here", "telling of mine");
    assert_eq!(next(&later), "told of mine");
    assert!(holds(1), "what was left stays: Windows holds {}", held());
    assert_eq!(images(), 1, "an image that was left stays");
    later.command("untell mine", "telling of mine no more");
    assert!(holds(0), "Windows still holds {}", held());
}

/// Windows' service of notifications starts again as "do not disturb" changes: what showed stays in the centre, and its event is lost.
#[test]
fn a_notification_is_pressed_in_the_centre_once_do_not_disturb_changed() {
    let client = Client::new();
    if std::env::var_os(SETS_QUIET).is_none() || !banners(&client) {
        println!("notification: {SETS_QUIET} does not let the test change \"do not disturb\"");
        return;
    }
    let mut example = Example::start("notification-centre", &["--commands"]);
    let (window, pid) = (window_of(example.pid()), example.pid());
    example.command("tell list Still there?", "telling of list");
    assert_eq!(next(&example), "told of list");
    let serves =
        || ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(NAME)).is_ok();
    opens_the_centre();
    let mut started_again = false;
    for quiet in [true, false] {
        presses_the_bell(&client);
        // It ends a moment after. While it does, the mode asked waits for it.
        started_again |= within(Duration::from_secs(3), || !serves());
        assert!(
            within(SHOWS, serves),
            "Windows' notifications do not come back"
        );
        assert!(
            within(FOREGROUND, || disturbs() != quiet),
            "the bell changes nothing"
        );
    }
    assert!(
        started_again,
        "Windows' notifications did not start again: nothing is tried here"
    );
    let shown = client.on_screen(SHOWS, |name, process| {
        name == "Still there?" && process != pid
    });
    let shown = shown.unwrap_or_else(|names| {
        println!("the screen shows {names:?}");
        panic!(
            "the notification is not in the centre: Windows holds {}",
            held()
        )
    });
    presses(shown);
    assert_eq!(next(&example), "pressed list");
    assert!(front(window), "the window stays behind");
    assert!(holds(0), "Windows still holds {}", held());
}
