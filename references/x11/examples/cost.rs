//! What a message costs through uwui-x11 and through x11rb, for `scripts/x11-cost.sh`, which counts its instructions and
//! its memory from outside:
//!
//! ```sh
//! cost <ours|theirs|server> <orders|events|questions|answers|property> <messages>
//! ```
//!
//! Both are given the same bytes by the same server, played in memory, so that no call to a real stream is counted;
//! `server` is that server alone, given and asked the same bytes, to be taken away from both. It prints the nanoseconds
//! of a message, then how many times a message waited for the stream, wrote to it and read from it.

use std::cell::RefCell;
use std::hint::black_box;
use std::io::{Error, ErrorKind, Result};
use std::rc::Rc;
use std::time::{Duration, Instant};

use uwui_x11::connection::{Asked, Connection, Limits, Message, Opening, Progress};
use uwui_x11::protocol::{Event, xproto};
use x11rb::connection::Connection as _;
use x11rb::protocol::xproto::{self as theirs, ConnectionExt as _};
use x11rb::rust_connection::{PollMode, RustConnection, Stream};
use x11rb::utils::RawFdContainer;
use x11rb::x11_utils::TryParse;

/// How many messages go or come at once, where the case says several.
const TOGETHER: usize = 64;

/// The bytes that are read at once: x11rb's own choice, and libxcb's. x11rb reads what is left of a longer packet at
/// once, whatever its length.
const READ: usize = 4096;

const PROPERTY: usize = 64 * 1024;

/// A server that answers at once: `InternAtom` by an atom, `GetProperty` by [`PROPERTY`] bytes, and that has no
/// extension.
#[derive(Default)]
struct Server {
    number: u16,
    to_read: Vec<u8>,
    /// Where those not read yet begin.
    start: usize,
    waits: usize,
    writes: usize,
    reads: usize,
}

impl Server {
    /// Takes whole requests.
    fn write(&mut self, mut bytes: &[u8]) {
        self.writes += 1;
        while let [opcode, _, low, high, ..] = *bytes {
            self.number = self.number.wrapping_add(1);
            match opcode {
                16 => self.say(1, 0, &321_u32.to_ne_bytes()),
                20 => {
                    let length = PROPERTY as u32;
                    self.say(1, length / 4, &[0; 0]);
                    let end = self.to_read.len();
                    self.to_read[end - 31] = 8;
                    self.to_read[end - 16..end - 12].copy_from_slice(&length.to_ne_bytes());
                    self.to_read.resize(end + PROPERTY, 7);
                }
                43 | 98 => self.say(1, 0, &[]),
                _ => {}
            }
            bytes = &bytes[usize::from(u16::from_ne_bytes([low, high])) * 4..];
        }
    }

    /// The first 32 bytes of a packet: its first byte, the length that it says, and what follows its first 8 bytes.
    fn say(&mut self, first: u8, units: u32, data: &[u8]) {
        let mut packet = [0; 32];
        packet[0] = first;
        packet[2..4].copy_from_slice(&self.number.to_ne_bytes());
        packet[4..8].copy_from_slice(&units.to_ne_bytes());
        packet[8..8 + data.len()].copy_from_slice(data);
        self.to_read.extend_from_slice(&packet);
    }

    /// `ConfigureNotify`, of a window.
    fn happen(&mut self) {
        self.say(22, 5, &6_u32.to_ne_bytes());
    }

    fn read(&mut self, to: &mut [u8]) -> usize {
        self.reads += 1;
        let left = &self.to_read[self.start..];
        let count = left.len().min(to.len());
        to[..count].copy_from_slice(&left[..count]);
        self.start += count;
        if self.start == self.to_read.len() {
            self.to_read.clear();
            self.start = 0;
        }
        count
    }

    /// The waits, the writes and the reads so far.
    fn calls(&self) -> [usize; 3] {
        [self.waits, self.writes, self.reads]
    }
}

/// The server as x11rb's stream.
struct Shared(Rc<RefCell<Server>>);

impl Stream for Shared {
    fn poll(&self, _: PollMode) -> Result<()> {
        self.0.borrow_mut().waits += 1;
        Ok(())
    }

    fn read(&self, to: &mut [u8], _: &mut Vec<RawFdContainer>) -> Result<usize> {
        match self.0.borrow_mut().read(to) {
            0 => Err(Error::from(ErrorKind::WouldBlock)),
            count => Ok(count),
        }
    }

    fn write(&self, bytes: &[u8], _: &mut Vec<RawFdContainer>) -> Result<usize> {
        self.0.borrow_mut().write(bytes);
        Ok(bytes.len())
    }
}

