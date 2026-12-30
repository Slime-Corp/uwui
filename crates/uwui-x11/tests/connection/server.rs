//! A server for the tests: what it says is laid out by hand, true or false.

use std::collections::VecDeque;

use uwui_x11::connection::{Connection, Limits, NotOpened, Opening, Progress};
use uwui_x11::protocol::{composite, res, sync, xfixes};
use uwui_x11::wire::Extension;

/// The ids that the server gives, unless a test says otherwise.
pub const IDS: (u32, u32) = (0x20_0000, 0x1f_ffff);

/// The extensions beside the two that a connection uses itself.
pub const WANTED: [&Extension; 4] = [
    &composite::EXTENSION,
    &res::EXTENSION,
    &sync::EXTENSION,
    &xfixes::EXTENSION,
];

/// What follows the first byte of a request of the core protocol.
pub const GET_INPUT_FOCUS: u8 = 43;
pub const QUERY_EXTENSION: u8 = 98;

/// The numbers of the server's extensions, by their names: the first byte of a request, the first event, the
/// first error.
pub const NUMBERS: [(&str, [u8; 3]); 6] = [
    ("BIG-REQUESTS", [133, 0, 0]),
    ("XC-MISC", [136, 0, 0]),
    ("Composite", [142, 0, 0]),
    ("X-Resource", [146, 0, 0]),
    ("SYNC", [134, 83, 134]),
    ("XFIXES", [138, 87, 140]),
];

pub fn put(bytes: &mut [u8], at: usize, value: &[u8]) {
    bytes[at..at + value.len()].copy_from_slice(value);
}

/// An answer to request `number`, whose data after its first 8 bytes is `data`.
pub fn answer(number: u64, data: &[u8]) -> Vec<u8> {
    let mut packet = vec![0; 8];
    packet[0] = 1;
    put(&mut packet, 2, &(number as u16).to_ne_bytes());
    packet.extend_from_slice(data);
    packet.resize(packet.len().next_multiple_of(4).max(32), 0);
    let units = (packet.len() - 32) as u32 / 4;
    put(&mut packet, 4, &units.to_ne_bytes());
    packet
}

/// The error `code` of request `number`, of the value 0x1234.
pub fn error(number: u64, code: u8) -> Vec<u8> {
    let mut packet = vec![0; 32];
    packet[1] = code;
    put(&mut packet, 2, &(number as u16).to_ne_bytes());
    put(&mut packet, 4, &0x1234_u32.to_ne_bytes());
    put(&mut packet, 8, &7_u16.to_ne_bytes());
    packet[10] = 99;
    packet
}

/// An event of this first byte, said after request `number`: all else in it is 0.
pub fn event(number: u64, first: u8) -> Vec<u8> {
    let mut packet = vec![0; 32];
    packet[0] = first;
    put(&mut packet, 2, &(number as u16).to_ne_bytes());
    packet
}

/// What a server says of itself, without a screen.
pub fn setup((base, mask): (u32, u32)) -> Vec<u8> {
    let mut bytes = vec![0; 40];
    bytes[0] = 1;
    put(&mut bytes, 2, &11_u16.to_ne_bytes());
    put(&mut bytes, 12, &base.to_ne_bytes());
    put(&mut bytes, 16, &mask.to_ne_bytes());
    put(&mut bytes, 24, &6_u16.to_ne_bytes());
    put(&mut bytes, 26, &u16::MAX.to_ne_bytes());
    bytes.extend_from_slice(b"vendor\0\0");
    let units = (bytes.len() as u16 - 8) / 4;
    put(&mut bytes, 6, &units.to_ne_bytes());
    bytes
}

/// Reads what a client sends.
#[derive(Default)]
pub struct Server {
    bytes: Vec<u8>,
    /// The number of the last request that it read.
    pub number: u64,
}

