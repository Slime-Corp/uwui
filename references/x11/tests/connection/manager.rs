//! What a window manager exchanges with a server: its start, then windows made, mapped, configured and destroyed, their
//! properties, alarms, and errors.

use uwui_x11::connection::Message;
use x11rb::connection::Connection as _;
use x11rb::protocol::sync::{ConnectionExt as _, Int64};
use x11rb::protocol::xproto::{self as theirs, ConnectionExt as _};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use crate::ours::xproto::{self, EventMask, atom, error};
use crate::ours::{Event, composite, res, sync, xfixes};
use crate::server::Server;
use crate::twins::{Came, MAPPING, Twins};

const TAKEN: EventMask = EventMask::SUBSTRUCTURE_REDIRECT;

/// The events alone, by their names, and the errors by their codes.
fn names(came: &[Came]) -> Vec<String> {
    let name = |came: &Came| match came {
        Came::Event(event, _, _) => {
            let name = format!("{event:?}");
            name.split('(').next().unwrap().to_owned()
        }
        Came::Error(code, ..) => format!("error {code}"),
    };
    came.iter().map(name).collect()
}

fn atom(twins: &mut Twins, name: &str) -> u32 {
    let intern = xproto::InternAtom {
        only_if_exists: false,
        name: name.as_bytes(),
    };
    twins.ask(&intern, |reply| reply.atom).unwrap()
}

fn select(window: u32, event_mask: EventMask) -> xproto::ChangeWindowAttributes {
    xproto::ChangeWindowAttributes {
        window,
        value_list: xproto::ChangeWindowAttributesValues {
            event_mask: Some(event_mask),
            ..Default::default()
        },
    }
}

fn replace<'b>(
    window: u32,
    property: u32,
    type_: u32,
    data: &'b [u8],
) -> xproto::ChangeProperty<'b> {
    let format = if type_ == atom::STRING { 8 } else { 32 };
    xproto::ChangeProperty {
        mode: xproto::PropMode::REPLACE,
        window,
        property,
        type_,
        format,
        data_len: data.len() as u32 / u32::from(format / 8),
        data,
    }
}

fn read(window: u32, property: u32) -> xproto::GetProperty {
    xproto::GetProperty {
        delete: false,
        window,
        property,
        type_: xproto::get_property_type::ANY,
        long_offset: 0,
        long_length: u32::MAX / 4,
    }
}

/// Becomes the window manager, and gives its own window.
fn manage(twins: &mut Twins) -> u32 {
    let root = twins.screen.root;
    let events = TAKEN | EventMask::SUBSTRUCTURE_NOTIFY | EventMask::PROPERTY_CHANGE;
    twins.send(&select(root, events));
    twins.send(&composite::RedirectSubwindows {
        window: root,
        update: composite::Redirect::MANUAL,
    });
    let window = twins.new_id();
    twins.send(&xproto::CreateWindow {
        depth: 0,
        wid: window,
        parent: root,
        x: -1,
        y: -1,
        width: 1,
        height: 1,
        border_width: 0,
        class: xproto::WindowClass::INPUT_OUTPUT,
        visual: 0,
        value_list: xproto::CreateWindowValues {
            override_redirect: Some(true),
            event_mask: Some(EventMask::PROPERTY_CHANGE),
            ..Default::default()
        },
    });
    window
}

/// The other program makes a window, of 100 by 50.
fn make(connection: &RustConnection) -> u32 {
    let window = connection.generate_id().unwrap();
    let root = connection.setup().roots[0].root;
    let class = theirs::WindowClass::INPUT_OUTPUT;
    let values = Default::default();
    let made = connection.create_window(0, window, root, 10, 20, 100, 50, 2, class, 0, &values);
    made.unwrap().check().unwrap();
    window
}

