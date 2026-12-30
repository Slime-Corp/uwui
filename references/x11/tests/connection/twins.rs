//! The same requests made of two servers, by uwui-x11 and by x11rb, and what comes back compared.
//!
//! What x11rb gives is its raw packets, read by uwui-x11's types: `references/x11/tests/messages` compares how each
//! library reads and writes one. Here, it is which packet comes, in what order, and as whose answer.

use std::collections::BTreeMap;
use std::fmt::Debug;
use std::io::IoSlice;

use uwui_x11::connection::{Happened, Message};
use uwui_x11::wire::{
    Extension, Order, Question, Read, Reader, Request, Server as Told, write_request,
};
use x11rb::connection::{Connection as _, ReplyOrError, RequestConnection as _};
use x11rb::protocol::composite::ConnectionExt as _;
use x11rb::protocol::res::ConnectionExt as _;
use x11rb::protocol::sync::ConnectionExt as _;
use x11rb::protocol::xfixes::ConnectionExt as _;
use x11rb::protocol::xproto::{ConnectionExt as _, GetInputFocusReply};
use x11rb::rust_connection::RustConnection;
use x11rb::x11_utils::Serialize;

use crate::ours::{Event, composite, res, sync, xfixes, xproto};
use crate::server::{Ours, Server};

/// Two servers that are given the same requests in the same order, so that what they give is the same.
pub struct Twins {
    ours: Ours,
    theirs: RustConnection,
    /// Another program on each server, the same code for both.
    others: [RustConnection; 2],
    /// The place of each request among those of the test, by its number: each library makes some of its own.
    our_places: Places,
    their_places: Places,
    /// What came to uwui-x11 before the test asked for it.
    came: Vec<Came>,
    /// The first screen.
    pub screen: xproto::Screen,
    /// Ended last.
    _servers: [Server; 2],
}

/// An answer, and what came that is none.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Came {
    /// An event, whether a client made it up, and the last request of the test that the server had read.
    Event(Event, bool, usize),
    /// The code of an error, the value at fault, the request's two opcodes, and its place in the test.
    Error(u8, u32, (u8, u16), usize),
}

#[derive(Default)]
struct Places(BTreeMap<u64, usize>);

impl Places {
    fn keep(&mut self, number: u64) {
        self.0.insert(number, self.0.len() + 1);
    }

    /// The last request of the test, by the number of any.
    fn of(&self, number: u64) -> usize {
        let last = self.0.range(..=number).next_back();
        last.map_or(0, |(_, &place)| place)
    }

    fn came(&self, message: Message<'_>) -> Came {
        match message {
            Message::Happened(Happened {
                event,
                is_from_a_client,
                request,
                ..
            }) => Came::Event(
                without_time(event),
                is_from_a_client,
                self.of(request.value()),
            ),
            Message::Failure(why) => Came::Error(
                why.code,
                why.value,
                (why.major_opcode, why.minor_opcode),
                self.of(why.request.value()),
            ),
            message => panic!("{message:?} answers nothing"),
        }
    }

    /// The same of a packet of x11rb's.
    fn came_in(&self, packet: &[u8], number: u64, server: &Told) -> Came {
        let place = self.of(number);
        if packet[0] != 0 {
            let event = Event::read(packet, server).unwrap();
            return Came::Event(without_time(event), packet[0] & 0x80 != 0, place);
        }
        let number = |at: usize| u32::from_ne_bytes(packet[at..at + 4].try_into().unwrap());
        let minor = u16::from_ne_bytes([packet[8], packet[9]]);
        Came::Error(packet[1], number(4), (packet[10], minor), place)
    }
}

/// `MappingNotify`, which a server sends to every client as its keyboard changes, whenever that is.
pub const MAPPING: Event = Event::Other(34);

/// The event with 0 for the times that the server wrote, or 1: two servers do not start together.
fn without_time(mut event: Event) -> Event {
    let hide = |time: &mut u32| *time = (*time).min(1);
    match &mut event {
        Event::PropertyNotify(event) => hide(&mut event.time),
        Event::SelectionClear(event) => hide(&mut event.time),
        Event::SelectionRequest(event) => hide(&mut event.time),
        Event::SelectionNotify(event) => hide(&mut event.time),
        Event::SyncAlarmNotify(event) => hide(&mut event.timestamp),
        Event::XfixesSelectionNotify(event) => {
            hide(&mut event.timestamp);
            hide(&mut event.selection_timestamp);
        }
        _ => {}
    }
    event
}

impl Twins {
    pub fn start() -> Self {
        let servers = [(); 2].map(|()| Server::start());
        let (ours, said) = servers[0].ours(b"").expect("it opens");
        let theirs = servers[1].theirs();
        assert_eq!(said, theirs.setup().serialize());
        let setup = xproto::Setup::read(&mut Reader::new(&said)).unwrap();
        // uwui-x11 asks for the versions as it opens. x11rb leaves it to the program, and a server refuses most
        // requests of XFIXES before.
        let version = |extension: &Extension| ours.connection.version(extension).unwrap();
        let said = theirs
            .composite_query_version(0, 4)
            .unwrap()
            .reply()
            .unwrap();
        let both = (said.major_version, said.minor_version);
        assert_eq!(version(&composite::EXTENSION), both);
        let said = theirs.res_query_version(1, 2).unwrap().reply().unwrap();
        let both = (said.server_major.into(), said.server_minor.into());
        assert_eq!(version(&res::EXTENSION), both);
        let said = theirs.sync_initialize(3, 1).unwrap().reply().unwrap();
        let both = (said.major_version.into(), said.minor_version.into());
        assert_eq!(version(&sync::EXTENSION), both);
        let (major, minor) = xfixes::EXTENSION.version;
        let said = theirs
            .xfixes_query_version(major, minor)
            .unwrap()
            .reply()
            .unwrap();
        let both = (said.major_version, said.minor_version);
        assert_eq!(version(&xfixes::EXTENSION), both);

        Self {
            ours,
            theirs,
            others: [servers[0].theirs(), servers[1].theirs()],
            our_places: Places::default(),
            their_places: Places::default(),
            came: Vec::new(),
            screen: setup.roots[0].clone(),
            _servers: servers,
        }
    }

