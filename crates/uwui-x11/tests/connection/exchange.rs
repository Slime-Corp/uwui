//! What a true server says, and what the connection keeps within bounds.

use uwui_x11::connection::{Connection, Limits, Message, NoId, Unread, Unsent};
use uwui_x11::protocol::{Event, sync, xproto};
use uwui_x11::wire::{Malformed, Unwritable};

use crate::server::{GET_INPUT_FOCUS, IDS, answer, error, event, open, open_with, put};

const MAP: xproto::MapWindow = xproto::MapWindow { window: 1 };

fn atom_name(count: usize) -> Vec<u8> {
    let mut data = vec![b'a'; 24 + count];
    put(&mut data, 0, &(count as u16).to_ne_bytes());
    data
}

/// What a message is, in short.
fn say(message: Message<'_>) -> String {
    match message {
        Message::Answer(answer) => format!("answer {}", answer.request()),
        Message::Failure(failure) => format!("failure {} {}", failure.request, failure.code),
        Message::TooLong(request) => format!("too long {request}"),
        Message::Happened(happened) => format!("{:?} {}", happened.event, happened.request),
    }
}

fn say_all(connection: &mut Connection) -> Vec<String> {
    let mut said = Vec::new();
    while let Some(message) = connection.next_message().expect("the server is true") {
        said.push(say(message));
    }
    said
}

#[test]
fn messages_come_in_the_servers_order_wherever_their_bytes_are_cut() {
    let (mut whole, mut server) = open();
    let (mut cut, _) = open();
    let mut all = Vec::new();
    for connection in [&mut whole, &mut cut] {
        connection.ask(&xproto::GetAtomName { atom: 5 }).unwrap();
        connection.send(&MAP).unwrap();
        connection.ask(&xproto::GetInputFocus).unwrap();
        connection.ask(&xproto::GetInputFocus).unwrap();
    }
    let first = server.read_all(&mut whole)[0].0;
    all.extend(event(first - 1, 77));
    all.extend(answer(first, &atom_name(41)));
    all.extend(event(first, 78));
    all.extend(error(first + 1, xproto::error::WINDOW));
    all.extend(event(first + 2, 79));
    all.extend(answer(first + 2, &[]));
    all.extend(error(first + 3, xproto::error::IMPLEMENTATION));
    let expected = [
        format!("Other(77) {}", first - 1),
        format!("answer {first}"),
        format!("Other(78) {first}"),
        format!("failure {} 3", first + 1),
        format!("Other(79) {}", first + 2),
        format!("answer {}", first + 2),
        format!("failure {} 17", first + 3),
    ];

    whole.receive(&all).unwrap();
    assert_eq!(say_all(&mut whole), expected);
    let mut said = Vec::new();
    for byte in all {
        cut.receive(&[byte]).unwrap();
        said.extend(say_all(&mut cut));
    }
    assert_eq!(said, expected);
}

#[test]
fn an_answer_is_read_by_its_own_question_alone() {
    let (mut connection, _) = open();
    let asked = {
        // The question is known once the name that it borrowed is gone.
        let name = String::from("WM_S0");
        let name = name.as_bytes();
        let only_if_exists = false;
        let intern = xproto::InternAtom {
            only_if_exists,
            name,
        };
        connection.ask(&intern).unwrap()
    };
    let other = connection.ask(&xproto::GetAtomName { atom: 5 }).unwrap();
    let mut bytes = answer(asked.number().value(), &321_u32.to_ne_bytes());
    // The second says a name longer than itself.
    let mut short = answer(other.number().value(), &atom_name(8));
    put(&mut short, 8, &9_u16.to_ne_bytes());
    bytes.extend(short);
    bytes.extend(event(other.number().value(), 99));
    connection.receive(&bytes).unwrap();

    let Some(Message::Answer(first)) = connection.next_message().unwrap() else {
        panic!("no answer");
    };
    assert!(first.to(other).is_none());
    assert_eq!(first.to(asked).unwrap().unwrap().atom, 321);
    let Some(Message::Answer(second)) = connection.next_message().unwrap() else {
        panic!("no answer");
    };
    assert_eq!(second.to(other), Some(Err(Malformed)));
    // The next message is read all the same.
    assert!(connection.next_message().unwrap().is_some());
}

#[test]
fn a_long_answer_is_whole() {
    let (mut connection, _) = open();
    let asked = connection.ask(&xproto::GetAtomName { atom: 5 }).unwrap();
    let mut data = atom_name(60_000);
    for (at, byte) in data[24..].iter_mut().enumerate() {
        *byte = at as u8;
    }
    let bytes = answer(asked.number().value(), &data);
    // No piece is like another: the bytes come again every 256.
    for piece in bytes.chunks(4095) {
        assert!(connection.next_message().unwrap().is_none());
        connection.receive(piece).unwrap();
    }
    let Some(Message::Answer(answer)) = connection.next_message().unwrap() else {
        panic!("no answer");
    };
    assert_eq!(answer.to(asked).unwrap().unwrap().name, &data[24..]);
}