#[test]
fn a_window_manager_starts() {
    let mut twins = Twins::start();
    let root = twins.screen.root;
    let window = manage(&mut twins);
    assert_eq!(names(&twins.came()), ["CreateNotify"]);

    let [supported, check, manager, selection] = [
        "_NET_SUPPORTED",
        "_NET_SUPPORTING_WM_CHECK",
        "MANAGER",
        "WM_S0",
    ]
    .map(|name| atom(&mut twins, name));
    let atoms = [supported, check].map(u32::to_ne_bytes).concat();
    twins.send(&replace(root, supported, atom::ATOM, &atoms));
    for on in [root, window] {
        twins.send(&replace(on, check, atom::WINDOW, &window.to_ne_bytes()));
    }
    twins.send(&replace(window, atom::WM_NAME, atom::STRING, b"uwui"));
    twins.send(&xproto::SetSelectionOwner {
        owner: window,
        selection,
        time: 0,
    });
    let owner = xproto::GetSelectionOwner { selection };
    assert_eq!(twins.ask(&owner, |reply| reply.owner), Ok(window));
    let message = xproto::ClientMessage {
        format: 32,
        window: root,
        type_: manager,
        data: xproto::ClientMessageData::from_data32([0, selection, window, 0, 0]),
    };
    twins.send(&xproto::SendEvent {
        propagate: false,
        destination: root,
        event_mask: EventMask::SUBSTRUCTURE_NOTIFY,
        event: message.packet().unwrap(),
    });
    let came = twins.came();
    let property = "PropertyNotify";
    assert_eq!(
        names(&came),
        [property, property, property, property, "ClientMessage"]
    );
    assert!(matches!(came[4], Came::Event(_, true, _)));

    let supporting = twins.ask(&read(window, check), |reply| reply.value.to_vec());
    assert_eq!(supporting, Ok(window.to_ne_bytes().to_vec()));
    let name = xproto::GetAtomName { atom: manager };
    let name = twins.ask(&name, |reply| reply.name.to_vec());
    assert_eq!(name, Ok(b"MANAGER".to_vec()));

    // A second manager is refused.
    twins.others(|other| {
        let events = theirs::EventMask::SUBSTRUCTURE_REDIRECT;
        let values = theirs::ChangeWindowAttributesAux::new().event_mask(events);
        let root = other.setup().roots[0].root;
        let taken = other.change_window_attributes(root, &values).unwrap();
        assert!(taken.check().is_err());
    });
    assert_eq!(names(&twins.came()), [""; 0]);
}

#[test]
fn windows_are_made_mapped_configured_and_destroyed() {
    let mut twins = Twins::start();
    let own = manage(&mut twins);
    let window = twins.others(make);
    assert_eq!(names(&twins.came()), ["CreateNotify", "CreateNotify"]);

    // It asks, and the manager does.
    twins.others(|other| other.map_window(window).unwrap().check().unwrap());
    assert_eq!(names(&twins.came()), ["MapRequest"]);
    let events = EventMask::PROPERTY_CHANGE | EventMask::FOCUS_CHANGE | EventMask::KEYMAP_STATE;
    twins.send(&select(window, events));
    twins.send(&xproto::MapWindow { window });
    assert_eq!(names(&twins.came()), ["MapNotify"]);

    twins.others(|other| {
        let values = theirs::ConfigureWindowAux::new()
            .x(-7)
            .width(300)
            .stack_mode(theirs::StackMode::ABOVE);
        other
            .configure_window(window, &values)
            .unwrap()
            .check()
            .unwrap();
        let root = other.setup().roots[0].root;
        let lowest = theirs::Circulate::LOWER_HIGHEST;
        other
            .circulate_window(lowest, root)
            .unwrap()
            .check()
            .unwrap();
    });
    let came = twins.came();
    assert_eq!(names(&came)[0], "ConfigureRequest");
    let Came::Event(Event::ConfigureRequest(request), false, _) = came[0] else {
        panic!("{came:?}");
    };
    assert_eq!((request.x, request.width), (-7, 300));
    twins.send(&xproto::ConfigureWindow {
        window,
        value_list: xproto::ConfigureWindowValues {
            x: Some(-7),
            width: Some(300),
            sibling: Some(own),
            stack_mode: Some(xproto::StackMode::BELOW),
            ..Default::default()
        },
    });
    assert_eq!(names(&twins.came()), ["ConfigureNotify"]);

    twins.send(&xproto::SetInputFocus {
        revert_to: xproto::InputFocus::POINTER_ROOT,
        focus: window,
        time: 0,
    });
    // `FocusIn`, which uwui-x11 has no type of yet, and the keys that are down.
    assert_eq!(names(&twins.came()), ["Other", "KeymapNotify"]);
    assert_eq!(
        twins.ask(&xproto::GetInputFocus, |reply| reply.focus),
        Ok(window)
    );

    twins.others(|other| {
        let parent = make(other);
        other
            .reparent_window(window, parent, 1, 2)
            .unwrap()
            .check()
            .unwrap();
        other.unmap_window(window).unwrap().check().unwrap();
        other.destroy_window(parent).unwrap().check().unwrap();
    });
    let came = names(&twins.came());
    for name in ["CreateNotify", "ReparentNotify", "DestroyNotify"] {
        assert!(came.iter().any(|came| came == name), "{name}: {came:?}");
    }
    twins.send(&xproto::MapWindow { window: own });
    twins.send(&xproto::UnmapWindow { window: own });
    twins.send(&xproto::DestroyWindow { window: own });
    let expected = ["MapNotify", "UnmapNotify", "DestroyNotify"];
    assert_eq!(names(&twins.came()), expected);
}

