//! What a server that lies comes to, and a client that sends false events through it.

use uwui_x11::connection::{Broken, Connection, Limits, Message, NoId, Opening, Progress, Unsent};
use uwui_x11::protocol::{Event, xproto};

use crate::fuzzed;
use crate::server::{
    IDS, NUMBERS, QUERY_EXTENSION, Server, WANTED, answer, answer_opening, error, event, open,
    open_with, put, setup,
};
use crate::source::with_source;

const MAP: xproto::MapWindow = xproto::MapWindow { window: 1 };

/// Reads until nothing is left, or until the connection is broken.
fn end(connection: &mut Connection) -> Result<usize, Broken> {
    let mut count = 0;
    while connection.next_message()?.is_some() {
        count += 1;
    }
    Ok(count)
}

/// The connection has three questions and an order in their midst, numbered from the number given.
fn asked() -> (Connection, u64) {
    let (mut connection, server) = open();
    connection
        .ask(&xproto::GetInputFocus)
        .expect("there is room");
    connection
        .ask(&xproto::GetInputFocus)
        .expect("there is room");
    connection.send(&MAP).expect("there is room");
    connection
        .ask(&xproto::GetInputFocus)
        .expect("there is room");
    (connection, server.number + 1)
}

#[test]
fn each_lie_breaks_the_connection() {
    let (_, first) = asked();
    let answers = |numbers: &[u64]| -> Vec<u8> {
        let packets = numbers.iter().map(|&number| answer(number, &[]));
        packets.collect::<Vec<_>>().concat()
    };
    let with = |mut before: Vec<u8>, after: Vec<u8>| {
        before.extend(after);
        before
    };
    for (what, bytes, expected) in [
        (
            "an answer to an order",
            answers(&[first, first + 1, first + 2]),
            Broken::NotAsked,
        ),
        (
            "an answer twice",
            answers(&[first, first]),
            Broken::NotAsked,
        ),
        (
            "an answer before any question",
            answers(&[first - 1]),
            Broken::NotAsked,
        ),
        (
            "an answer to come",
            answers(&[first + 4]),
            Broken::OutOfOrder,
        ),
        (
            "an answer that goes back",
            answers(&[first, first + 1, first]),
            Broken::OutOfOrder,
        ),
        (
            "an answer left out",
            answers(&[first + 1]),
            Broken::Unanswered,
        ),
        (
            "an event after an answer that is left out",
            event(first + 2, 99),
            Broken::Unanswered,
        ),
        (
            "an error after an answer that is left out",
            error(first + 2, 3),
            Broken::Unanswered,
        ),
        (
            "an event of a request to come",
            event(first + 4, 99),
            Broken::OutOfOrder,
        ),
        (
            "an event that goes back",
            with(answers(&[first, first + 1]), event(first, 99)),
            Broken::OutOfOrder,
        ),
    ] {
        let (mut connection, _) = asked();
        connection.receive(&bytes).unwrap();
        assert_eq!(end(&mut connection), Err(expected), "{what}");
    }
}

#[test]
fn a_length_past_the_limit_breaks_the_connection_before_it_comes() {
    let (_, first) = asked();
    // 16 GiB, then one unit more than the limit of 16 MiB.
    for units in [u32::MAX, (16 << 20) / 4 - 8 + 1] {
        for mut lie in [
            // An order has no answer, whose length would be told.
            answer(first + 2, &[]),
            event(first, 35),
            event(first, 0x80 | 35),
        ] {
            put(&mut lie, 4, &units.to_ne_bytes());
            let (mut connection, _) = asked();
            // The questions before the order have their answers.
            if lie[0] == 1 {
                let before = [answer(first, &[]), answer(first + 1, &[])];
                connection.receive(&before.concat()).unwrap();
            }
            connection.receive(&lie).unwrap();
            assert_eq!(end(&mut connection), Err(Broken::TooLong));
        }
    }
    // Those bytes are the value at fault in an error, and the event's own in the others.
    let (mut connection, _) = asked();
    let mut truth = error(first, 3);
    put(&mut truth, 4, &[0xff; 4]);
    let mut happened = event(first, 99);
    put(&mut happened, 4, &[0xff; 4]);
    truth.extend(happened);
    connection.receive(&truth).unwrap();
    assert_eq!(end(&mut connection), Ok(2));
}

