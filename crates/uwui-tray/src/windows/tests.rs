use std::time::Instant;

use uwui_system::{Identity, LeadsBack};

use super::*;
use crate::{Entry, Tray};

/// Far above what Windows takes: a test that waits this long has failed.
const PATIENCE: Duration = Duration::from_secs(20);

fn image(side: u32) -> Image {
    let pixels = [1, 2, 3, 4].repeat((side * side) as usize);
    Image::new(side, side, pixels).expect("an image")
}

#[test]
fn the_image_nearest_to_what_the_taskbar_shows_is_taken() {
    let images = [32, 16, 48, 24].map(image);
    let nearest = |side| nearest(&images, side).map(Image::width);
    for (side, taken) in [(8, 16), (16, 16), (20, 24), (32, 32), (40, 48), (64, 48)] {
        assert_eq!(nearest(side), Some(taken), "{side}");
    }
}

#[test]
fn an_image_is_written_with_its_opacity_and_a_mask_in_whole_words() {
    // Seventeen pixels a row: one more than a word holds.
    let mut pixels = [10, 20, 30, 255].repeat(34);
    for hidden in [0, 16, 17 + 8] {
        pixels[hidden * 4 + 3] = 0;
    }
    let image = Image::new(17, 2, pixels).expect("an image");
    let (mask, colours) = planes(&image);
    assert_eq!(mask, [0x80, 0, 0x80, 0, 0, 0x80, 0, 0]);
    assert_eq!(colours.len(), 17 * 2 * 4);
    assert_eq!(colours[..8], [30, 20, 10, 0, 30, 20, 10, 255]);
}

#[test]
fn what_windows_tells_of_the_icon_reads_as_it_writes_it() {
    let told = |event: u32, number: u32, x: i16, y: i16| {
        let place = u32::from(x.cast_unsigned()) | u32::from(y.cast_unsigned()) << 16;
        let event = event | number << 16;
        read(place as WPARAM, event as LPARAM)
    };
    assert_eq!(told(NIN_SELECT, NUMBER, 5, 6), Some(Heard::Pressed));
    assert_eq!(told(NIN_KEYSELECT, NUMBER, 5, 6), Some(Heard::Pressed));
    let menu = told(WM_CONTEXTMENU, NUMBER, -1200, 700);
    assert_eq!(menu, Some(Heard::Menu(-1200, 700)));
    assert_eq!(told(NIN_SELECT, NUMBER + 1, 5, 6), None);
    assert_eq!(told(WM_NULL, NUMBER, 5, 6), None);
}

#[test]
fn few_messages_wait_while_a_menu_holds_the_thread() {
    let mut heard = Vec::new();
    for turn in 0..100 {
        for each in [
            Heard::Changed,
            Heard::Pressed,
            Heard::Menu(turn, 0),
            Heard::Taskbar,
            Heard::Again,
        ] {
            keep(&mut heard, each);
        }
    }
    let of = |kind: fn(&Heard) -> bool| heard.iter().filter(|each| kind(each)).count();
    assert_eq!(of(|each| *each == Heard::Pressed), MOST);
    assert_eq!(of(|each| matches!(each, Heard::Menu(..))), 1);
    assert!(heard.contains(&Heard::Menu(99, 0)), "the last place");
    assert_eq!(heard.len(), MOST + 4);
}

#[test]
fn a_label_underlines_nothing() {
    let read = String::from_utf16(&written("Notes & more")).expect("a text");
    assert_eq!(read, "Notes && more\0");
}

/// On the real taskbar, where there is one: what the icon looks like and its presses are tried by the host's tests.
#[test]
fn the_icon_is_given_to_the_taskbar_changed_hidden_and_taken_back() {
    let identity = Identity::new("org.example.TrayTest").expect("an identity");
    let system = System::new(identity);
    let tray = Tray::new(&system, "Test");
    let icon = |name: &str| Icon::new(image(16)).entry(Entry::new(name, name));
    let shown = |shown: bool| {
        let limit = Instant::now() + PATIENCE;
        while tray.is_shown() != shown {
            assert!(Instant::now() < limit, "the icon is never shown: {shown}");
            thread::sleep(Duration::from_millis(5));
        }
    };
    #[expect(unsafe_code, reason = "a call of Win32")]
    // SAFETY: a constant text ended by a null.
    let has_a_taskbar = unsafe { !FindWindowW(TASKBAR, null()).is_null() };
    assert!(has_a_taskbar, "the machine shows no taskbar to try");

    tray.show(icon("a")).expect("a good icon");
    shown(true);
    assert_eq!(system.leads_back(), LeadsBack::Yes);
    for name in ["b", "c"] {
        tray.show(icon(name)).expect("a good icon");
    }
    tray.hide();
    assert!(!tray.is_shown());
    assert_eq!(system.leads_back(), LeadsBack::No);
    tray.show(icon("d")).expect("a good icon");
    shown(true);

    let begun = Instant::now();
    drop(tray);
    assert!(begun.elapsed() < PARTING, "its thread is late to end");
    assert_eq!(system.leads_back(), LeadsBack::No);
}