#[test]
fn properties_are_read_written_and_watched() {
    let mut twins = Twins::start();
    let window = twins.others(make);
    twins.send(&select(window, EventMask::PROPERTY_CHANGE));
    assert_eq!(names(&twins.came()), [""; 0]);
    twins.others(|other| {
        let (name, string) = (theirs::AtomEnum::WM_NAME, theirs::AtomEnum::STRING);
        let replace = theirs::PropMode::REPLACE;
        let set = other.change_property8(replace, window, name, string, b"a window");
        set.unwrap().check().unwrap();
    });
    let name = twins.ask(&read(window, atom::WM_NAME), |reply| reply.value.to_vec());
    assert_eq!(name, Ok(b"a window".to_vec()));
    // One that is not there.
    let none = twins.ask(&read(window, atom::WM_HINTS), |reply| reply.format);
    assert_eq!(none, Ok(0));
    twins.send(&xproto::DeleteProperty {
        window,
        property: atom::WM_NAME,
    });
    assert_eq!(names(&twins.came()), ["PropertyNotify", "PropertyNotify"]);

    // Longer than the usual length of a request, and an answer of as much.
    let long: Vec<u8> = (0..700_000_u32).map(|byte| byte as u8).collect();
    twins.send(&replace(window, atom::WM_COMMAND, atom::STRING, &long));
    let same = twins.ask(&read(window, atom::WM_COMMAND), |reply| reply.value == long);
    assert_eq!(same, Ok(true));
}

#[test]
fn requests_that_fail_say_so_at_their_place() {
    let mut twins = Twins::start();
    let window = twins.others(make);
    let nowhere = 0x0dea_d000;
    twins.send(&xproto::MapWindow { window: nowhere });
    twins.send(&xproto::MapWindow { window });
    twins.send(&xproto::KillClient { resource: nowhere });
    twins.send(&sync::DestroyAlarm { alarm: nowhere });
    let asked = twins.ask(&read(nowhere, atom::WM_NAME), |_| ());
    assert_eq!(asked, Err(error::WINDOW));
    let asked = twins.ask(&xproto::GetAtomName { atom: nowhere }, |_| ());
    assert_eq!(asked, Err(error::ATOM));
    let came = twins.came();
    let codes = came.iter().map(|came| match came {
        Came::Error(code, value, _, place) => (*code, *value, *place),
        event => panic!("{event:?}"),
    });
    let codes: Vec<_> = codes.collect();
    // SYNC's own error is numbered from the first that the server gave it.
    assert_eq!(
        codes[..2],
        [(error::WINDOW, nowhere, 1), (error::VALUE, nowhere, 3)]
    );
    assert_eq!((codes[2].1, codes[2].2), (nowhere, 4));
    assert_eq!(codes.len(), 3);
}

#[test]
fn an_alarm_goes_off_as_its_counter_changes() {
    let mut twins = Twins::start();
    let int64 = |lo| sync::Int64 { hi: 0, lo };
    let counter = twins.others(|other| {
        other.sync_initialize(3, 1).unwrap().reply().unwrap();
        let counter = other.generate_id().unwrap();
        let start = Int64 { hi: 0, lo: 5 };
        other
            .sync_create_counter(counter, start)
            .unwrap()
            .check()
            .unwrap();
        counter
    });
    let alarm = twins.new_id();
    twins.send(&sync::CreateAlarm {
        id: alarm,
        value_list: sync::CreateAlarmValues {
            counter: Some(counter),
            value_type: Some(sync::Valuetype::RELATIVE),
            value: Some(int64(1)),
            test_type: Some(sync::Testtype::POSITIVE_COMPARISON),
            delta: Some(int64(1)),
            events: Some(1),
        },
    });
    twins.others(|other| {
        for lo in [6, 9] {
            other
                .sync_set_counter(counter, Int64 { hi: 0, lo })
                .unwrap()
                .check()
                .unwrap();
        }
    });
    twins.send(&sync::SetCounter {
        counter,
        value: int64(20),
    });
    twins.send(&sync::DestroyAlarm { alarm });
    let came = twins.came();
    let values = came.iter().map(|came| match came {
        Came::Event(Event::SyncAlarmNotify(event), false, _) => {
            (event.counter_value.lo, event.state)
        }
        other => panic!("{other:?}"),
    });
    let (on, off) = (sync::Alarmstate::ACTIVE, sync::Alarmstate::DESTROYED);
    assert_eq!(
        values.collect::<Vec<_>>(),
        [(6, on), (9, on), (20, on), (20, off)]
    );
}

