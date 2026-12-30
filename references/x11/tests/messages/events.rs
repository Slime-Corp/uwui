//! The events, by their number.

use uwui_x11::protocol::{Event, sync, xfixes};
use uwui_x11::wire::{Numbers, Server};
use x11rb_protocol::protocol::Event as Theirs;
use x11rb_protocol::x11_utils::{ExtInfoProvider, ExtensionInformation};

use crate::common::source::with_source;
use crate::pairs::Same;
use crate::random::CASES;

const SYNC: Numbers = Numbers {
    major_opcode: 134,
    first_event: 83,
    first_error: 134,
};
const XFIXES: Numbers = Numbers {
    major_opcode: 138,
    first_event: 87,
    first_error: 140,
};

fn server() -> Server {
    let mut server = Server::default();
    server.set_extension(&sync::EXTENSION, Some(SYNC)).unwrap();
    server
        .set_extension(&xfixes::EXTENSION, Some(XFIXES))
        .unwrap();
    server
}

/// What x11rb asks for the same.
struct Known;

impl ExtInfoProvider for Known {
    fn get_from_major_opcode(&self, _: u8) -> Option<(&str, ExtensionInformation)> {
        None
    }

    fn get_from_event_code(&self, code: u8) -> Option<(&str, ExtensionInformation)> {
        let of = |numbers: Numbers| ExtensionInformation {
            major_opcode: numbers.major_opcode,
            first_event: numbers.first_event,
            first_error: numbers.first_error,
        };
        if code >= XFIXES.first_event {
            Some(("XFIXES", of(XFIXES)))
        } else if code >= SYNC.first_event {
            Some(("SYNC", of(SYNC)))
        } else {
            None
        }
    }

    fn get_from_error_code(&self, _: u8) -> Option<(&str, ExtensionInformation)> {
        None
    }
}

/// Compares each event that uwui-x11 knows with x11rb's of the same name, and writes those of the core
/// protocol again. The test fails on a new one until it is there.
macro_rules! judge {
    ($event:expr, $theirs:expr; core: $($core:ident)*; extensions: $($extension:ident)*) => {
        match ($event, $theirs) {
            $((Event::$core(ours), Theirs::$core(theirs)) => {
                assert!(ours.same(&theirs), "{ours:?} is not {theirs:?}");
                // The packet written is a new one: neither sent yet nor numbered.
                let mut again = <[u8; 32]>::from(theirs);
                again[0] &= 0x7f;
                if !matches!($event, Event::KeymapNotify(_)) {
                    again[2..4].fill(0);
                }
                assert_eq!(ours.packet().unwrap(), again, "{ours:?}");
            })*
            $((Event::$extension(ours), Theirs::$extension(theirs)) => {
                assert!(ours.same(&theirs), "{ours:?} is not {theirs:?}");
            })*
            (Event::Other(code), theirs) => {
                // Known to x11rb alone, or to neither.
                assert!(
                    !matches!(theirs, $(Theirs::$core(_))|* | $(Theirs::$extension(_))|*),
                    "{code} is {theirs:?}"
                );
                assert_eq!(code, theirs.response_type());
            }
            (ours, theirs) => panic!("{ours:?} is not {theirs:?}"),
        }
    };
}

#[test]
fn every_number_is_the_event_that_x11rb_reads() {
    let server = server();
    with_source(|from| {
        // 0 is an error and 1 a reply; 35 has more than 32 bytes, and none that uwui-x11 asks for.
        for code in (2..=127).filter(|code| *code != 35) {
            for case in 0..CASES / 10 {
                let mut packet: [u8; 32] = from.bytes(32).try_into().unwrap();
                // Half of them sent by another client.
                packet[0] = code | if case % 2 == 0 { 0x80 } else { 0 };
                let ours = Event::read(&packet, &server).unwrap();
                let theirs = Theirs::parse(&packet, &Known).unwrap();
                judge! {
                    ours, theirs;
                    core: CirculateNotify CirculateRequest ClientMessage ConfigureNotify ConfigureRequest
                        CreateNotify DestroyNotify KeymapNotify MapNotify MapRequest PropertyNotify
                        ReparentNotify SelectionClear SelectionNotify SelectionRequest UnmapNotify;
                    extensions: SyncAlarmNotify XfixesSelectionNotify
                }
            }
        }
    });
}
