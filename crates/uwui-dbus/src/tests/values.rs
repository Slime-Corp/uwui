use std::collections::HashMap;

use crate::value::Value;
use crate::wire::MAX_VALUES;
use crate::{Body, FromBus, Message, MessageError, ObjectPath, ToBus, Variant};

/// `body` as it comes to whoever receives it.
fn received(body: Body) -> Message {
    let message = Message::signal("/a", "a.b", "c", body);
    Message::decode(&message.encode(1).expect("written")).expect("read")
}

/// Checks that `value` comes back whole, alone, after a byte that moves it off its alignment, in a variant and in a
/// list, with the signature `signature`.
fn goes_and_comes<T: ToBus + FromBus + Clone + PartialEq + std::fmt::Debug>(
    signature: &str,
    value: T,
) {
    let alone = received(Body::new((value.clone(),)).unwrap());
    assert_eq!(alone.signature(), signature);
    assert_eq!(alone.body::<(T,)>(), Ok((value.clone(),)));
    let moved = received(Body::new((7_u8, value.clone(), true)).unwrap());
    assert_eq!(moved.body::<(u8, T, bool)>(), Ok((7, value.clone(), true)));
    let list = vec![value.clone(), value.clone()];
    let variant = Variant::new(list.clone());
    assert_eq!(variant.signature(), format!("a{signature}"));
    let variant = received(Body::new((1_u8, variant)).unwrap());
    let (_, variant) = variant.body::<(u8, Variant)>().unwrap();
    assert_eq!(variant.get::<Vec<T>>(), Some(list.clone()));
    assert_eq!(variant.clone().into_inner::<Vec<T>>(), Some(list));
    assert_eq!(variant.get::<Vec<Vec<T>>>(), None);
    assert_eq!(variant.clone().into_inner::<Vec<Vec<T>>>(), None);
}

#[test]
fn every_type_goes_and_comes_back() {
    goes_and_comes("y", 200_u8);
    goes_and_comes("b", true);
    goes_and_comes("n", -7_i16);
    goes_and_comes("q", 60_000_u16);
    goes_and_comes("i", i32::MIN);
    goes_and_comes("u", u32::MAX);
    goes_and_comes("x", i64::MIN);
    goes_and_comes("t", u64::MAX);
    goes_and_comes("d", -0.5_f64);
    goes_and_comes("s", "é, and more".to_owned());
    goes_and_comes("s", String::new());
    goes_and_comes("o", ObjectPath::new("/a/b_9").unwrap());
    goes_and_comes("ay", vec![1_u8, 2, 3]);
    goes_and_comes("ay", Vec::<u8>::new());
    goes_and_comes("at", Vec::<u64>::new());
    goes_and_comes("a(so)", Vec::<(String, ObjectPath)>::new());
    goes_and_comes(
        "(sa(iiay)ss)",
        (
            "a".to_owned(),
            vec![(1, 2, vec![0_u8; 8])],
            "b".to_owned(),
            String::new(),
        ),
    );
    goes_and_comes(
        "a{sv}",
        HashMap::from([
            ("on".to_owned(), Variant::new(true)),
            ("name".to_owned(), Variant::new("x")),
        ]),
    );
    goes_and_comes(
        "a{ua{sx}}",
        HashMap::from([(3_u32, HashMap::from([("a".to_owned(), 5_i64)]))]),
    );
    goes_and_comes("v", Variant::new(Variant::new((1_u8, "x"))));
    goes_and_comes(
        "(yyyyyyyyyy)",
        (0_u8, 1_u8, 2_u8, 3_u8, 4_u8, 5_u8, 6_u8, 7_u8, 8_u8, 9_u8),
    );
}

/// One structure and two arguments are the same bytes: programs tell them apart by the signature, which GTK 4 checks.
#[test]
fn one_structure_is_not_two_arguments() {
    let one = received(Body::new((("a", 1_u32),)).unwrap());
    let two = received(Body::new(("a", 1_u32)).unwrap());
    assert_eq!((one.signature(), two.signature()), ("(su)", "su"));
    assert!(one.body::<((String, u32),)>().is_ok());
    assert!(two.body::<(String, u32)>().is_ok());
    assert_eq!(
        one.body::<(String, u32)>(),
        Err(MessageError::OtherSignature {
            held: "(su)".to_owned(),
            asked: "su".to_owned()
        })
    );
    assert!(two.body::<((String, u32),)>().is_err());
    assert!(
        Message::signal("/a", "a.b", "c", Body::empty())
            .body::<(String,)>()
            .is_err()
    );
}