#[test]
fn a_manager_knows_whose_a_window_is_and_ends_it() {
    let mut twins = Twins::start();
    manage(&mut twins);
    let window = twins.others(make);
    let whose = res::QueryClientIds {
        specs: vec![res::ClientIdSpec {
            client: window,
            mask: res::ClientIdMask::LOCAL_CLIENT_PID,
        }],
    };
    let pid = twins.ask(&whose, |reply| reply.ids[0].value.clone());
    assert_eq!(pid, Ok(vec![std::process::id()]));
    twins.send(&xfixes::SetClientDisconnectMode {
        disconnect_mode: xfixes::ClientDisconnectFlags::TERMINATE,
    });
    twins.send(&xproto::KillClient { resource: window });
    let expected = ["CreateNotify", "CreateNotify", "DestroyNotify"];
    assert_eq!(names(&twins.came()), expected);
}

/// A message holds 16 bits of its request's number. Both libraries ask questions of their own to know the rest, each at
/// its time: neither is seen here.
#[test]
fn numbers_stay_right_past_65_536_requests_without_an_answer() {
    let mut twins = Twins::start();
    for round in 1..=3 {
        for _ in 0..70_000 {
            twins.send(&xproto::UnmapWindow {
                window: twins.screen.root,
            });
        }
        twins.send(&xproto::MapWindow { window: 1 });
        let came = twins.came();
        assert!(
            matches!(came[..], [Came::Error(error::WINDOW, 1, _, place)] if place == 70_001 * round),
            "{came:?}"
        );
    }
}

/// x11rb 0.14 takes the client's two bytes for a number, and loses its place: uwui-x11 alone is given it.
#[test]
fn a_made_up_keymap_notify_is_read_and_passed() {
    let server = Server::start();
    let (mut ours, _) = server.ours(b"").unwrap();
    let other = server.theirs();
    let root = other.setup().roots[0].root;
    ours.connection
        .send(&select(root, EventMask::SUBSTRUCTURE_NOTIFY))
        .unwrap();
    ours.settle(|message| panic!("{message:?}"));
    for chosen in [0_u16, 1, 0x7fff, 0xffff] {
        let mut event = [0xee; 32];
        event[0] = 11;
        event[2..4].copy_from_slice(&chosen.to_ne_bytes());
        let to = theirs::EventMask::SUBSTRUCTURE_NOTIFY;
        let sent = other.send_event(false, root, to, event).unwrap();
        sent.check().unwrap();
    }
    let mut came = 0;
    ours.settle(|message| match message {
        // The keyboard's, which a server says to every client at a time of its own.
        Message::Happened(happened) if happened.event == MAPPING => {}
        Message::Happened(happened) => {
            assert!(happened.is_from_a_client);
            assert!(matches!(happened.event, Event::KeymapNotify(_)));
            came += 1;
        }
        message => panic!("{message:?}"),
    });
    assert_eq!(came, 4);
    // The connection has not lost its place.
    ours.settle(|message| panic!("{message:?}"));
}

/// A client may give its window a name longer than what uwui-x11 holds: a manager that asks for all of it loses that
/// answer, and nothing else.
#[test]
fn a_property_past_the_limit_costs_its_answer_alone() {
    let server = Server::start();
    let other = server.theirs();
    let window = make(&other);
    let piece = vec![b'a'; 1 << 20];
    for _ in 0..17 {
        let (mode, name) = (theirs::PropMode::APPEND, atom::WM_NAME);
        other
            .change_property8(mode, window, name, atom::STRING, &piece)
            .unwrap();
    }
    other.get_input_focus().unwrap().reply().unwrap();

    let (mut ours, _) = server.ours(b"").unwrap();
    let whole = ours.connection.ask(&read(window, atom::WM_NAME)).unwrap();
    let in_pieces = xproto::GetProperty {
        long_length: 1024,
        ..read(window, atom::WM_NAME)
    };
    let first = ours.connection.ask(&in_pieces).unwrap();
    let mut lost = None;
    let after = ours.wait(|message| match message {
        Message::TooLong(request) => {
            lost = Some(request);
            None
        }
        Message::Answer(answer) => {
            let piece = answer.to(first).expect("the answer to the last").unwrap();
            assert_eq!(piece.value, [b'a'; 4096]);
            Some(piece.bytes_after)
        }
        message => panic!("{message:?}"),
    });
    assert_eq!(lost, Some(whole.number()));
    assert_eq!(after, (17 << 20) - 4096);
}
