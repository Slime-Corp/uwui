//! Another program of the session, which a test plays: a portal, or one that passes itself off as it.
//!
//! The tests of the crates beside this one take this file too: it uses `uwui-dbus` alone.

use uwui_dbus::{BUS_INTERFACE, BUS_NAME, BUS_PATH, Body, Connection, Kind, Message};

pub struct Program {
    pub connection: Connection,
}

impl Program {
    /// One that speaks through `connection` and holds no name.
    pub fn nameless(connection: Connection) -> Program {
        Program { connection }
    }

    /// One that holds `name`, which it takes from whoever does.
    pub fn holding(name: &str, connection: Connection) -> Program {
        let mut program = Program { connection };
        // Lets another replace it, and replaces the one that is there.
        let request = Body::new((name, 0x1_u32 | 0x2)).expect("a body");
        program.send(&Message::method_call(
            BUS_NAME,
            BUS_PATH,
            BUS_INTERFACE,
            "RequestName",
            request,
        ));
        program
    }

    pub fn send(&mut self, message: &Message) {
        self.connection.send(message).expect("sent");
        self.connection.flush().expect("a write");
    }

    /// The calls that came, without waiting.
    pub fn calls(&mut self) -> Vec<Message> {
        let came = self.connection.read().expect("a read");
        self.connection.flush().expect("a write");
        came.into_iter()
            .filter(|message| message.kind == Kind::MethodCall)
            .collect()
    }
}