    /// The bytes of a request, which x11rb's connection sends as well.
    fn bytes(&self, request: &impl Request) -> Vec<u8> {
        let mut bytes = Vec::new();
        write_request(request, self.ours.connection.server(), &mut bytes).unwrap();
        // x11rb writes the longer length itself.
        if bytes[2..4] == [0; 2] {
            bytes.drain(4..8);
        }
        bytes
    }

    pub fn send(&mut self, order: &impl Order) {
        let bytes = self.bytes(order);
        let number = self.ours.connection.send(order).unwrap();
        self.our_places.keep(number.value());
        let bufs = [IoSlice::new(&bytes)];
        let sent = self
            .theirs
            .send_request_without_reply(&bufs, vec![])
            .unwrap();
        self.their_places.keep(sent.sequence_number());
        // Dropped, it leaves the error to come as an event.
        drop(sent);
    }

    /// Asks both, and gives `look` the answer once it is the same, or the code of the error in its place.
    pub fn ask<Q, L>(
        &mut self,
        question: &Q,
        look: impl FnOnce(<Q::Lasting as Question>::Reply<'_>) -> L,
    ) -> Result<L, u8>
    where
        Q: Question,
        for<'b> <Q::Lasting as Question>::Reply<'b>: PartialEq + Debug,
    {
        let bytes = self.bytes(question);
        let asked = self.ours.connection.ask(question).unwrap();
        self.our_places.keep(asked.number().value());
        let bufs = [IoSlice::new(&bytes)];
        // Its type is not looked at: the raw packet is taken.
        let cookie = self
            .theirs
            .send_request_with_reply::<GetInputFocusReply>(&bufs, vec![])
            .unwrap();
        let theirs = cookie.sequence_number();
        // Dropped, it would have the answer thrown away.
        std::mem::forget(cookie);
        self.their_places.keep(theirs);
        let (theirs, is_answered) = match self.theirs.wait_for_reply_or_raw_error(theirs).unwrap() {
            ReplyOrError::Reply(packet) => (packet, true),
            ReplyOrError::Error(packet) => (packet, false),
        };
        let (places, came) = (&self.our_places, &mut self.came);
        let their_error = || {
            let number = asked.number().value();
            places.came_in(&theirs, number, &Told::default())
        };
        let mut look = Some(look);
        self.ours.wait(|message| match message {
            Message::Answer(answer) => {
                let ours = answer.to(asked).expect("its own answer").unwrap();
                assert!(is_answered, "{ours:?} for {:?}", their_error());
                let theirs = Read::read(&mut Reader::new(&theirs)).unwrap();
                assert_eq!(ours, theirs);
                look.take().map(|look| Ok(look(ours)))
            }
            Message::Failure(why) if why.request == asked.number() => {
                assert!(!is_answered, "{why:?} for an answer");
                assert_eq!(places.came(message), their_error());
                Some(Err(why.code))
            }
            message => {
                came.push(places.came(message));
                None
            }
        })
    }

    /// Everything that came to each until now, in order, once it is the same.
    pub fn came(&mut self) -> Vec<Came> {
        let (places, came) = (&self.our_places, &mut self.came);
        self.ours.settle(|message| came.push(places.came(message)));
        let mut ours = std::mem::take(came);
        self.theirs.get_input_focus().unwrap().reply().unwrap();
        let mut theirs = Vec::new();
        while let Some((packet, number)) = self.theirs.poll_for_raw_event_with_sequence().unwrap() {
            let server = self.ours.connection.server();
            theirs.push(self.their_places.came_in(&packet, number, server));
        }
        let is_asked = |came: &Came| !matches!(came, Came::Event(MAPPING, ..));
        ours.retain(is_asked);
        theirs.retain(is_asked);
        assert_eq!(ours, theirs);
        ours
    }

    /// Lets the other program of each server do the same, and gives what both got, once it is the same.
    pub fn others<T: PartialEq + Debug>(&mut self, act: impl Fn(&RustConnection) -> T) -> T {
        // What was asked until now is done first.
        self.ours
            .settle(|message| self.came.push(self.our_places.came(message)));
        self.theirs.get_input_focus().unwrap().reply().unwrap();
        let [ours, theirs] = self.others.each_ref().map(|other| {
            let got = act(other);
            other.get_input_focus().unwrap().reply().unwrap();
            got
        });
        assert_eq!(ours, theirs);
        ours
    }

    pub fn new_id(&mut self) -> u32 {
        let id = self.ours.connection.new_id().unwrap();
        assert_eq!(id, self.theirs.generate_id().unwrap());
        id
    }
}