#[test]
fn a_text_that_holds_a_zero_is_refused_wherever_it_is() {
    assert!(Body::new(("a\0b",)).is_err());
    assert!(Body::new((vec![(1_u8, "\0")],)).is_err());
    assert!(Body::new((Variant::new("a\0"),)).is_err());
    assert!(Body::new((HashMap::from([("\0", 1_u8)]),)).is_err());
}

#[test]
fn what_is_too_deep_or_too_long_is_refused() {
    let nested = |depth: usize| (1..depth).fold(Variant::new(1_u8), |inner, _| Variant::new(inner));
    let deep = received(Body::new((nested(60),)).expect("60 variants"));
    assert!(deep.body::<(Variant,)>().is_ok());
    assert!(Body::new((nested(80),)).is_err());
    let long = vec![0_u8; crate::MAX_MESSAGE + 1];
    assert!(matches!(Body::new((long,)), Err(MessageError::TooLong(_))));
}

/// A long list of small values, which a message writes in two bytes each, is refused past the bound, not held.
#[test]
fn a_body_holds_no_more_values_than_its_bound() {
    assert!(size_of::<Value>() <= 32, "{}", size_of::<Value>());
    // The list itself is a value.
    let most = received(Body::new((vec![1_u16; MAX_VALUES - 1],)).unwrap());
    assert_eq!(most.body::<(Vec<u16>,)>().unwrap().0.len(), MAX_VALUES - 1);
    let more = received(Body::new((vec![1_u16; MAX_VALUES],)).unwrap());
    let refused = more.body::<(Vec<u16>,)>().unwrap_err().to_string();
    assert!(refused.contains("values"), "{refused}");
    let inside = received(Body::new((Variant::new(vec![1_u16; MAX_VALUES]),)).unwrap());
    assert!(inside.body::<(Variant,)>().is_err());
    // A variant's signature is parsed each time: long ones count by their length.
    let ten = (0_u8, 0_u8, 0_u8, 0_u8, 0_u8, 0_u8, 0_u8, 0_u8, 0_u8, 0_u8);
    let costly = vec![Variant::new(ten); MAX_VALUES / 20];
    let costly = received(Body::new((costly,)).unwrap()).body::<(Vec<Variant>,)>();
    assert!(costly.is_err());
    // A picture is one value.
    let picture = received(Body::new((vec![0_u8; 3 << 20],)).unwrap());
    assert_eq!(picture.body::<(Vec<u8>,)>().unwrap().0.len(), 3 << 20);
}

/// A variant says one type: a hostile one says none, or several.
#[test]
fn a_variant_of_no_type_or_of_several_is_refused() {
    let variant = |signature: &str, value: &[u8]| {
        let length = u8::try_from(signature.len()).unwrap();
        let bytes = [&[length], signature.as_bytes(), &[0], value].concat();
        received(Body::raw("v", bytes)).body::<(Variant,)>()
    };
    assert_eq!(variant("y", &[5]).unwrap().0.get::<u8>(), Some(5));
    assert!(variant("", &[]).is_err());
    assert!(variant("yy", &[0, 0, 0, 0, 5, 5]).is_err());
    assert!(variant("(y)(y)", &[0, 0, 0, 0, 0, 0, 0, 0, 5]).is_err());
    assert!(variant("a", &[0; 8]).is_err());
    assert!(variant("()", &[0; 8]).is_err());
    assert!(variant("z", &[0; 8]).is_err());
}

#[test]
fn a_path_is_always_a_valid_one() {
    assert_eq!(ObjectPath::new("/a/b").unwrap().as_str(), "/a/b");
    assert!(ObjectPath::new("a").is_err());
    // One that breaks the rules, in a body.
    let body = Body::raw("o", [&3_u32.to_le_bytes()[..], b"a-b\0"].concat());
    assert!(received(body).body::<(ObjectPath,)>().is_err());
}