/// Another client may make a property as long as it likes, so that the answer to a question is longer than what
/// this one holds: the server is true, and the answer alone is lost.
#[test]
fn an_answer_past_the_limit_is_passed_over() {
    let mut limits = Limits::default();
    limits.received = 4096;
    // The first is just within it.
    let answers = |first: u64| {
        let long = [answer(first, &[7; 4088]), answer(first + 1, &[7; 4092])];
        [&long.concat()[..], &answer(first + 2, &[1])].concat()
    };
    for piece in [1, 31, 33, 4095, 4128, usize::MAX] {
        let (mut connection, server) = open_with(limits, IDS, "");
        let first = server.number + 1;
        for _ in 0..3 {
            connection.ask(&xproto::GetInputFocus).unwrap();
        }
        let bytes = answers(first);
        let mut came = Vec::new();
        for (at, piece) in bytes.chunks(piece).enumerate() {
            connection.receive(piece).unwrap();
            while let Some(message) = connection.next_message().unwrap() {
                came.push(match message {
                    Message::Answer(answer) => (answer.request().value(), true),
                    Message::TooLong(request) => (request.value(), false),
                    message => panic!("{message:?}"),
                });
            }
            // Told as soon as its length is, which 32 bytes say.
            if piece.len() == 1 && at + 1 == 4096 + 32 {
                assert_eq!(came, [(first, true), (first + 1, false)]);
            }
        }
        assert_eq!(came, [(first, true), (first + 1, false), (first + 2, true)]);
    }
}

#[test]
fn an_answer_past_the_limit_takes_no_memory_and_leaves_the_connection_open() {
    let (mut connection, first) = asked();
    let mut lie = answer(first, &[]);
    put(&mut lie, 4, &u32::MAX.to_ne_bytes());
    connection.receive(&lie).unwrap();
    let message = connection.next_message().unwrap();
    let Some(Message::TooLong(request)) = message else {
        panic!("{message:?}");
    };
    assert_eq!(request.value(), first);
    // More than the limit, none of which is held: the last would be refused.
    for _ in 0..100 {
        assert_eq!(connection.receive(&[1; 1 << 20]), Ok(()));
    }
    assert!(connection.next_message().unwrap().is_none());
    connection.ask(&xproto::GetInputFocus).unwrap();
}

#[test]
fn a_connection_that_is_broken_stays_so() {
    let (mut connection, first) = asked();
    connection.receive(&answer(first + 4, &[])).unwrap();
    for _ in 0..2 {
        assert_eq!(end(&mut connection), Err(Broken::OutOfOrder));
        // What was true is not read any more, and takes no memory.
        for _ in 0..100 {
            connection.receive(&[0; 1 << 20]).unwrap();
        }
    }
    let to_send = connection.to_send().len();
    let broken = Unsent::Broken(Broken::OutOfOrder);
    assert_eq!(connection.send(&MAP), Err(broken));
    let refused = connection.ask(&xproto::GetInputFocus).unwrap_err();
    assert_eq!(refused, broken);
    assert_eq!(connection.to_send().len(), to_send);
}

#[test]
fn a_broken_connection_gives_no_more_ids_than_it_has() {
    let (mut connection, server) = open_with(Limits::default(), (0x40, 0x1), "");
    connection.receive(&answer(server.number + 9, &[])).unwrap();
    end(&mut connection).unwrap_err();
    assert_eq!(connection.new_id(), Ok(0x40));
    assert_eq!(connection.new_id(), Ok(0x41));
    let broken = Err(NoId::Unsent(Unsent::Broken(Broken::OutOfOrder)));
    assert_eq!(connection.new_id(), broken);

    // The answer to a question for more, asked before, does not come any more.
    let (mut connection, server) = open_with(Limits::default(), (0x40, 0x1), "");
    while connection.new_id().is_ok() {}
    assert_eq!(connection.new_id(), Err(NoId::Waiting));
    connection.receive(&answer(server.number + 9, &[])).unwrap();
    end(&mut connection).unwrap_err();
    assert_eq!(connection.new_id(), broken);
}

/// The server writes a number in every event that a client makes up, but in `KeymapNotify`, which has none: there,
/// the client chooses the two bytes. Taken for a number, they would break the connection of whoever is sent it.
#[test]
fn a_made_up_keymap_notify_changes_no_number() {
    let (mut connection, first) = asked();
    let mut bytes = answer(first, &[]);
    for chosen in [0, 1, first as u16 + 3, 0x7fff, 0x8000, u16::MAX] {
        for first in [11, 0x80 | 11] {
            bytes.extend(event(chosen.into(), first));
        }
    }
    bytes.extend(answer(first + 1, &[]));
    bytes.extend(answer(first + 3, &[]));
    connection.receive(&bytes).unwrap();
    let mut made_up = 0;
    while let Some(message) = connection.next_message().unwrap() {
        let Message::Happened(happened) = message else {
            continue;
        };
        assert!(matches!(happened.event, Event::KeymapNotify(_)));
        assert_eq!(happened.request.value(), first);
        made_up += usize::from(happened.is_from_a_client);
    }
    assert_eq!(made_up, 6);
    connection.receive(&event(first + 3, 99)).unwrap();
    assert_eq!(end(&mut connection), Ok(1));
}