/// What a server says of itself, without a screen.
fn setup() -> Vec<u8> {
    let mut bytes = vec![0; 40];
    bytes[0] = 1;
    bytes[2..4].copy_from_slice(&11_u16.to_ne_bytes());
    bytes[6..8].copy_from_slice(&8_u16.to_ne_bytes());
    bytes[12..16].copy_from_slice(&0x20_0000_u32.to_ne_bytes());
    bytes[16..20].copy_from_slice(&0x1f_ffff_u32.to_ne_bytes());
    bytes[26..28].copy_from_slice(&u16::MAX.to_ne_bytes());
    bytes
}

const PROPERTY_ASKED: xproto::GetProperty = xproto::GetProperty {
    delete: false,
    window: 6,
    property: 39,
    type_: 0,
    long_offset: 0,
    long_length: PROPERTY as u32 / 4,
};

const MOVED: xproto::ConfigureWindow = xproto::ConfigureWindow {
    window: 6,
    value_list: xproto::ConfigureWindowValues {
        x: Some(10),
        y: Some(20),
        width: Some(640),
        height: Some(480),
        border_width: None,
        sibling: None,
        stack_mode: None,
    },
};

const NAMED: xproto::InternAtom<'_> = xproto::InternAtom {
    only_if_exists: false,
    name: b"_NET_WM_NAME",
};

/// uwui-x11's connection, with what a program holds beside it to read the stream.
struct Ours {
    connection: Connection,
    server: Server,
    buffer: Box<[u8]>,
}

impl Ours {
    fn open() -> Self {
        let mut server = Server::default();
        let mut buffer = vec![0; READ].into_boxed_slice();
        let mut opening = Opening::new(b"", b"", &[], Limits::default()).unwrap();
        opening.sent(usize::MAX);
        opening.receive(&setup()).unwrap();
        loop {
            opening = match opening.advance().unwrap() {
                Progress::Open(connection, _) => {
                    return Self {
                        connection,
                        server,
                        buffer,
                    };
                }
                Progress::Waiting(opening) => opening,
            };
            server.write(opening.to_send());
            opening.sent(usize::MAX);
            let count = server.read(&mut buffer);
            opening.receive(&buffer[..count]).unwrap();
        }
    }

    fn flush(&mut self) {
        let to_send = self.connection.to_send();
        self.server.write(to_send);
        let count = to_send.len();
        self.connection.sent(count);
    }

    /// Gives `take` every message that came.
    fn read(&mut self, mut take: impl FnMut(Message<'_>)) {
        loop {
            let count = self.server.read(&mut self.buffer);
            if count == 0 {
                return;
            }
            self.connection.receive(&self.buffer[..count]).unwrap();
            while let Some(message) = self.connection.next_message().unwrap() {
                take(message);
            }
        }
    }

    fn run(&mut self, case: &str) {
        match case {
            "orders" => {
                for _ in 0..TOGETHER {
                    self.connection.send(black_box(&MOVED)).unwrap();
                }
                self.flush();
                self.server.happen();
                self.read(assert_moved);
            }
            "events" => {
                (0..TOGETHER).for_each(|_| self.server.happen());
                self.read(assert_moved);
            }
            "questions" => {
                let asked = self.connection.ask(black_box(&NAMED)).unwrap();
                self.flush();
                self.read(|message| assert_eq!(atom(message, asked), 321));
            }
            "answers" => {
                let mut asked = [None; TOGETHER];
                for asked in &mut asked {
                    *asked = Some(self.connection.ask(black_box(&NAMED)).unwrap());
                }
                self.flush();
                let mut asked = asked.into_iter().flatten();
                self.read(|message| assert_eq!(atom(message, asked.next().unwrap()), 321));
            }
            _ => {
                let asked = self.connection.ask(black_box(&PROPERTY_ASKED)).unwrap();
                self.flush();
                self.read(|message| {
                    let Message::Answer(answer) = message else {
                        panic!("{message:?}");
                    };
                    let reply = answer.to(asked).unwrap().unwrap();
                    assert_eq!(black_box(reply.value).len(), PROPERTY);
                });
            }
        }
    }
}

fn assert_moved(message: Message<'_>) {
    let Message::Happened(happened) = message else {
        panic!("{message:?}");
    };
    assert!(matches!(
        black_box(happened).event,
        Event::ConfigureNotify(_)
    ));
}

fn atom(message: Message<'_>, asked: Asked<xproto::InternAtom<'static>>) -> u32 {
    let Message::Answer(answer) = message else {
        panic!("{message:?}");
    };
    answer.to(asked).unwrap().unwrap().atom
}

struct Theirs {
    connection: RustConnection<Shared>,
    server: Rc<RefCell<Server>>,
}

impl Theirs {
    fn open() -> Self {
        let server = Rc::new(RefCell::new(Server::default()));
        let said = setup();
        let (setup, _) = theirs::Setup::try_parse(&said).unwrap();
        let stream = Shared(Rc::clone(&server));
        let connection = RustConnection::for_connected_stream(stream, setup).unwrap();
        Self { connection, server }
    }

