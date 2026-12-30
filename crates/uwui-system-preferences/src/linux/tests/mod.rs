//! The reader against a desktop of the tests' own ([`desktop`]), and with none.

mod desktop;

use std::os::unix::net::UnixListener;

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use uwui_dbus::{BUS_INTERFACE, BUS_NAME, BUS_PATH, Body, Message, Variant};
use uwui_types::preferences::{ColorScheme, Contrast};
use uwui_types::window::{WindowButton, WindowButtons};

use super::*;
use crate::{Reader, kept};
use desktop::{
    APPEARANCE, Answers, Bus, GNOME, GNOME_ACCESSIBILITY, GNOME_WINDOWS, INTERFACE, PATH, PORTAL,
    Portal as Desktop,
};

/// Far above what the bus and the reader take: a test that waits this long has failed.
const PATIENCE: Duration = Duration::from_secs(20);

/// How long nothing must happen for the desktop to be said at rest.
const REST: Duration = Duration::from_millis(150);

/// Whether the reader's socket is ready within `wait`.
fn ready(platform: &Platform, wait: Duration) -> bool {
    let (socket, writes) = platform.watched().expect("a socket to watch");
    let mut flags = PollFlags::IN;
    flags.set(PollFlags::OUT, writes);
    let wait = Timespec::try_from(wait).expect("a short wait");
    poll(&mut [PollFd::from_borrowed_fd(socket, flags)], Some(&wait)).expect("a poll") > 0
}

/// Turns the reader and the portals until `done` finds what it waits for in what the desktop says.
fn until(
    platform: &mut Platform,
    portals: &mut [&mut Desktop],
    mut done: impl FnMut(&SystemPreferences) -> bool,
) -> SystemPreferences {
    let limit = Instant::now() + PATIENCE;
    loop {
        for portal in portals.iter_mut() {
            portal.serve();
        }
        if ready(platform, Duration::from_millis(5))
            && let Some(said) = platform.read()
            && done(&said)
        {
            return said;
        }
        assert!(Instant::now() < limit, "the desktop did not say it");
    }
}

/// What the desktop first says.
fn first(platform: &mut Platform, portals: &mut [&mut Desktop]) -> SystemPreferences {
    until(platform, portals, |_| true)
}

/// Turns the reader and `portal` until its call for every setting came.
fn called(platform: &mut Platform, portal: &mut Desktop) {
    let limit = Instant::now() + PATIENCE;
    while portal.calls.is_empty() {
        assert!(Instant::now() < limit, "the reader asks nothing");
        assert_eq!(settle(platform, &mut [portal]), []);
    }
}

/// Turns the reader and the portals until nothing more comes: what the desktop said meanwhile.
fn settle(platform: &mut Platform, portals: &mut [&mut Desktop]) -> Vec<SystemPreferences> {
    let mut said = Vec::new();
    let mut quiet = Instant::now();
    while quiet.elapsed() < REST {
        for portal in portals.iter_mut() {
            portal.serve();
        }
        if ready(platform, Duration::from_millis(5)) {
            said.extend(platform.read());
            quiet = Instant::now();
        }
    }
    said
}

fn buttons(start: &[WindowButton], end: &[WindowButton]) -> Option<WindowButtons> {
    Some(WindowButtons::new(
        start.iter().copied(),
        end.iter().copied(),
    ))
}

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|&name| name.to_owned()).collect()
}

/// A desktop that says everything in the namespace that all share.
fn dark(bus: &Bus) -> Desktop {
    Desktop::start(bus).with(APPEARANCE, "color-scheme", Variant::new(1_u32))
}

