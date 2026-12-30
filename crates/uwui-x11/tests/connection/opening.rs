//! How a connection opens, or does not.

use uwui_x11::connection::{Broken, Limits, NotOpened, Opening, Progress, Unread, Unsent};
use uwui_x11::protocol::{EXTENSIONS, bigreq, composite, sync, xc_misc, xfixes, xproto};
use uwui_x11::wire::{Read, Reader, Unwritable};

use crate::server::{
    IDS, QUERY_EXTENSION, Server, WANTED, answer_opening, error, event, lead, open, open_with, put,
    setup,
};

fn opening() -> Opening {
    Opening::new(b"", b"", &WANTED, Limits::default()).expect("no proof is short")
}

/// What an opening comes to once the server said `bytes`, and nothing after.
fn after(bytes: &[u8]) -> Result<Progress, NotOpened> {
    let mut opening = opening();
    opening.receive(bytes).expect("there is room");
    opening.advance()
}

#[test]
fn the_first_message_says_who_connects() {
    let opening =
        Opening::new(b"MIT-MAGIC-COOKIE-1", &[7; 16], &WANTED, Limits::default()).unwrap();
    let mut expected = vec![
        if cfg!(target_endian = "big") {
            b'B'
        } else {
            b'l'
        },
        0,
    ];
    for number in [11_u16, 0, 18, 16, 0] {
        expected.extend(number.to_ne_bytes());
    }
    expected.extend(b"MIT-MAGIC-COOKIE-1\0\0");
    expected.extend([7; 16]);
    assert_eq!(opening.to_send(), expected);

    let long = Opening::new(b"", &[0; 65_536], &WANTED, Limits::default());
    assert!(matches!(long, Err(Unwritable::Unfit(_))));
}

#[test]
fn an_opening_learns_what_the_server_has() {
    let mut server = Server::default();
    let mut asked = 0;
    let (connection, said) = lead(opening(), &setup(IDS), &mut server, |number, request| {
        asked += 1;
        answer_opening(number, request, "")
    })
    .unwrap();
    assert_eq!(asked, EXTENSIONS.len() * 2);
    assert_eq!(said, setup(IDS));
    let read = xproto::Setup::read(&mut Reader::new(&said)).unwrap();
    assert_eq!(read.vendor, b"vendor");
    for extension in EXTENSIONS {
        let version = connection.version(extension);
        assert_eq!(version, Some(extension.version), "{}", extension.name);
        assert!(connection.server().extension(extension).is_some());
    }
    // As the server said to BIG-REQUESTS.
    assert_eq!(connection.longest_request(), 0x3f_ffff * 4);
}

#[test]
fn an_extension_that_is_not_there_is_not_used() {
    for extension in EXTENSIONS {
        let (connection, _) = open_with(Limits::default(), IDS, extension.name);
        for other in EXTENSIONS {
            let is_there = other != extension;
            assert_eq!(connection.version(other).is_some(), is_there);
            assert_eq!(connection.server().extension(other).is_some(), is_there);
        }
    }
    let (connection, _) = open_with(Limits::default(), IDS, "BIG-REQUESTS");
    assert_eq!(connection.longest_request(), 65_535 * 4);
}

#[test]
fn an_extension_that_does_not_tell_its_version_is_not_used() {
    let mut server = Server::default();
    let answer = |number, request: &[u8]| match request[0] {
        138 => error(number, xproto::error::REQUEST),
        _ => answer_opening(number, request, ""),
    };
    let (connection, _) = lead(opening(), &setup(IDS), &mut server, answer).unwrap();
    assert_eq!(connection.version(&xfixes::EXTENSION), None);
    assert_eq!(connection.server().extension(&xfixes::EXTENSION), None);
    assert!(connection.version(&sync::EXTENSION).is_some());
}

#[test]
fn only_the_extensions_wanted_are_asked_for_each_once() {
    let wanted = [
        &sync::EXTENSION,
        &bigreq::EXTENSION,
        &sync::EXTENSION,
        &xc_misc::EXTENSION,
    ];
    let opening = Opening::new(b"", b"", &wanted, Limits::default()).unwrap();
    let mut asked = Vec::new();
    let mut server = Server::default();
    let (connection, _) = lead(opening, &setup(IDS), &mut server, |number, request| {
        if request[0] == QUERY_EXTENSION {
            asked.push(usize::from(u16::from_ne_bytes([request[4], request[5]])));
        }
        answer_opening(number, request, "")
    })
    .unwrap();
    // Known by the lengths of their names.
    asked.sort_unstable();
    let names = [sync::EXTENSION, xc_misc::EXTENSION, bigreq::EXTENSION];
    assert_eq!(asked, names.map(|extension| extension.name.len()));
    assert_eq!(connection.version(&composite::EXTENSION), None);
}

#[test]
fn events_that_come_as_it_opens_are_passed_over() {
    let mut server = Server::default();
    let answer = |number, request: &[u8]| {
        // `MappingNotify`, which every client is told.
        let mut bytes = event(number, 34);
        bytes.extend(answer_opening(number, request, ""));
        bytes
    };
    let (mut connection, _) = lead(opening(), &setup(IDS), &mut server, answer).unwrap();
    for extension in EXTENSIONS {
        let version = connection.version(extension);
        assert_eq!(version, Some(extension.version), "{}", extension.name);
    }
    assert!(connection.next_message().unwrap().is_none());
}