/// A client may send any event through the server, which writes the number alone: none breaks the connection.
#[test]
fn no_event_that_a_client_makes_up_breaks_the_connection() {
    with_source(|from| {
        let (mut connection, server) = open();
        for code in 2..=127_u8 {
            for made_up in [0, 0x80] {
                for _ in 0..50 {
                    let mut packet = from.bytes(32).to_vec();
                    packet[0] = code | made_up;
                    if code != 11 {
                        put(&mut packet, 2, &(server.number as u16).to_ne_bytes());
                    }
                    // Servers take none of the longer form from a client.
                    if code == 35 {
                        put(&mut packet, 4, &[0; 4]);
                    }
                    connection.receive(&packet).unwrap();
                    assert_eq!(end(&mut connection), Ok(1), "{packet:?}");
                }
            }
        }
    });
}

/// Whatever comes, each call returns, and what a connection was told is read or refused.
#[test]
fn random_bytes_end_in_an_error_or_wait_for_more() {
    with_source(|from| {
        for _ in 0..3000 {
            let (mut connection, mut server) = open_with(Limits::default(), (0x40, 0x7), "");
            for _ in 0..30 {
                match from.below(8) {
                    0 => drop(connection.ask(&xproto::GetInputFocus)),
                    1 => drop(connection.send(&MAP)),
                    2 => drop(connection.new_id()),
                    3 => {
                        let count = from.below(40).min(connection.to_send().len());
                        server.read(&connection.to_send()[..count]);
                        connection.sent(count);
                    }
                    // True as often as not, so that the lies come late as well.
                    4 | 5 => {
                        for (number, request) in server.read_all(&mut connection) {
                            if matches!(request[0], 43 | 136) {
                                let count = from.below(60);
                                let data = from.bytes(count);
                                connection.receive(&answer(number, data)).unwrap();
                            }
                        }
                    }
                    6 => {
                        let number = server.number + from.below(3) as u64;
                        let mut packet = event(number, from.number() as u8);
                        let (at, value) = (from.below(8), from.number() as u8);
                        packet[at] = value;
                        connection.receive(&packet).unwrap();
                    }
                    _ => {
                        let count = from.below(80);
                        connection.receive(from.bytes(count)).unwrap();
                    }
                }
                let _ = end(&mut connection);
            }
        }
    });
}

#[test]
fn a_damaged_opening_ends_in_an_error_or_waits_for_more() {
    with_source(|from| {
        for _ in 0..3000 {
            let mut server = Server::default();
            let mut opening = Opening::new(b"", b"", &WANTED, Limits::default()).unwrap();
            opening.sent(usize::MAX);
            let mut to_come = setup(IDS);
            // Three steps, each damaged one time in two.
            for _ in 0..3 {
                if from.below(2) == 0 {
                    let at = from.below(to_come.len());
                    to_come[at] = from.number() as u8;
                }
                if opening.receive(&to_come).is_err() {
                    break;
                }
                opening = match opening.advance() {
                    Ok(Progress::Waiting(opening)) => opening,
                    _ => break,
                };
                to_come = Vec::new();
                for (number, request) in server.read(opening.to_send()) {
                    // One that was told false numbers asks for what is not there, or asks one extension what is
                    // another's: BIG-REQUESTS alone is asked by 4 bytes.
                    let is_known = request[0] == QUERY_EXTENSION
                        || NUMBERS.iter().any(|(name, [major, ..])| {
                            *major == request[0] && (request.len() > 4 || *name == "BIG-REQUESTS")
                        });
                    to_come.extend(if is_known {
                        answer_opening(number, &request, "")
                    } else {
                        error(number, xproto::error::REQUEST)
                    });
                }
                opening.sent(usize::MAX);
                if to_come.is_empty() {
                    break;
                }
            }
        }
    });
}

/// What the fuzz targets begin with, in `fuzz/seeds`, and what once broke them.
#[test]
fn the_seeds_of_the_fuzz_targets_break_nothing() {
    let seeds = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fuzz/seeds");
    let run = |target: &str, run: &dyn Fn(&[u8])| {
        let files = std::fs::read_dir(seeds.join(target)).unwrap();
        let count = files.map(|file| run(&std::fs::read(file.unwrap().path()).unwrap()));
        assert_ne!(count.count(), 0, "{target} has no seed");
    };
    run("x11_stream", &fuzzed::stream);
    run("x11_steps", &fuzzed::steps);
}

/// The same, on random bytes: a few of what the fuzzer tries.
#[test]
fn random_steps_break_nothing() {
    with_source(|from| {
        for _ in 0..3000 {
            let count = from.below(300);
            fuzzed::steps(from.bytes(count));
            let count = from.below(300);
            fuzzed::stream(from.bytes(count));
        }
    });
}