#[test]
fn every_setting_is_read_then_followed() {
    let bus = Bus::start("every");
    let mut desktop = dark(&bus)
        .with(APPEARANCE, "contrast", Variant::new(1_u32))
        .with(APPEARANCE, "reduced-motion", Variant::new(1_u32))
        .with(
            APPEARANCE,
            "button-placement",
            Variant::new((names(&["close"]), names(&["minimize", "sparkle"]))),
        )
        .with(GNOME, "text-scaling-factor", Variant::new(1.25_f64));
    let mut platform = Platform::on(bus.address.clone());
    let said = first(&mut platform, &mut [&mut desktop]);
    assert_eq!(said.preferences.color_scheme, Some(ColorScheme::Dark));
    assert_eq!(said.preferences.contrast, Some(Contrast::More));
    assert_eq!(said.preferences.reduced_motion, Some(true));
    let size = said.preferences.text_size.expect("GNOME says it");
    assert_eq!(size.ratio(16.0), 1.25);
    assert_eq!(
        said.window_buttons,
        buttons(&[WindowButton::Close], &[WindowButton::Minimize])
    );
    assert_eq!(
        said.preferences.reduced_transparency, None,
        "no desktop says it"
    );

    desktop.change(APPEARANCE, "color-scheme", Variant::new(2_u32));
    let said = first(&mut platform, &mut [&mut desktop]);
    assert_eq!(said.preferences.color_scheme, Some(ColorScheme::Light));
    assert_eq!(said.preferences.contrast, Some(Contrast::More), "it stays");
    desktop.change(APPEARANCE, "color-scheme", Variant::new(0_u32));
    let said = first(&mut platform, &mut [&mut desktop]);
    assert_eq!(said.preferences.color_scheme, None, "no preference");
    desktop.change(APPEARANCE, "contrast", Variant::new(0_u32));
    let said = first(&mut platform, &mut [&mut desktop]);
    assert_eq!(said.preferences.contrast, Some(Contrast::Normal));
    desktop.change(APPEARANCE, "reduced-motion", Variant::new(0_u32));
    let said = first(&mut platform, &mut [&mut desktop]);
    assert_eq!(said.preferences.reduced_motion, Some(false));
    desktop.change(GNOME, "text-scaling-factor", Variant::new(1.0_f64));
    let said = first(&mut platform, &mut [&mut desktop]);
    assert_eq!(said.preferences.text_size.expect("said").ratio(16.0), 1.0);
    let placement = Variant::new((names(&[]), names(&["close"])));
    desktop.change(APPEARANCE, "button-placement", placement);
    let said = first(&mut platform, &mut [&mut desktop]);
    assert_eq!(said.window_buttons, buttons(&[], &[WindowButton::Close]));
}

#[test]
fn gnome_s_own_settings_stand_in_for_those_that_its_portal_lacks() {
    let bus = Bus::start("gnome");
    let mut desktop = Desktop::start(&bus)
        .with(GNOME, "enable-animations", Variant::new(true))
        .with(GNOME_ACCESSIBILITY, "high-contrast", Variant::new(true))
        .with(
            GNOME_WINDOWS,
            "button-layout",
            Variant::new("close,minimize:appmenu"),
        );
    let mut platform = Platform::on(bus.address.clone());
    let said = first(&mut platform, &mut [&mut desktop]);
    assert_eq!(said.preferences.contrast, Some(Contrast::More));
    assert_eq!(said.preferences.reduced_motion, Some(false));
    assert_eq!(
        said.window_buttons,
        buttons(&[WindowButton::Close, WindowButton::Minimize], &[])
    );
    // Either of its two settings asks for less motion.
    desktop.change(GNOME, "enable-animations", Variant::new(false));
    let said = first(&mut platform, &mut [&mut desktop]);
    assert_eq!(said.preferences.reduced_motion, Some(true));
    desktop.change(GNOME, "enable-animations", Variant::new(true));
    let said = first(&mut platform, &mut [&mut desktop]);
    assert_eq!(said.preferences.reduced_motion, Some(false));
    desktop.change(
        GNOME_ACCESSIBILITY,
        "reduced-motion",
        Variant::new("reduce"),
    );
    let said = first(&mut platform, &mut [&mut desktop]);
    assert_eq!(said.preferences.reduced_motion, Some(true));
    // The namespace that every desktop shares comes first.
    desktop.change(APPEARANCE, "contrast", Variant::new(0_u32));
    let said = first(&mut platform, &mut [&mut desktop]);
    assert_eq!(said.preferences.contrast, Some(Contrast::Normal));
}