impl Server {
    /// Takes `bytes` and gives the requests that they end, each with its number.
    pub fn read(&mut self, bytes: &[u8]) -> Vec<(u64, Vec<u8>)> {
        self.bytes.extend_from_slice(bytes);
        let mut requests = Vec::new();
        let mut at = 0;
        while let Some(head) = self.bytes.get(at..at + 4) {
            let units = match u16::from_ne_bytes([head[2], head[3]]) {
                0 => {
                    let longer = self.bytes[at + 4..at + 8].try_into().expect("four bytes");
                    u32::from_ne_bytes(longer) as usize
                }
                units => units.into(),
            };
            let Some(request) = self.bytes.get(at..at + units * 4) else {
                break;
            };
            self.number += 1;
            requests.push((self.number, request.to_vec()));
            at += units * 4;
        }
        self.bytes.drain(..at);
        requests
    }

    /// Everything that the connection has to send, as requests.
    pub fn read_all(&mut self, connection: &mut Connection) -> Vec<(u64, Vec<u8>)> {
        let requests = self.read(connection.to_send());
        connection.sent(connection.to_send().len());
        requests
    }
}

/// What a true server answers to a request of an opening. `without` is an extension that it does not have.
pub fn answer_opening(number: u64, request: &[u8], without: &str) -> Vec<u8> {
    let mut data = [0; 24];
    if request[0] == QUERY_EXTENSION {
        let length = usize::from(u16::from_ne_bytes([request[4], request[5]]));
        let name = std::str::from_utf8(&request[8..8 + length]).expect("a name of ours");
        if let Some((_, numbers)) = NUMBERS.iter().find(|(n, _)| *n == name && name != without) {
            data[0] = 1;
            data[1..4].copy_from_slice(numbers);
        }
        return answer(number, &data);
    }
    let (name, _) = NUMBERS
        .iter()
        .find(|(_, [major, ..])| *major == request[0])
        .expect("only extensions are asked for");
    assert_eq!(request[1], 0, "{name}: the first request asks the version");
    match *name {
        "BIG-REQUESTS" => put(&mut data, 0, &0x3f_ffff_u32.to_ne_bytes()),
        // The versions that are asked are given back, as they are laid out.
        "X-Resource" | "SYNC" => {
            data[0] = request[4];
            // `X-Resource` has numbers of 2 bytes in its answer, of 1 in its question.
            let minor = if *name == "SYNC" { 1 } else { 2 };
            data[minor] = request[5];
            if cfg!(target_endian = "big") && *name != "SYNC" {
                data[..4].copy_from_slice(&[0, request[4], 0, request[5]]);
            }
        }
        _ => put(&mut data, 0, &request[4..]),
    }
    answer(number, &data)
}

/// Leads an opening to its end, `answer` saying what the server answers to each request.
pub fn lead(
    mut opening: Opening,
    setup: &[u8],
    server: &mut Server,
    mut answer: impl FnMut(u64, &[u8]) -> Vec<u8>,
) -> Result<(Connection, Vec<u8>), NotOpened> {
    opening.sent(opening.to_send().len());
    let mut to_come = VecDeque::from([setup.to_vec()]);
    // One packet at a time, so that few of them are held.
    while let Some(bytes) = to_come.pop_front() {
        opening.receive(&bytes).expect("there is room");
        opening = match opening.advance()? {
            Progress::Open(connection, setup) => return Ok((connection, setup)),
            Progress::Waiting(opening) => opening,
        };
        let requests = server.read(opening.to_send());
        opening.sent(opening.to_send().len());
        to_come.extend(
            requests
                .iter()
                .map(|(number, request)| answer(*number, request)),
        );
    }
    panic!("it waits for nothing");
}

/// A connection open to a true server, which gives these ids.
pub fn open_with(limits: Limits, ids: (u32, u32), without: &str) -> (Connection, Server) {
    let mut server = Server::default();
    let opening = Opening::new(b"", b"", &WANTED, limits).expect("no proof is short");
    let answer = |number, request: &[u8]| answer_opening(number, request, without);
    let (connection, _) = lead(opening, &setup(ids), &mut server, answer).expect("it opens");
    (connection, server)
}

pub fn open() -> (Connection, Server) {
    open_with(Limits::default(), IDS, "")
}
