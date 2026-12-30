//! An Xwayland for a test alone.

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

use uwui_x11::connection::{Asked, Connection, Limits, Message, NotOpened, Opening, Progress};
use uwui_x11::wire::Extension;
use x11rb::connection::Connection as _;
use x11rb::errors::ConnectError;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::ConnectionExt as _;
use x11rb::rust_connection::{DefaultStream, RustConnection};

use crate::ours::{self, composite, res, sync, xfixes};

/// How long a server may take to say something: past it, the test fails rather than wait for ever.
const PATIENCE: Duration = Duration::from_secs(20);

/// `MappingNotify`, which a server sends to every client as its keyboard changes, whenever that is.
pub const MAPPING: ours::Event = ours::Event::Other(34);

pub struct Server {
    process: Child,
    /// Held so that the server never writes to a pipe that is closed.
    _said: BufReader<ChildStdout>,
    display: u32,
    /// Its first client: see [`start`](Self::start).
    witness: Option<RustConnection>,
}

impl Server {
    /// Starts one, and waits until it has the compositor's keyboard, which it takes at its own time once it is ready. Its
    /// client is then told so, and the names of the keyboard take the numbers of a few atoms: two servers would give
    /// the test different ones.
    pub fn start() -> Self {
        let mut server = Self::launch(&[]);
        let witness = server.theirs();
        // One that had it before this client came does not tell it: nothing is waited for past this time.
        let end = Instant::now() + Duration::from_secs(2);
        loop {
            match witness.poll_for_event().expect("the server is there") {
                Some(Event::MappingNotify(_)) => break,
                _ if Instant::now() > end => break,
                _ => std::thread::sleep(Duration::from_millis(2)),
            }
        }
        // Once this is answered, it is done with the keyboard.
        witness.get_input_focus().unwrap().reply().unwrap();
        // It stays, as the ids that the next client is given are those of its place.
        server.witness = Some(witness);
        server
    }

    /// Starts one, with these arguments beside its own.
    pub fn launch(arguments: &[&str]) -> Self {
        assert!(
            std::env::var_os("WAYLAND_DISPLAY").is_some(),
            "WAYLAND_DISPLAY names no compositor: `scripts/check.sh windowed` starts one"
        );
        let mut process = Command::new("Xwayland")
            // It chooses a number that is free, and writes it once it is ready.
            .args(["-displayfd", "1", "-noreset", "-nolisten", "tcp"])
            // Without the graphics card, which nothing here needs.
            .args(["-geometry", "800x600", "-shm"])
            .args(arguments)
            .stdout(Stdio::piped())
            // It says much of the keyboard's layout at each start.
            .stderr(Stdio::null())
            .spawn()
            .expect("the development shell has Xwayland");
        let mut said = BufReader::new(process.stdout.take().expect("it is a pipe"));
        let mut display = String::new();
        said.read_line(&mut display).expect("Xwayland says it");
        let display = display.trim().parse();
        Self {
            process,
            _said: said,
            display: display.expect("Xwayland says its number once it is ready"),
            witness: None,
        }
    }

    fn path(&self) -> PathBuf {
        PathBuf::from(format!("/tmp/.X11-unix/X{}", self.display))
    }

    fn stream(&self) -> UnixStream {
        let stream = UnixStream::connect(self.path()).expect("the server listens");
        stream.set_read_timeout(Some(PATIENCE)).unwrap();
        stream.set_write_timeout(Some(PATIENCE)).unwrap();
        stream
    }

    /// A connection of x11rb's.
    pub fn theirs(&self) -> RustConnection {
        self.theirs_with(b"").expect("x11rb connects")
    }

    pub fn theirs_with(&self, proof: &[u8]) -> Result<RustConnection, ConnectError> {
        let (stream, _) = DefaultStream::from_unix_stream(self.stream()).unwrap();
        let name = proof_name(proof).to_vec();
        RustConnection::connect_to_stream_with_auth_info(stream, 0, name, proof.to_vec())
    }

    /// A connection of uwui-x11's, and what the server said of itself.
    pub fn ours(&self, proof: &[u8]) -> Result<(Ours, Vec<u8>), NotOpened> {
        let wanted: [&Extension; 4] = [
            &composite::EXTENSION,
            &res::EXTENSION,
            &sync::EXTENSION,
            &xfixes::EXTENSION,
        ];
        let mut stream = self.stream();
        let mut opening =
            Opening::new(proof_name(proof), proof, &wanted, Limits::default()).unwrap();
        loop {
            stream.write_all(opening.to_send()).unwrap();
            opening.sent(opening.to_send().len());
            opening.receive(&read(&mut stream)).unwrap();
            match opening.advance()? {
                Progress::Waiting(still) => opening = still,
                Progress::Open(connection, setup) => {
                    return Ok((Ours { connection, stream }, setup));
                }
            }
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        // Killed, it leaves its socket, whose number is its own while it lives.
        let _ = std::fs::remove_file(self.path());
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

fn proof_name(proof: &[u8]) -> &'static [u8] {
    if proof.is_empty() {
        b""
    } else {
        b"MIT-MAGIC-COOKIE-1"
    }
}

/// What the server sends next, which it does before long.
fn read(stream: &mut UnixStream) -> Vec<u8> {
    let mut bytes = vec![0; 1 << 16];
    let count = stream.read(&mut bytes).expect("the server says something");
    assert_ne!(count, 0, "the server closed the connection");
    bytes.truncate(count);
    bytes
}

/// A connection of uwui-x11's with its stream, used by a test that waits.
pub struct Ours {
    pub connection: Connection,
    stream: UnixStream,
}

impl Ours {
    pub fn flush(&mut self) {
        self.stream.write_all(self.connection.to_send()).unwrap();
        self.connection.sent(self.connection.to_send().len());
    }

    /// Gives `take` every message but [`MAPPING`], until it says that it has what it wants.
    pub fn wait<T>(&mut self, mut take: impl FnMut(Message<'_>) -> Option<T>) -> T {
        self.flush();
        loop {
            while let Some(message) = self.connection.next_message().expect("the server is true") {
                if matches!(message, Message::Happened(happened) if happened.event == MAPPING) {
                    continue;
                }
                if let Some(taken) = take(message) {
                    return taken;
                }
            }
            self.connection.receive(&read(&mut self.stream)).unwrap();
        }
    }

    /// Every message until the answer to a last question, which is left out.
    pub fn settle(&mut self, mut take: impl FnMut(Message<'_>)) {
        let last: Asked<_> = self
            .connection
            .ask(&crate::ours::xproto::GetInputFocus)
            .unwrap();
        self.wait(|message| match message {
            Message::Answer(answer) if answer.request() == last.number() => Some(()),
            message => {
                take(message);
                None
            }
        });
    }
}