#[test]
fn a_setting_of_another_type_or_out_of_its_range_is_as_one_not_given() {
    let bus = Bus::start("types");
    let mut desktop = Desktop::start(&bus)
        .with(APPEARANCE, "color-scheme", Variant::new("dark"))
        .with(APPEARANCE, "contrast", Variant::new(7_u32))
        .with(
            APPEARANCE,
            "button-placement",
            Variant::new(names(&["close"])),
        )
        .with(GNOME, "text-scaling-factor", Variant::new(f64::NAN));
    let mut platform = Platform::on(bus.address.clone());
    let said = first(&mut platform, &mut [&mut desktop]);
    let mut expected = SystemPreferences::default();
    // A value to come means no more contrast, as the portal asks.
    expected.preferences.contrast = Some(Contrast::Normal);
    assert_eq!(said, expected);
    for factor in [0.0, -1.0, 1e300, f64::INFINITY] {
        desktop.change(GNOME, "text-scaling-factor", Variant::new(factor));
        assert_eq!(
            first(&mut platform, &mut [&mut desktop]),
            expected,
            "{factor}"
        );
    }
}

#[test]
fn nothing_wakes_the_program_while_nothing_that_it_reads_changes() {
    let bus = Bus::start("rest");
    let mut desktop = dark(&bus);
    let mut platform = Platform::on(bus.address.clone());
    first(&mut platform, &mut [&mut desktop]);
    settle(&mut platform, &mut [&mut desktop]);
    desktop.change(GNOME, "clock-format", Variant::new("24h"));
    desktop.change(APPEARANCE, "accent-color", Variant::new((0.1, 0.2, 0.3)));
    assert!(!ready(&platform, REST), "a setting not read is not heard");
    assert_eq!(platform.due(), None);
    assert_eq!(desktop.calls.len(), 1, "it asks once");
}

/// A session where the portal starts after the program, which no service file starts.
#[test]
fn a_portal_that_starts_late_is_asked_then() {
    let bus = Bus::start("late");
    let mut platform = Platform::on(bus.address.clone());
    let nothing = first(&mut platform, &mut []);
    assert_eq!(nothing, SystemPreferences::default(), "nobody says a thing");
    let mut desktop = dark(&bus);
    let said = first(&mut platform, &mut [&mut desktop]);
    assert_eq!(said.preferences.color_scheme, Some(ColorScheme::Dark));
}

/// An update of the desktop: what the portal said stays while it is away, and the new one is asked.
#[test]
fn a_portal_that_is_replaced_is_asked_again() {
    let bus = Bus::start("replaced");
    let mut platform = Platform::on(bus.address.clone());
    {
        let mut old = dark(&bus);
        first(&mut platform, &mut [&mut old]);
        settle(&mut platform, &mut [&mut old]);
    }
    assert_eq!(
        settle(&mut platform, &mut []),
        [],
        "it left: nothing is said"
    );
    let mut second = dark(&bus).with(APPEARANCE, "contrast", Variant::new(1_u32));
    let said = first(&mut platform, &mut [&mut second]);
    assert_eq!(said.preferences.contrast, Some(Contrast::More));
    let mut third = Desktop::start(&bus).with(APPEARANCE, "color-scheme", Variant::new(2_u32));
    let said = first(&mut platform, &mut [&mut third, &mut second]);
    assert_eq!(said.preferences.color_scheme, Some(ColorScheme::Light));
    assert_eq!(
        said.preferences.contrast, None,
        "the new one does not say it"
    );
    // The one that lost the name is not heard any more.
    second.change(APPEARANCE, "color-scheme", Variant::new(1_u32));
    assert_eq!(settle(&mut platform, &mut [&mut second, &mut third]), []);
}