    fn run(&mut self, case: &str) {
        let connection = &self.connection;
        let name = black_box(NAMED.name);
        match case {
            "orders" => {
                for _ in 0..TOGETHER {
                    let moved = theirs::ConfigureWindowAux::new()
                        .x(10)
                        .y(20)
                        .width(640)
                        .height(480);
                    // Dropped, it leaves an error to come as an event.
                    let _ = connection.configure_window(6, black_box(&moved)).unwrap();
                }
                connection.flush().unwrap();
                self.server.borrow_mut().happen();
                self.assert_moved();
            }
            "events" => {
                (0..TOGETHER).for_each(|_| self.server.borrow_mut().happen());
                (0..TOGETHER).for_each(|_| self.assert_moved());
            }
            "questions" => {
                let asked = connection.intern_atom(false, name).unwrap();
                assert_eq!(asked.reply().unwrap().atom, 321);
            }
            "answers" => {
                let asked = [(); TOGETHER].map(|()| connection.intern_atom(false, name).unwrap());
                for asked in asked {
                    assert_eq!(asked.reply().unwrap().atom, 321);
                }
            }
            _ => {
                let length = PROPERTY as u32 / 4;
                let asked = connection.get_property(false, 6, 39_u32, 0_u32, 0, length);
                let reply = asked.unwrap().reply().unwrap();
                assert_eq!(black_box(reply.value).len(), PROPERTY);
            }
        }
    }

    fn assert_moved(&self) {
        let event = self.connection.poll_for_event().unwrap();
        assert!(matches!(
            black_box(event),
            Some(x11rb::protocol::Event::ConfigureNotify(_))
        ));
    }
}

/// The server alone, given the bytes that a case makes and read whole.
struct Alone {
    server: Server,
    requests: Vec<u8>,
    buffer: Box<[u8]>,
}

impl Alone {
    fn open(case: &str) -> Self {
        let mut ours = Ours::open();
        for _ in 0..together(case) {
            match case {
                "orders" => drop(ours.connection.send(&MOVED)),
                "questions" | "answers" => drop(ours.connection.ask(&NAMED)),
                "property" => drop(ours.connection.ask(&PROPERTY_ASKED)),
                _ => {}
            }
        }
        Self {
            server: Server::default(),
            requests: ours.connection.to_send().to_vec(),
            buffer: ours.buffer,
        }
    }

    fn run(&mut self, case: &str) {
        self.server.write(black_box(&self.requests));
        match case {
            // One, by which x11rb learns that the orders arrived, and forgets them.
            "orders" => self.server.happen(),
            "events" => (0..TOGETHER).for_each(|_| self.server.happen()),
            _ => {}
        }
        while self.server.read(&mut self.buffer) > 0 {
            black_box(&self.buffer);
        }
    }
}

/// How many messages a round of the case is.
fn together(case: &str) -> usize {
    match case {
        "orders" | "events" | "answers" => TOGETHER,
        _ => 1,
    }
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [who, case, count] = &arguments[..] else {
        panic!("cost <ours|theirs|server> <orders|events|questions|answers|property> <messages>");
    };
    let messages: usize = count.parse().expect("a number of messages");
    let rounds = messages / together(case);
    let (taken, calls) = match who.as_str() {
        "ours" => {
            let mut ours = Ours::open();
            measure(
                &mut ours,
                rounds,
                |ours| ours.run(case),
                |ours| ours.server.calls(),
            )
        }
        "theirs" => {
            let mut theirs = Theirs::open();
            measure(
                &mut theirs,
                rounds,
                |theirs| theirs.run(case),
                |theirs| theirs.server.borrow().calls(),
            )
        }
        _ => {
            let mut alone = Alone::open(case);
            measure(
                &mut alone,
                rounds,
                |alone| alone.run(case),
                |alone| alone.server.calls(),
            )
        }
    };
    let [waits, writes, reads] = calls.map(|calls| calls as f64 / messages as f64);
    let taken = taken.as_nanos() as f64 / messages as f64;
    println!("{taken:.2} {waits:.2} {writes:.2} {reads:.2}");
}

/// The time of the rounds, and the calls to the stream that they made.
fn measure<T>(
    subject: &mut T,
    rounds: usize,
    mut run: impl FnMut(&mut T),
    calls: impl Fn(&T) -> [usize; 3],
) -> (Duration, [usize; 3]) {
    // What grows to its size does so before.
    run(subject);
    let before = calls(subject);
    let start = Instant::now();
    (0..rounds).for_each(|_| run(subject));
    let taken = start.elapsed();
    let after = calls(subject);
    (taken, std::array::from_fn(|at| after[at] - before[at]))
}