#[test]
fn a_failure_says_what_the_server_says() {
    let (mut connection, _) = open();
    let number = connection.send(&MAP).unwrap();
    connection.receive(&error(number.value(), 3)).unwrap();
    let Some(Message::Failure(failure)) = connection.next_message().unwrap() else {
        panic!("no failure");
    };
    assert_eq!(failure.request, number);
    assert_eq!((failure.code, failure.value), (3, 0x1234));
    assert_eq!((failure.major_opcode, failure.minor_opcode), (99, 7));
}

#[test]
fn an_event_says_whether_another_client_sent_it() {
    let (mut connection, server) = open();
    connection.receive(&event(server.number, 17)).unwrap();
    connection
        .receive(&event(server.number, 0x80 | 17))
        .unwrap();
    // An alarm, by the number that the server gave to SYNC's events.
    connection.receive(&event(server.number, 84)).unwrap();
    let mut next = || match connection.next_message() {
        Ok(Some(Message::Happened(happened))) => (happened.event, happened.is_from_a_client),
        other => panic!("{other:?}"),
    };
    assert!(matches!(next(), (Event::DestroyNotify(_), false)));
    assert!(matches!(next(), (Event::DestroyNotify(_), true)));
    assert!(matches!(next(), (Event::SyncAlarmNotify(_), false)));
}

#[test]
fn the_bytes_after_a_longer_event_are_the_next_message() {
    let (mut connection, server) = open();
    let mut longer = event(server.number, 35);
    put(&mut longer, 4, &3_u32.to_ne_bytes());
    longer.extend([9; 12]);
    longer.extend(event(server.number, 99));
    connection.receive(&longer).unwrap();
    let number = server.number;
    let expected = [format!("Other(35) {number}"), format!("Other(99) {number}")];
    assert_eq!(say_all(&mut connection), expected);
}

/// A message holds 16 bits of its number: the connection finds the others.
#[test]
fn numbers_stay_right_past_65_536_requests_without_an_answer() {
    let (mut connection, mut server) = open();
    let (mut asked_for_itself, mut last) = (0, 0);
    for _ in 0..70 {
        for _ in 0..3000 {
            last = connection.send(&MAP).unwrap().value();
        }
        for (number, request) in server.read_all(&mut connection) {
            if request[0] == GET_INPUT_FOCUS {
                asked_for_itself += 1;
                connection.receive(&answer(number, &[])).unwrap();
            }
        }
        // Now and then nothing is read before many more are made.
        if server.number % 7 == 0 {
            continue;
        }
        assert_eq!(server.number, last);
        assert_eq!(say_all(&mut connection), [""; 0]);
    }
    assert_eq!(asked_for_itself, 3);
    connection.receive(&error(last, 3)).unwrap();
    assert_eq!(say_all(&mut connection), [format!("failure {last} 3")]);
    // With every message read late, the number is as right.
    let asked = connection.ask(&xproto::GetInputFocus).unwrap().number();
    let mut late = vec![answer(asked.value(), &[])];
    for _ in 0..200_000 {
        last = connection.send(&MAP).unwrap().value();
    }
    for (number, request) in server.read_all(&mut connection) {
        match request[0] {
            GET_INPUT_FOCUS if number != asked.value() => late.push(answer(number, &[])),
            GET_INPUT_FOCUS => {}
            _ if number % 50_000 == 0 => late.push(error(number, 3)),
            _ => {}
        }
    }
    late.push(event(last, 99));
    connection.receive(&late.concat()).unwrap();
    let said = say_all(&mut connection);
    assert_eq!(said.first(), Some(&format!("answer {asked}")));
    assert_eq!(said.last(), Some(&format!("Other(99) {last}")));
    let failures = said.iter().filter(|said| said.starts_with("failure"));
    let is_right = |said: &String| said.ends_with("0000 3");
    assert!(failures.clone().count() >= 3 && failures.clone().all(is_right));
}

#[test]
fn what_waits_to_be_sent_is_within_its_limit() {
    let mut limits = Limits::default();
    limits.unsent = 400;
    let (mut connection, mut server) = open_with(limits, IDS, "");
    assert_eq!(connection.longest_request(), 400);
    // A request of 8 bytes.
    let made = (0..).take_while(|_| connection.send(&MAP).is_ok()).count();
    assert_eq!(made, 50);
    assert_eq!(connection.send(&MAP), Err(Unsent::Full));
    assert_eq!(connection.to_send().len(), 400);
    // A full socket takes a part of one.
    let (before, bytes) = (server.number, connection.to_send()[..13].to_vec());
    assert_eq!(server.read(&bytes).len(), 1);
    connection.sent(13);
    connection.send(&MAP).unwrap();
    assert_eq!(server.read_all(&mut connection).len(), 50);
    assert_eq!(server.number, before + 51);

    let data = [0; 400];
    let long = xproto::ChangeProperty {
        mode: xproto::PropMode::REPLACE,
        window: 1,
        property: 1,
        type_: 1,
        format: 8,
        data_len: 400,
        data: &data,
    };
    let refused = connection.send(&long);
    assert_eq!(refused, Err(Unsent::Unwritable(Unwritable::TooLong)));
    // Neither those refused nor this one took a number.
    let next = connection.send(&MAP).unwrap();
    assert_eq!(next.value(), server.number + 1);
    // More than there is to send.
    connection.sent(usize::MAX);
    assert_eq!(connection.to_send(), []);
}

