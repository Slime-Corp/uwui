//! What the messages promise beside their bytes, which `references/x11` compares with another library's.

use uwui_x11::protocol::{Event, composite, sync, xfixes, xproto};
use uwui_x11::wire::{Extensions, Numbers, Unwritable, write_request};

const NAME: xproto::InternAtom<'_> = xproto::InternAtom {
    only_if_exists: true,
    name: b"WM_S0",
};

/// What the bytes of [`NAME`] are, from the protocol's specification.
fn name_bytes() -> Vec<u8> {
    let mut bytes = vec![16, 1];
    bytes.extend(4_u16.to_ne_bytes());
    bytes.extend(5_u16.to_ne_bytes());
    bytes.extend([0, 0]);
    bytes.extend(b"WM_S0\0\0\0");
    bytes
}

fn property(data_len: u32, data: &[u8]) -> xproto::ChangeProperty<'_> {
    xproto::ChangeProperty {
        mode: xproto::PropMode::REPLACE,
        window: 1,
        property: xproto::atom::WM_NAME,
        type_: xproto::atom::STRING,
        format: 8,
        data_len,
        data,
    }
}

#[test]
fn a_request_goes_after_what_the_buffer_holds() {
    let mut to = vec![1, 2, 3];
    write_request(&NAME, &Extensions::default(), &mut to).unwrap();
    assert_eq!(to[..3], [1, 2, 3]);
    assert_eq!(to[3..], name_bytes());
}

#[test]
fn a_request_that_cannot_be_written_leaves_the_buffer_as_it_was() {
    let none = Extensions::default();
    let mut to = vec![1, 2, 3];

    let long = vec![b'a'; 65_536];
    let name = xproto::InternAtom {
        only_if_exists: false,
        name: &long,
    };
    let refused = write_request(&name, &none, &mut to);
    assert!(matches!(refused, Err(Unwritable::Unfit(_))), "{refused:?}");

    // Data longer, then shorter than said.
    for said in [2, 4] {
        let refused = write_request(&property(said, b"abc"), &none, &mut to);
        assert!(matches!(refused, Err(Unwritable::Unfit(_))), "{refused:?}");
    }

    let place = xproto::SetInputFocus {
        revert_to: xproto::InputFocus(256),
        focus: 1,
        time: 0,
    };
    let refused = write_request(&place, &none, &mut to);
    assert_eq!(refused, Err(Unwritable::Unfit("revert_to")));

    let extension = composite::QueryVersion {
        client_major_version: 0,
        client_minor_version: 4,
    };
    let refused = write_request(&extension, &none, &mut to);
    assert_eq!(refused, Err(Unwritable::NoExtension("Composite")));

    assert_eq!(to, [1, 2, 3]);
}

#[test]
fn the_longest_usual_request_has_the_usual_length() {
    let length = |count: usize| {
        let data = vec![0; count];
        let mut to = Vec::new();
        let property = property(count as u32, &data);
        write_request(&property, &Extensions::default(), &mut to).unwrap();
        let usual = u16::from_ne_bytes([to[2], to[3]]);
        let longer = u32::from_ne_bytes(to[4..8].try_into().unwrap());
        (usual, longer, to.len())
    };
    // 24 bytes come before the data.
    let most = 65_535 * 4;
    assert_eq!(length(most - 24), (65_535, 1, most));
    // One byte more is one unit more, and the longer length counts itself.
    assert_eq!(length(most - 23), (0, 65_537, most + 8));
}

fn numbers(first_event: u8) -> Option<Numbers> {
    Some(Numbers {
        major_opcode: 140,
        first_event,
        first_error: 150,
    })
}

#[test]
fn events_of_two_extensions_that_follow_one_another_are_each_its_own() {
    let mut extensions = Extensions::default();
    extensions.set(&sync::EXTENSION, numbers(83));
    extensions.set(&xfixes::EXTENSION, numbers(87));
    let read = |code: u8| {
        let mut packet = [0; 32];
        packet[0] = code;
        Event::read(&packet, &extensions).unwrap()
    };
    assert_eq!(read(83), Event::Other(83));
    assert!(matches!(read(84), Event::SyncAlarmNotify(_)));
    assert!(matches!(read(87), Event::XfixesSelectionNotify(_)));
    assert_eq!(read(88), Event::Other(88));
}

#[test]
fn an_extension_never_takes_an_event_of_the_core_protocol() {
    let mut extensions = Extensions::default();
    // The core protocol has no event 1 to 10 nor 35 to 63: a server that lies could name them.
    extensions.set(&xfixes::EXTENSION, numbers(40));
    let mut packet = [0; 32];
    packet[0] = 40;
    assert_eq!(Event::read(&packet, &extensions), Ok(Event::Other(40)));
}

#[test]
fn an_event_that_another_client_sent_is_the_same_event() {
    let sent = xproto::KeymapNotify { keys: [9; 31] };
    let mut packet = sent.packet().unwrap();
    assert_eq!(packet[0], 11);
    packet[0] |= 0x80;
    let read = Event::read(&packet, &Extensions::default());
    assert_eq!(read, Ok(Event::KeymapNotify(sent)));
}
