//! What the messages promise beside their bytes, which `references/x11` compares with another library's.

use uwui_x11::protocol::{Event, bigreq, composite, res, sync, xfixes, xproto};
use uwui_x11::wire::{Malformed, Numbers, Server, Unwritable, Write, write_request};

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
    write_request(&NAME, &Server::default(), &mut to).unwrap();
    assert_eq!(to[..3], [1, 2, 3]);
    assert_eq!(to[3..], name_bytes());
}

#[test]
fn a_request_that_cannot_be_written_leaves_the_buffer_as_it_was() {
    let none = Server::default();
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

/// The usual length of a request that sets `count` bytes, its longer one, and its size.
fn length(count: usize, server: &Server) -> Result<(u16, u32, usize), Unwritable> {
    let data = vec![0; count];
    let mut to = Vec::new();
    write_request(&property(count as u32, &data), server, &mut to)?;
    let usual = u16::from_ne_bytes([to[2], to[3]]);
    let longer = u32::from_ne_bytes(to[4..8].try_into().expect("four bytes"));
    Ok((usual, longer, to.len()))
}

/// The longest request of the usual length, whose data comes after 24 bytes.
const MOST: usize = 65_535 * 4;

#[test]
fn a_request_longer_than_the_server_takes_is_refused() {
    // Written all the same, its data would be read as requests.
    let mut server = Server::default();
    assert_eq!(length(MOST - 24, &server), Ok((65_535, 1, MOST)));
    assert_eq!(length(MOST - 23, &server), Err(Unwritable::TooLong));

    server.set_longest_request(4096);
    assert!(length(4096 * 4 - 24, &server).is_ok());
    assert_eq!(length(4096 * 4 - 23, &server), Err(Unwritable::TooLong));
}

#[test]
fn a_server_that_takes_them_is_given_longer_requests() {
    let mut server = Server::default();
    server.take_longer_requests(&bigreq::EnableReply {
        maximum_request_length: 65_537,
    });
    assert_eq!(length(MOST - 24, &server), Ok((65_535, 1, MOST)));
    // One byte more is one unit more, and the longer length counts itself.
    assert_eq!(length(MOST - 23, &server), Ok((0, 65_537, MOST + 8)));
    assert_eq!(length(MOST - 19, &server), Err(Unwritable::TooLong));
}

/// The length that goes with a list is the list's own, in the list's unit.
#[test]
fn a_length_in_another_unit_is_worked_out() {
    let mut to = Vec::new();
    let client = res::ClientIdValue {
        spec: res::ClientIdSpec {
            client: 1,
            mask: res::ClientIdMask::LOCAL_CLIENT_PID,
        },
        value: vec![9],
    };
    client.write(&mut to).unwrap();
    assert_eq!(to[8..12], 4_u32.to_ne_bytes());

    let reason = |reason| xproto::SetupAuthenticate { status: 2, reason };
    to.clear();
    reason(b"no, never").write(&mut to).unwrap_err();
    to.clear();
    reason(b"no never").write(&mut to).unwrap();
    assert_eq!(to[6..8], 2_u16.to_ne_bytes());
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
    let mut server = Server::default();
    server.set_extension(&sync::EXTENSION, numbers(83)).unwrap();
    server
        .set_extension(&xfixes::EXTENSION, numbers(87))
        .unwrap();
    let read = |code: u8| {
        let mut packet = [0; 32];
        packet[0] = code;
        Event::read(&packet, &server).unwrap()
    };
    assert_eq!(read(83), Event::Other(83));
    assert!(matches!(read(84), Event::SyncAlarmNotify(_)));
    assert!(matches!(read(87), Event::XfixesSelectionNotify(_)));
    assert_eq!(read(88), Event::Other(88));
}

#[test]
fn an_extension_never_takes_the_numbers_of_the_core_protocol() {
    let mut server = Server::default();
    let good = numbers(87).unwrap();
    let edges = |major_opcode, first_event, first_error| Numbers {
        major_opcode,
        first_event,
        first_error,
    };
    for truth in [edges(128, 64, 128), edges(255, 127, 255), edges(128, 0, 0)] {
        assert_eq!(
            server.set_extension(&xfixes::EXTENSION, Some(truth)),
            Ok(())
        );
    }
    for lie in [
        edges(127, 64, 128),
        edges(128, 63, 128),
        edges(128, 128, 128),
        edges(128, 64, 127),
    ] {
        server
            .set_extension(&xfixes::EXTENSION, Some(good))
            .unwrap();
        let set = server.set_extension(&xfixes::EXTENSION, Some(lie));
        assert_eq!(set, Err(Malformed), "{lie:?}");
        assert_eq!(server.extension(&xfixes::EXTENSION), None);
    }
    // One without events, whose first is said to be 0, has none.
    server
        .set_extension(&xfixes::EXTENSION, numbers(0))
        .unwrap();
    assert_eq!(Event::read(&[0; 32], &server), Ok(Event::Other(0)));
}

#[test]
fn a_packet_shorter_than_an_event_is_none() {
    let mut packet = [0; 32];
    packet[0] = 17;
    assert!(Event::read(&packet, &Server::default()).is_ok());
    assert_eq!(
        Event::read(&packet[..31], &Server::default()),
        Err(Malformed)
    );
}

#[test]
fn an_event_that_another_client_sent_is_the_same_event() {
    let sent = xproto::KeymapNotify { keys: [9; 31] };
    let mut packet = sent.packet().unwrap();
    assert_eq!(packet[0], 11);
    packet[0] |= 0x80;
    let read = Event::read(&packet, &Server::default());
    assert_eq!(read, Ok(Event::KeymapNotify(sent)));
}
