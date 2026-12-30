//! What the fuzz targets run on the bytes that they are given, which `fuzz/targets` takes from here: what a server
//! sends, and what must hold whatever that is.

use std::collections::VecDeque;
use std::fmt::Debug;

use uwui_x11::connection::{
    Answer, Asked, Connection, Limits, Message, NoId, Opening, Progress, Unsent,
};
use uwui_x11::protocol::{EXTENSIONS, bigreq, composite, res, sync, xc_misc, xfixes, xproto};
use uwui_x11::wire::Question;

use crate::server;

/// Low enough that a few bytes reach each of them.
fn limits() -> Limits {
    let mut limits = Limits::default();
    limits.received = 2048;
    limits.unsent = 1024;
    limits.questions = 40;
    limits
}

/// What an answer says, read well or not, where it is that of the question asked.
type Reader = Box<dyn Fn(&Answer<'_>) -> Option<String>>;

/// A connection that checks what it is given.
struct Checked {
    connection: Connection,
    /// The questions that wait for their answers, by their numbers, in order.
    questions: VecDeque<(u64, Reader)>,
    /// The number of the last message.
    reached: u64,
    /// How many requests the opening made, at most.
    opened: u64,
    /// The number of the last request made here.
    made: u64,
    /// The requests that the connection made by itself since, at most.
    its_own: u64,
    /// Every message, and how it ended.
    said: Vec<String>,
}

impl Checked {
    fn new(connection: Connection, opened: u64) -> Self {
        Self {
            connection,
            questions: VecDeque::new(),
            reached: 0,
            opened,
            made: 0,
            its_own: 0,
            said: Vec::new(),
        }
    }

    fn ask<Q>(&mut self, question: &Q)
    where
        Q: Question,
        for<'b> <Q::Lasting as Question>::Reply<'b>: Debug,
    {
        let asked: Asked<Q::Lasting> = match self.connection.ask(question) {
            Ok(asked) => asked,
            Err(Unsent::Full | Unsent::Broken(_) | Unsent::Unwritable(_)) => return,
            Err(why) => panic!("{why}"),
        };
        assert!(asked.number().value() > self.made);
        self.made = asked.number().value();
        let reader: Reader = Box::new(move |answer| Some(format!("{:?}", answer.to(asked)?)));
        self.questions.push_back((self.made, reader));
    }

    fn send(&mut self) {
        if let Ok(number) = self.connection.send(&xproto::MapWindow { window: 1 }) {
            assert!(number.value() > self.made);
            self.made = number.value();
        }
    }

    /// Asks every question that there is.
    fn ask_all(&mut self) {
        self.ask(&xproto::GetInputFocus);
        self.ask(&xproto::InternAtom {
            only_if_exists: false,
            name: b"WM_S0",
        });
        self.ask(&xproto::GetAtomName { atom: 1 });
        self.ask(&xproto::GetProperty {
            delete: false,
            window: 1,
            property: 1,
            type_: 0,
            long_offset: 0,
            long_length: 100,
        });
        self.send();
        self.ask(&xproto::GetSelectionOwner { selection: 1 });
        self.ask(&xproto::QueryExtension { name: b"SYNC" });
        self.ask(&res::QueryClientIds { specs: Vec::new() });
        self.ask(&res::QueryVersion {
            client_major: 1,
            client_minor: 2,
        });
        self.ask(&composite::QueryVersion {
            client_major_version: 0,
            client_minor_version: 4,
        });
        self.ask(&sync::Initialize {
            desired_major_version: 3,
            desired_minor_version: 1,
        });
        self.ask(&xfixes::QueryVersion {
            client_major_version: 6,
            client_minor_version: 0,
        });
        self.ask(&xc_misc::GetVersion {
            client_major_version: 1,
            client_minor_version: 1,
        });
        self.ask(&xc_misc::GetXidRange);
        self.ask(&bigreq::Enable);
    }

    /// Reads every message, and says whether the connection still holds.
    fn read(&mut self) -> bool {
        loop {
            let met = self.connection.next_message();
            if !matches!(met, Ok(None)) {
                self.said.push(format!("{met:?}"));
            }
            let number = match met {
                Ok(None) => return true,
                Err(broken) => {
                    assert_eq!(self.connection.next_message().err(), Some(broken));
                    let refused = self.connection.send(&xproto::MapWindow { window: 1 });
                    assert_eq!(refused, Err(Unsent::Broken(broken)));
                    return false;
                }
                Ok(Some(Message::Answer(answer))) => {
                    let (number, reads) = self.questions.pop_front().expect("a question");
                    assert_eq!(answer.request().value(), number);
                    let said = reads(&answer);
                    self.said
                        .push(said.expect("an answer that its question knows"));
                    answer.request()
                }
                Ok(Some(Message::Failure(failure))) => {
                    let number = failure.request.value();
                    self.questions.pop_front_if(|(asked, _)| *asked == number);
                    failure.request
                }
                Ok(Some(Message::TooLong(request))) => {
                    let (number, _) = self.questions.pop_front().expect("a question");
                    assert_eq!(request.value(), number);
                    request
                }
                Ok(Some(Message::Happened(happened))) => happened.request,
            };
            assert!(number.value() >= self.reached, "a number that goes back");
            self.reached = number.value();
            assert!(
                self.reached <= self.made.max(self.opened) + self.its_own,
                "a request to come"
            );
            let next = self.questions.front();
            assert!(
                next.is_none_or(|(asked, _)| *asked >= self.reached),
                "a question without an answer"
            );
        }
    }

    fn receive(&mut self, bytes: &[u8]) -> bool {
        self.connection
            .receive(bytes)
            .expect("nothing is left to read");
        self.read()
    }

    fn new_id(&mut self) {
        let to_send = self.connection.to_send().len();
        let id = self.connection.new_id();
        self.its_own += u64::from(self.connection.to_send().len() > to_send);
        match id {
            Ok(id) => assert_ne!(id, 0),
            Err(NoId::Waiting | NoId::AllUsed | NoId::Unsent(_)) => {}
            Err(why) => panic!("{why}"),
        }
    }
}

/// All that a server sends, from its first byte on: the first byte given says in how long pieces the rest comes. What is
/// read of it is the same as where it comes whole.
pub fn stream(bytes: &[u8]) {
    let Some((piece, bytes)) = bytes.split_first() else {
        return;
    };
    let whole = read_in_pieces(bytes, bytes.len().max(1));
    assert_eq!(read_in_pieces(bytes, usize::from(*piece) + 1), whole);
}

/// Every message that a program reads of `bytes`, and how it ended.
fn read_in_pieces(bytes: &[u8], piece: usize) -> Vec<String> {
    let mut opening = Opening::new(b"", b"", EXTENSIONS, limits()).expect("no proof is short");
    let mut pieces = bytes.chunks(piece);
    let mut checked = loop {
        opening.sent(usize::MAX);
        let Some(piece) = pieces.next() else {
            return vec!["it opens".into()];
        };
        if opening.receive(piece).is_err() {
            panic!("nothing is left to read");
        }
        opening = match opening.advance() {
            Err(why) => return vec![format!("{why:?}")],
            Ok(Progress::Waiting(opening)) => opening,
            Ok(Progress::Open(connection, _)) => {
                // Each extension is asked for, then its version.
                break Checked::new(connection, EXTENSIONS.len() as u64 * 2);
            }
        };
    };
    checked.ask_all();
    checked.connection.sent(usize::MAX);
    if checked.read() {
        while pieces.next().is_some_and(|piece| checked.receive(piece)) {}
    }
    checked.said
}

/// What a program does and what its server sends, on a connection that a true server opened: each step is said by a
/// byte, and those after it. The first byte of all says how many ids there are.
pub fn steps(bytes: &[u8]) {
    let mut bytes = bytes.iter().copied();
    let ids = [server::IDS, (0x20_0000, 0b11)][usize::from(bytes.next().unwrap_or(0) % 2)];
    let (connection, server) = server::open_with(limits(), ids, "");
    let mut checked = Checked::new(connection, server.number);
    checked.reached = server.number;
    while let Some(step) = bytes.next() {
        let mut next = || bytes.next().unwrap_or(0);
        match step % 8 {
            0 => checked.ask_all(),
            1 => checked.send(),
            2 => checked.new_id(),
            3 => {
                let count = usize::from(next());
                checked.connection.sent(count);
            }
            4 => checked.ask(&xproto::GetInputFocus),
            // A packet that is nearly true: its first byte, its number after the last one, and a few of its bytes.
            5 | 6 => {
                let (first, after, units) = (next(), next(), next() % 16);
                let mut packet = vec![0; 32];
                let number = (checked.reached as u16).wrapping_add(after.into());
                (packet[0], packet[1]) = (first, next());
                packet[2..4].copy_from_slice(&number.to_ne_bytes());
                if first == 1 || first & 0x7f == 35 {
                    packet[4..8].copy_from_slice(&u32::from(units).to_ne_bytes());
                    packet.resize(32 + usize::from(units) * 4, 0);
                }
                for at in 0..usize::from(step / 8 % 16) {
                    packet[8 + at] = next();
                }
                if !checked.receive(&packet) {
                    return;
                }
            }
            _ => {
                let count = next() % 64;
                let raw: Vec<u8> = (0..count).map(|_| next()).collect();
                if !checked.receive(&raw) {
                    return;
                }
            }
        }
    }
}