/// The first portal leaves with the call unanswered: the one that follows is asked.
#[test]
fn a_portal_that_leaves_before_it_answers_loses_nothing() {
    let bus = Bus::start("leaves");
    let mut mute = Desktop::start(&bus);
    mute.answers = Answers::Never;
    let mut platform = Platform::on(bus.address.clone());
    called(&mut platform, &mut mute);
    assert_eq!(mute.calls.len(), 1);
    drop(mute);
    assert_eq!(settle(&mut platform, &mut []), [], "the last values stay");
    let mut desktop = dark(&bus);
    let said = first(&mut platform, &mut [&mut desktop]);
    assert_eq!(said.preferences.color_scheme, Some(ColorScheme::Dark));
}

#[test]
fn a_portal_without_settings_says_nothing_and_one_that_answers_nonsense_is_not_believed() {
    let bus = Bus::start("error");
    let mut without = dark(&bus);
    without.answers = Answers::Error;
    let mut platform = Platform::on(bus.address.clone());
    let said = first(&mut platform, &mut [&mut without]);
    assert_eq!(said, SystemPreferences::default());

    let mut mad = dark(&bus);
    mad.answers = Answers::Nonsense;
    let mut platform = Platform::on(bus.address.clone());
    called(&mut platform, &mut mad);
    assert_eq!(settle(&mut platform, &mut [&mut mad, &mut without]), []);
    // One change would say all the others unsaid: what the run before knew stays.
    mad.change(APPEARANCE, "color-scheme", Variant::new(2_u32));
    assert_eq!(settle(&mut platform, &mut [&mut mad]), []);
    // Once it answers as it should, all is known.
    mad.answers = Answers::Settings;
    mad.change(APPEARANCE, "color-scheme", Variant::new(1_u32));
    let said = first(&mut platform, &mut [&mut mad]);
    assert_eq!(said.preferences.color_scheme, Some(ColorScheme::Dark));
}

/// A change heard before the answer to the first call is newer than it.
#[test]
fn a_change_heard_before_the_answer_wins_over_it() {
    let bus = Bus::start("order");
    let mut desktop = dark(&bus).with(APPEARANCE, "contrast", Variant::new(1_u32));
    desktop.answers = Answers::Never;
    let mut platform = Platform::on(bus.address.clone());
    called(&mut platform, &mut desktop);
    let call = desktop.calls.pop().expect("the call");
    desktop.change(APPEARANCE, "color-scheme", Variant::new(2_u32));
    let heard = settle(&mut platform, &mut [&mut desktop]);
    assert_eq!(heard, [], "one change says nothing of the others");
    let old: std::collections::HashMap<_, _> = [
        ("color-scheme", Variant::new(1_u32)),
        ("contrast", Variant::new(1_u32)),
    ]
    .into();
    let old: std::collections::HashMap<_, _> = [(APPEARANCE, old)].into();
    let answer = Message::method_return(&call, Body::new((old,)).expect("a body"));
    desktop.connection.send(&answer).expect("sent");
    let said = first(&mut platform, &mut [&mut desktop]);
    assert_eq!(said.preferences.color_scheme, Some(ColorScheme::Light));
    assert_eq!(said.preferences.contrast, Some(Contrast::More));
}