#[test]
fn questions_without_an_answer_are_within_their_limit() {
    let mut limits = Limits::default();
    limits.questions = 8;
    let (mut connection, server) = open_with(limits, IDS, "");
    for _ in 0..8 {
        connection.ask(&xproto::GetInputFocus).unwrap();
    }
    let refused = connection.ask(&xproto::GetInputFocus).unwrap_err();
    assert_eq!(refused, Unsent::Full);
    connection.send(&MAP).unwrap();
    connection.receive(&answer(server.number + 1, &[])).unwrap();
    assert_eq!(say_all(&mut connection).len(), 1);
    connection.ask(&xproto::GetInputFocus).unwrap();
}

#[test]
fn what_nobody_reads_is_within_its_limit() {
    let mut limits = Limits::default();
    limits.received = 100;
    let (mut connection, server) = open_with(limits, IDS, "");
    let events = event(server.number, 99).repeat(4);
    connection.receive(&events[..99]).unwrap();
    connection.receive(&events[99..]).unwrap();
    assert_eq!(connection.receive(&events), Err(Unread));
    assert_eq!(say_all(&mut connection).len(), 4);
    connection.receive(&events).unwrap();
    assert_eq!(say_all(&mut connection).len(), 4);

    // The longest packet comes whole, whatever comes with its last byte.
    connection.ask(&xproto::GetAtomName { atom: 1 }).unwrap();
    let mut longest = answer(server.number + 1, &atom_name(68));
    assert_eq!(longest.len(), 100);
    longest.extend(event(server.number + 1, 99).repeat(4));
    connection.receive(&longest[..99]).unwrap();
    assert_eq!(say_all(&mut connection).len(), 0);
    connection.receive(&longest[99..]).unwrap();
    assert_eq!(say_all(&mut connection).len(), 5);
}

#[test]
fn ids_come_again_once_all_were_given() {
    let (mut connection, mut server) = open_with(Limits::default(), (0x40, 0x3), "");
    let mut ids = || -> Vec<u32> { (0..).map_while(|_| connection.new_id().ok()).collect() };
    assert_eq!(ids(), [0x40, 0x41, 0x42, 0x43]);
    // Asked once, however often one is wanted.
    assert_eq!(connection.new_id(), Err(NoId::Waiting));
    assert_eq!(connection.new_id(), Err(NoId::Waiting));
    let requests = server.read_all(&mut connection);
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].1[..2], [136, 1]);

    let free = |number, start: u32, count: u32| {
        let mut data = start.to_ne_bytes().to_vec();
        data.extend(count.to_ne_bytes());
        answer(number, &data)
    };
    connection.receive(&free(requests[0].0, 0x42, 2)).unwrap();
    // The caller did not ask it: nothing is said to it.
    assert_eq!(say_all(&mut connection), [""; 0]);
    assert_eq!(connection.new_id(), Ok(0x42));
    assert_eq!(connection.new_id(), Ok(0x43));

    // None is free, by an answer, then by an error: each is told once, and asked again.
    for round in 0..4 {
        assert_eq!(connection.new_id(), Err(NoId::Waiting));
        let number = server.read_all(&mut connection)[0].0;
        let none = match round % 2 {
            0 => free(number, 0, 1),
            _ => error(number, xproto::error::ALLOC),
        };
        connection.receive(&none).unwrap();
        assert_eq!(say_all(&mut connection), [""; 0]);
        assert_eq!(connection.new_id(), Err(NoId::AllUsed));
    }
}

#[test]
fn ids_end_where_the_server_cannot_tell_which_are_free() {
    let (mut connection, _) = open_with(Limits::default(), (0x40, 0x1), "XC-MISC");
    assert_eq!(connection.new_id(), Ok(0x40));
    assert_eq!(connection.new_id(), Ok(0x41));
    assert_eq!(connection.new_id(), Err(NoId::AllUsed));
    assert_eq!(connection.to_send(), []);

    let mut limits = Limits::default();
    limits.unsent = 400;
    let (mut connection, _) = open_with(limits, (0x40, 0x1), "");
    while connection.send(&MAP).is_ok() {}
    while connection.new_id().is_ok() {}
    assert_eq!(connection.new_id(), Err(NoId::Unsent(Unsent::Full)));
    connection.sent(400);
    assert_eq!(connection.new_id(), Err(NoId::Waiting));
}

#[test]
fn a_request_of_an_extension_that_the_server_lacks_is_not_made() {
    let (mut connection, _) = open_with(Limits::default(), IDS, "SYNC");
    let refused = connection.send(&sync::DestroyAlarm { alarm: 1 });
    let none = Unwritable::NoExtension("SYNC");
    assert_eq!(refused, Err(Unsent::Unwritable(none)));
    assert_eq!(connection.to_send(), []);
}