#[test]
fn a_version_past_this_crates_is_not_spoken() {
    let mut server = Server::default();
    let answer = |number, request: &[u8]| {
        let mut answer = answer_opening(number, request, "");
        // Composite's question, whose answer has the numbers at once.
        if request[0] == 142 {
            put(&mut answer, 8, &9_u32.to_ne_bytes());
            put(&mut answer, 12, &9_u32.to_ne_bytes());
        }
        answer
    };
    let (connection, _) = lead(opening(), &setup(IDS), &mut server, answer).unwrap();
    let extension = &composite::EXTENSION;
    assert_eq!(connection.version(extension), Some(extension.version));
}

#[test]
fn the_proof_of_who_connects_is_not_shown() {
    let opening = Opening::new(b"MIT-MAGIC-COOKIE-1", &[201; 16], &[], Limits::default()).unwrap();
    assert!(!format!("{opening:?}").contains("201, 201"));
}

#[test]
fn an_opening_takes_its_bytes_cut_anywhere() {
    let mut server = Server::default();
    let mut opening = opening();
    opening.sent(opening.to_send().len());
    let mut to_come = setup(IDS);
    let connection = 'open: loop {
        for byte in std::mem::take(&mut to_come) {
            opening.receive(&[byte]).unwrap();
            opening = match opening.advance().unwrap() {
                Progress::Open(connection, _) => break 'open connection,
                Progress::Waiting(opening) => opening,
            };
            for (number, request) in server.read(opening.to_send()) {
                to_come.extend(answer_opening(number, &request, ""));
            }
            opening.sent(opening.to_send().len());
        }
        assert!(!to_come.is_empty(), "it waits for nothing");
    };
    assert_eq!(connection.version(&sync::EXTENSION), Some((3, 1)));
}

#[test]
fn a_server_that_refuses_says_why() {
    // Its reason has 5 bytes, and 3 of padding.
    let mut refused = vec![0, 5, 0, 0, 0, 0, 0, 0];
    put(&mut refused, 6, &2_u16.to_ne_bytes());
    refused.extend(b"nope\n\0\0\0");
    let why = after(&refused).unwrap_err();
    assert_eq!(why, NotOpened::Refused(b"nope\n".to_vec()));
    assert_eq!(why.to_string(), "the server refused: nope");

    refused[0] = 2;
    let why = after(&refused).unwrap_err();
    assert_eq!(why, NotOpened::MoreAsked(b"nope\n\0\0\0".to_vec()));
}

#[test]
fn a_setup_that_is_cut_short_waits_or_is_refused() {
    let whole = setup(IDS);
    for length in 0..whole.len() {
        let progress = after(&whole[..length]);
        assert!(matches!(progress, Ok(Progress::Waiting(_))), "{length}");
        // The same said to be whole: nothing more will come.
        if length >= 8 && length % 4 == 0 {
            let mut cut = whole[..length].to_vec();
            put(&mut cut, 6, &(length as u16 / 4 - 2).to_ne_bytes());
            let progress = after(&cut);
            let is_refused = matches!(progress, Err(NotOpened::Broken(Broken::Malformed)));
            // The last two bytes are padding alone.
            assert!(is_refused, "{length}: {progress:?}");
        }
    }
}

#[test]
fn a_setup_that_cannot_be_is_refused() {
    let broken = |bytes: &[u8]| match after(bytes) {
        Err(NotOpened::Broken(why)) => why,
        other => panic!("{other:?}"),
    };
    let mut unknown = setup(IDS);
    unknown[0] = 3;
    assert_eq!(broken(&unknown), Broken::Malformed);
    // Ids that would not be this client's.
    assert_eq!(broken(&setup((0x20_0000, 0))), Broken::Malformed);
    assert_eq!(broken(&setup((0, 0x1f_ffff))), Broken::Malformed);

    // A server that takes no request at all: the first is not made.
    let mut short = setup(IDS);
    put(&mut short, 26, &[0; 2]);
    let why = after(&short).unwrap_err();
    let too_long = Unsent::Unwritable(Unwritable::TooLong);
    assert_eq!(why, NotOpened::Unsent(too_long));
}

#[test]
fn an_extension_with_the_numbers_of_the_core_protocol_is_refused() {
    let mut server = Server::default();
    let answer = |number, request: &[u8]| {
        let mut bytes = answer_opening(number, request, "");
        bytes[9] = 12;
        bytes
    };
    let opened = lead(opening(), &setup(IDS), &mut server, answer);
    assert_eq!(opened.err(), Some(NotOpened::Broken(Broken::Malformed)));
}

#[test]
fn an_opening_keeps_within_its_limits() {
    let mut limits = Limits::default();
    limits.received = 40;
    let mut opening = Opening::new(b"", b"", &WANTED, limits).unwrap();
    opening.receive(&setup(IDS)[..40]).unwrap();
    assert_eq!(opening.receive(&[0]), Err(Unread));
    let why = opening.advance().unwrap_err();
    assert_eq!(why, NotOpened::Broken(Broken::TooLong));

    let mut limits = Limits::default();
    limits.questions = 3;
    let mut opening = Opening::new(b"", b"", &WANTED, limits).unwrap();
    opening.receive(&setup(IDS)).unwrap();
    let why = opening.advance().unwrap_err();
    assert_eq!(why, NotOpened::Unsent(Unsent::Full));
}

#[test]
fn a_connection_opens() {
    let (connection, server) = open();
    assert_eq!(connection.to_send(), []);
    assert_eq!(server.number, 12);
}