/// Any program of the session may send this one a signal or a reply: neither the portal's nor the bus's are taken from it.
#[test]
fn what_another_program_sends_in_the_portal_s_place_is_not_believed() {
    let bus = Bus::start("forged");
    let mut desktop = dark(&bus);
    desktop.answers = Answers::Never;
    let mut platform = Platform::on(bus.address.clone());
    called(&mut platform, &mut desktop);
    let call = desktop.calls.pop().expect("the call");
    let to = call.sender.clone().expect("the bus writes it");

    let mut hostile = Desktop::nameless(&bus);
    settle(&mut platform, &mut [&mut hostile, &mut desktop]);
    let own_name = hostile.connection.unique_name().expect("a name").to_owned();
    let mut send = |mut message: Message| {
        message.destination = Some(to.clone());
        message.sender = Some(PORTAL.to_owned());
        hostile.connection.send(&message).expect("sent");
        hostile.connection.flush().expect("a write");
    };
    let light: std::collections::HashMap<_, _> = [("color-scheme", Variant::new(2_u32))].into();
    let light: std::collections::HashMap<_, _> = [(APPEARANCE, light)].into();
    send(Message::method_return(&call, Body::new((light,)).unwrap()));
    send(Message::error(
        &call,
        "org.freedesktop.DBus.Error.ServiceUnknown",
        "no",
    ));
    let change = Body::new((APPEARANCE, "color-scheme", Variant::new(2_u32))).unwrap();
    send(Message::signal(PATH, INTERFACE, "SettingChanged", change));
    let holder = Body::new((PORTAL, "", own_name.as_str())).unwrap();
    send(Message::signal(
        BUS_PATH,
        BUS_INTERFACE,
        "NameOwnerChanged",
        holder,
    ));
    assert_eq!(settle(&mut platform, &mut [&mut desktop]), []);

    desktop.answers = Answers::Settings;
    let answer = Message::method_return(&call, {
        let dark: std::collections::HashMap<_, _> = [("color-scheme", Variant::new(1_u32))].into();
        let all: std::collections::HashMap<_, _> = [(APPEARANCE, dark)].into();
        Body::new((all,)).unwrap()
    });
    desktop.connection.send(&answer).expect("sent");
    let said = first(&mut platform, &mut [&mut desktop]);
    assert_eq!(said.preferences.color_scheme, Some(ColorScheme::Dark));
    assert_ne!(BUS_NAME, own_name);
}

/// The session ends before the program: what was known stays, and nothing is watched.
#[test]
fn a_bus_that_ends_leaves_the_last_values() {
    let mut bus = Bus::start("ends");
    let mut desktop = dark(&bus);
    let mut platform = Platform::on(bus.address.clone());
    first(&mut platform, &mut [&mut desktop]);
    bus.stop();
    let limit = Instant::now() + PATIENCE;
    while platform.watched().is_some() {
        assert_eq!(platform.read(), None);
        assert!(Instant::now() < limit);
        std::thread::yield_now();
    }
    assert_eq!((platform.read(), platform.due()), (None, None));
}

#[test]
fn without_a_bus_nothing_is_said_once_and_nothing_is_watched() {
    let mut platform = Platform::on(Address::unix("/nonexistent/uwui-tests-no-bus"));
    assert!(platform.watched().is_none());
    assert_eq!(platform.due(), Some(Duration::ZERO));
    assert_eq!(platform.read(), Some(SystemPreferences::default()));
    assert_eq!((platform.read(), platform.due()), (None, None));
}

