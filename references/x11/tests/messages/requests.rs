//! What a client writes.

use uwui_x11::protocol::EXTENSIONS;
use uwui_x11::wire::{Extension, Numbers, Question, Server, Write, write_request};
use x11rb_protocol::x11_utils::{
    BigRequests, ReplyRequest, Request, Serialize, VoidRequest, parse_request_header,
};

use crate::common::source::with_source;
use crate::pairs::Same;
use crate::random::{CASES, Random};
use crate::{ours, theirs};

/// Every extension, each with a major opcode of its own.
fn opcodes() -> impl Iterator<Item = (u8, &'static &'static Extension)> {
    (130..).zip(EXTENSIONS)
}

/// One that has every extension, and takes requests of any length.
fn server() -> Server {
    let mut server = Server::default();
    server.take_longer_requests(&ours::bigreq::EnableReply {
        maximum_request_length: u32::MAX,
    });
    for (major_opcode, extension) in opcodes() {
        let numbers = Numbers {
            major_opcode,
            first_event: 64,
            first_error: 128,
        };
        server.set_extension(extension, Some(numbers)).unwrap();
    }
    server
}

/// The bytes that x11rb writes, for the extension that it says the request is of.
fn serialized<R: Request>(theirs: R) -> Vec<u8> {
    let major = match R::EXTENSION_NAME {
        Some(name) => {
            let mut all = opcodes();
            all.find(|(_, extension)| extension.name == name).unwrap().0
        }
        // The core protocol's requests have opcodes of their own.
        None => 0,
    };
    theirs.serialize(major).0
}

#[test]
fn every_request_writes_the_bytes_that_x11rb_reads_and_writes() {
    let server = server();
    macro_rules! judge {
        ($($module:ident::$name:ident,)*) => {
            with_source(|from| {$(
                let name = concat!(stringify!($module), "::", stringify!($name));
                for _ in 0..CASES {
                    let request = ours::$module::$name::random(from);
                    let mut bytes = Vec::new();
                    write_request(&request, &server, &mut bytes).unwrap();
                    let (header, body) = parse_request_header(&bytes, BigRequests::NotEnabled).unwrap();
                    assert_eq!(header.remaining_length as usize * 4, body.len(), "{request:?}");
                    let theirs = theirs::$module::$name::try_parse_request(header, body)
                        .unwrap_or_else(|error| panic!("{name}: {error}: {request:?}"));
                    assert!(request.same(&theirs), "{name}: {request:?} is not {theirs:?}");
                    assert_eq!(bytes, serialized(theirs), "{request:?}");
                }
            )*});
        };
    }
    every_request!(judge);
}

#[test]
fn a_request_too_long_for_the_usual_length_has_the_longer_one() {
    let data = vec![7; 300_000];
    let request = ours::xproto::ChangeProperty {
        mode: ours::xproto::PropMode::REPLACE,
        window: 1,
        property: 2,
        type_: 3,
        format: 8,
        data_len: 300_000,
        data: &data,
    };
    let mut bytes = Vec::new();
    write_request(&request, &server(), &mut bytes).unwrap();
    let (header, body) = parse_request_header(&bytes, BigRequests::Enabled).unwrap();
    assert_eq!(header.remaining_length as usize * 4, body.len());
    let theirs = theirs::xproto::ChangeProperty::try_parse_request(header, body).unwrap();
    assert!(request.same(&theirs));
    // x11rb's connection adds the length, which its request leaves at 0.
    let (without, _) = Request::serialize(theirs, 0);
    assert_eq!(bytes[..4], without[..4]);
    assert_eq!(bytes[8..], without[4..]);
}

#[test]
fn the_first_message_of_a_connection_is_x11rbs() {
    with_source(|from| {
        for _ in 0..CASES {
            let request = ours::xproto::SetupRequest::random(from);
            let mut bytes = Vec::new();
            request.write(&mut bytes).unwrap();
            let theirs = theirs::xproto::SetupRequest {
                byte_order: request.byte_order,
                protocol_major_version: request.protocol_major_version,
                protocol_minor_version: request.protocol_minor_version,
                authorization_protocol_name: request.authorization_protocol_name.to_vec(),
                authorization_protocol_data: request.authorization_protocol_data.to_vec(),
            };
            assert_eq!(bytes, theirs.serialize(), "{request:?}");
        }
    });
}

/// By what a request is answered holds once this builds.
#[test]
fn every_request_has_x11rbs_answer_or_none() {
    fn is_answered_alike<O, T>()
    where
        O: Question,
        T: ReplyRequest,
        for<'b> O::Reply<'b>: Same<T::Reply>,
    {
    }
    fn is_not_answered<T: VoidRequest>() {}

    /// Whether a type of uwui-x11's has an answer: its own constant where it has, else the trait's.
    struct Asks<T>(std::marker::PhantomData<T>);
    trait Order {
        const IS_ANSWERED: bool = false;
    }
    impl<T> Order for Asks<T> {}
    impl<T: Question> Asks<T> {
        const IS_ANSWERED: bool = true;
    }

    macro_rules! questions {
        ($($module:ident::$name:ident,)*) => {
            $(
                is_answered_alike::<ours::$module::$name, theirs::$module::$name>();
                assert!(Asks::<ours::$module::$name>::IS_ANSWERED);
            )*
        };
    }
    every_question!(questions);
    macro_rules! orders {
        ($($module:ident::$name:ident,)*) => {
            $(
                is_not_answered::<theirs::$module::$name>();
                assert!(!Asks::<ours::$module::$name>::IS_ANSWERED, stringify!($name));
            )*
        };
    }
    every_order!(orders);
}