/// A bus whose queue of connections is full is tried again a few times, further and further apart, then left alone.
#[test]
fn a_bus_too_busy_is_tried_again_then_left_alone() {
    let folder = std::env::temp_dir().join(format!("uwui-busy-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir(&folder).expect("a folder");
    let address = Address::unix(folder.join("bus"));
    let listener = UnixListener::bind(folder.join("bus")).expect("a socket");
    // A queue of one, which `listen` may shorten once bound.
    rustix::net::listen(&listener, 0).expect("a shorter queue");
    let mut held = Vec::new();
    let mut platform = loop {
        let platform = Platform::on(address.clone());
        if platform.due().is_some() {
            break platform;
        }
        held.push(platform);
        assert!(held.len() < 100, "the queue never fills");
    };
    let mut waits = Vec::new();
    while let Some(wait) = platform.due() {
        waits.push(wait);
        assert_eq!(platform.read(), None, "too early, or still busy");
        std::thread::sleep(platform.due().unwrap_or_default());
        assert_eq!(platform.read(), None);
        assert!(waits.len() < 50, "it goes on for ever");
    }
    // The last against the first alone: a machine that pauses between two shortens what is left of one.
    assert!(
        waits.len() >= 3 && waits.last() > waits.first(),
        "{waits:?}"
    );
    assert!(platform.watched().is_none());
    std::fs::remove_dir_all(&folder).expect("removed");
}

/// What the desktop said is what the next run starts on, before the portal says a thing.
#[test]
fn the_reader_starts_on_what_the_run_before_kept() {
    let bus = Bus::start("kept");
    let file = bus.folder().join("state/system-preferences");
    let reader = || Reader {
        known: kept::read(&file).unwrap_or_default(),
        file: Some(file.clone()),
        platform: Platform::on(bus.address.clone()),
    };
    let mut desktop = dark(&bus);
    let mut run = reader();
    assert_eq!(run.known(), &SystemPreferences::default());
    let limit = Instant::now() + PATIENCE;
    while !run.read() {
        desktop.serve();
        assert!(Instant::now() < limit);
        std::thread::yield_now();
    }
    let known = run.known().clone();
    assert_eq!(known.preferences.color_scheme, Some(ColorScheme::Dark));
    desktop.answers = Answers::Never;
    let run = reader();
    assert_eq!(run.known(), &known);
}

/// Whether the last answer read counts, not whether one ever did.
#[test]
fn a_portal_that_replaces_another_and_whose_first_answer_does_not_read_is_asked_again() {
    let bus = Bus::start("replaced-unread");
    let mut old = dark(&bus).with(APPEARANCE, "contrast", Variant::new(1_u32));
    let mut platform = Platform::on(bus.address.clone());
    let said = first(&mut platform, &mut [&mut old]);
    assert_eq!(said.preferences.contrast, Some(Contrast::More));
    let mut new = Desktop::start(&bus).with(APPEARANCE, "contrast", Variant::new(0_u32));
    new.answers = Answers::Nonsense;
    called(&mut platform, &mut new);
    settle(&mut platform, &mut [&mut new, &mut old]);
    new.answers = Answers::Settings;
    new.change(APPEARANCE, "color-scheme", Variant::new(2_u32));
    let said = settle(&mut platform, &mut [&mut new]);
    let last = &said.last().expect("said").preferences;
    assert_eq!(last.color_scheme, Some(ColorScheme::Light));
    assert_eq!(last.contrast, Some(Contrast::Normal));
}

#[test]
fn a_portal_that_first_answers_an_error_then_tells_a_change_is_asked_again() {
    let bus = Bus::start("error-first");
    let mut late = dark(&bus).with(APPEARANCE, "contrast", Variant::new(1_u32));
    late.answers = Answers::Error;
    let mut platform = Platform::on(bus.address.clone());
    let said = first(&mut platform, &mut [&mut late]);
    assert_eq!(said, SystemPreferences::default());
    late.answers = Answers::Settings;
    late.change(APPEARANCE, "color-scheme", Variant::new(2_u32));
    let said = settle(&mut platform, &mut [&mut late]);
    let last = &said.last().expect("said").preferences;
    assert_eq!(last.color_scheme, Some(ColorScheme::Light));
    assert_eq!(last.contrast, Some(Contrast::More));
}

#[test]
fn a_change_told_by_a_portal_that_answers_errors_alone_stays() {
    let bus = Bus::start("errors-alone");
    let mut mute = dark(&bus);
    mute.answers = Answers::Error;
    let mut platform = Platform::on(bus.address.clone());
    let said = first(&mut platform, &mut [&mut mute]);
    assert_eq!(said, SystemPreferences::default());
    mute.change(APPEARANCE, "color-scheme", Variant::new(2_u32));
    let said = settle(&mut platform, &mut [&mut mute]);
    assert_eq!(said.len(), 1, "said once");
    assert_eq!(said[0].preferences.color_scheme, Some(ColorScheme::Light));
}
