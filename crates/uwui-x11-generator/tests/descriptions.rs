//! What the generator reads and what it refuses, on descriptions made for it.

use uwui_x11_generator::{Chosen, Library, read, write};

#[path = "../../uwui-kdl/tests/common/damage.rs"]
mod damage;

/// A description of its own, which holds what the official ones do.
const DESCRIPTION: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<xcb header="thing" extension-xname="THING" extension-name="Thing" major-version="1" minor-version="2">
  <xidtype name="THING" />
  <typedef oldname="CARD32" newname="MOMENT" />
  <enum name="Kind"><item name="Small"><value>0</value></item><item name="Large"><value>7</value></item></enum>
  <enum name="Parts"><item name="Left"><bit>0</bit></item><item name="Right"><bit>4</bit></item></enum>
  <struct name="POINT"><field type="INT16" name="x" /><field type="INT16" name="y" /></struct>
  <struct name="LINE">
    <field type="CARD8" name="points_len" /><pad bytes="3" />
    <list type="POINT" name="points"><fieldref>points_len</fieldref></list>
  </struct>
  <request name="Draw" opcode="3">
    <field type="THING" name="thing" />
    <field type="CARD8" name="kind" enum="Kind" />
    <field type="CARD8" name="sides" mask="Parts" />
    <pad bytes="2" />
    <field type="CARD32" name="parts" mask="Parts" />
    <switch name="value_list">
      <fieldref>parts</fieldref>
      <bitcase><enumref ref="Parts">Left</enumref><field type="CARD32" name="left" /></bitcase>
      <bitcase><enumref ref="Parts">Right</enumref><field type="MOMENT" name="right" /></bitcase>
    </switch>
    <reply>
      <pad bytes="1" />
      <field type="CARD32" name="count" />
      <pad bytes="20" />
      <list type="LINE" name="lines"><fieldref>count</fieldref></list>
    </reply>
  </request>
  <event name="Drawn" number="0">
    <pad bytes="1" /><field type="MOMENT" name="moment" />
  </event>
  <error name="BadThing" number="0"><field type="CARD32" name="bad_value" /></error>
</xcb>
"#;

const CHOSEN: Chosen<'_> = Chosen {
    description: "thing",
    types: &[],
    requests: &["Draw"],
    events: &["Drawn"],
};

/// The code of the messages above in a description, or why there is none.
fn code(description: &str) -> Result<String, String> {
    let description = read(description).map_err(|error| error.to_string())?;
    let files = write(&Library::new(vec![description])?, &[CHOSEN])?;
    Ok(files.into_iter().map(|(_, code)| code).collect())
}

/// Why the description is refused, once `what` in it is replaced.
fn refused(what: &str, by: &str) -> String {
    assert!(DESCRIPTION.contains(what), "{what}");
    code(&DESCRIPTION.replacen(what, by, 1)).expect_err(by)
}

#[test]
fn a_description_gives_its_messages() {
    let code = code(DESCRIPTION).unwrap();
    for item in [
        "pub struct Draw ",
        "pub struct DrawValues ",
        "pub struct DrawReply ",
        "pub struct Drawn ",
        "pub struct Point ",
        "pub type Moment = u32;",
        "pub const LARGE: Self = Self(7);",
        "pub const RIGHT: Self = Self(1 << 4);",
        "pub const BAD_THING: u8 = 0;",
    ] {
        assert!(code.contains(item), "no `{item}` in\n{code}");
    }
}

#[test]
fn what_is_not_known_is_refused_where_it_is() {
    let why = refused(
        r#"<field type="CARD8" name="kind""#,
        r#"<field type="CARD8" new="" name="kind""#,
    );
    assert!(why.contains("new"), "{why}");
    let why = refused(r#"<pad bytes="1" />"#, r#"<gap bytes="1" />"#);
    assert!(why.contains("gap"), "{why}");
    let why = refused(r#"opcode="3""#, r#"opcode="256""#);
    assert!(why.contains("256"), "{why}");
    let why = refused(r#"opcode="3""#, "");
    assert!(why.contains("opcode"), "{why}");
    let why = refused(r#"bytes="20""#, r#"bytes="-20""#);
    assert!(why.contains("-20"), "{why}");
}

#[test]
fn what_leads_nowhere_is_refused() {
    for (what, by, named) in [
        (r#"type="THING""#, r#"type="NOTHING""#, "NOTHING"),
        (r#"enum="Kind""#, r#"enum="Kinds""#, "Kinds"),
        ("<fieldref>count<", "<fieldref>counts<", "counts"),
        (
            r#"<enumref ref="Parts">Left<"#,
            r#"<enumref ref="Parts">Middle<"#,
            "Middle",
        ),
        (
            "<xidtype",
            "<import>elsewhere</import><xidtype",
            "elsewhere",
        ),
        (
            "<xidtype",
            r#"<xidunion name="ANY"><type>NOWHERE</type></xidunion><xidtype"#,
            "NOWHERE",
        ),
        (
            "<xidtype",
            r#"<xidunion name="ANY"><type>POINT</type></xidunion><xidtype"#,
            "POINT",
        ),
        (
            r#"type="CARD32" name="bad_value""#,
            r#"type="NONE" name="bad_value""#,
            "NONE",
        ),
        (
            "<fieldref>count</fieldref>",
            r#"<sumof ref="count"><fieldref>x</fieldref></sumof>"#,
            "no list",
        ),
        (
            r#"<fieldref>count</fieldref></list>"#,
            r#"<fieldref>count</fieldref></list>
            <list type="CARD8" name="rest"><sumof ref="lines"><fieldref>z</fieldref></sumof></list>"#,
            "`z`",
        ),
        (
            "<fieldref>points_len</fieldref>",
            r#"<paramref type="CARD8">asked</paramref>"#,
            "asked",
        ),
        (
            "<fieldref>count</fieldref>",
            r#"<paramref type="CARD8">count</paramref>"#,
            "count",
        ),
    ] {
        let why = refused(what, by);
        assert!(why.contains(named), "{why}");
    }
}

#[test]
fn what_makes_no_sense_is_refused() {
    let why = refused(r#"name="y""#, r#"name="x""#);
    assert!(why.contains('x'), "{why}");
    let why = refused(r#"<item name="Large">"#, r#"<item name="Small">"#);
    assert!(why.contains("Small"), "{why}");
    let why = refused(
        r#"<field type="INT16" name="x" />"#,
        r#"<field type="LINE" name="x" />"#,
    );
    assert!(why.contains("holds itself"), "{why}");
    let why = refused("<bit>4</bit>", "<bit>0</bit>");
    assert!(why.contains("one bit"), "{why}");
    let why = refused("<event", r#"<event name="Other" number="0" /><event"#);
    assert!(why.contains("one number"), "{why}");
    let why = refused(r#"name="Drawn" number="0""#, r#"name="Drawn" number="300""#);
    assert!(why.contains("number"), "{why}");
    let start = |attributes: &str| {
        let member = r#"<field type="CARD8" name="a" />"#;
        let starts = format!("<required_start_align {attributes}/>");
        refused(
            "<xidtype",
            &format!(r#"<struct name="S">{member}{starts}</struct><xidtype"#),
        )
    };
    assert!(start("").contains("align"));
    assert!(start(r#"align="banana" "#).contains("banana"));
    for nowhere in ["align=\"0\"", "align=\"3\"", "align=\"4\" offset=\"4\""] {
        assert!(start(nowhere).contains("nothing starts"), "{nowhere}");
    }
    for alone in [
        r#"extension-xname="THING""#,
        r#"extension-multiword="true""#,
        r#"major-version="1""#,
        r#"minor-version="2""#,
    ] {
        let why = read(&format!(r#"<xcb header="thing" {alone}></xcb>"#)).unwrap_err();
        assert!(why.to_string().contains("without an"), "{alone}: {why}");
    }
    let union = |held: &str| {
        let union = format!(r#"<xidunion name="ANY">{held}</xidunion><xidtype"#);
        refused("<xidtype", &union)
    };
    assert!(union("").contains("nothing"));
    assert!(union("<type>ANY</type>").contains("no id"));
    let why = refused(
        "<error",
        r#"<errorcopy name="E" number="4" ref="E" /><error"#,
    );
    assert!(why.contains("no error `E`"), "{why}");
    let why = refused(
        "<error",
        r#"<errorcopy name="E" number="4" ref="BadThing" /><error"#,
    );
    assert!(why.contains("no error `BadThing`"), "{why}");
    let why = refused(
        r#"<field type="CARD32" name="count" />"#,
        r#"<field type="POINT" name="count" />"#,
    );
    assert!(why.contains("no number"), "{why}");
    let divided = r#"<op op="/"><fieldref>count</fieldref><value>0</value></op>"#;
    let why = refused("<fieldref>count</fieldref>", divided);
    assert!(why.contains("zero"), "{why}");
}

/// Two names of the protocol's that are one in Rust, and names that are none.
#[test]
fn what_has_no_name_in_rust_is_refused() {
    let twice = r#"<struct name="Point"><field type="INT16" name="x" /></struct>"#;
    let both = r#"<field type="CARD32" name="count" /><field type="Point" name="other" />"#;
    let text = DESCRIPTION
        .replacen("<request", &format!("{twice}<request"), 1)
        .replacen(r#"<field type="CARD32" name="count" />"#, both, 1);
    assert!(code(&text).is_err());
    refused(r#"name="x""#, r#"name="x; y""#);
    refused(r#"<item name="Large">"#, r#"<item name="Very large">"#);
    refused(r#"<error name="BadThing""#, r#"<error name="Bad Thing""#);
}

/// An event whose size changes would be cut to its 32 bytes in silence.
#[test]
fn an_event_that_may_be_too_long_is_refused() {
    let moment = r#"<field type="MOMENT" name="moment" />"#;
    let why = refused(moment, r#"<field type="LINE" name="line" />"#);
    assert!(why.contains("fixed size"), "{why}");
    // More than 32 bytes, and more than a number of 64 bits says.
    let mut types =
        String::from(r#"<struct name="S0"><pad bytes="4294967295" /><pad bytes="1" /></struct>"#);
    for (held, at) in (0..).zip(1..4) {
        types += &format!(
            r#"<struct name="S{at}"><list type="S{held}" name="a"><value>65536</value></list></struct>"#
        );
    }
    let text = DESCRIPTION
        .replacen("<request", &format!("{types}<request"), 1)
        .replacen(moment, r#"<field type="S3" name="all" />"#, 1);
    let why = code(&text).unwrap_err();
    assert!(why.contains("32 bytes"), "{why}");
    // The longest: with the number of a request, which takes 2 bytes, and without.
    for (numbered, longest) in [("", 28), (r#" no-sequence-number="true""#, 30)] {
        let event = |size: u32| {
            let list = format!(r#"<list type="CARD8" name="all"><value>{size}</value></list>"#);
            let text = DESCRIPTION.replacen(moment, &list, 1).replacen(
                r#"<event name="Drawn""#,
                &format!(r#"<event name="Drawn"{numbered}"#),
                1,
            );
            code(&text)
        };
        event(longest).unwrap();
        assert!(event(longest + 1).unwrap_err().contains("32 bytes"));
    }
    // Of a size that its place changes, within a structure, alone or in a list.
    let aligned = r#"<struct name="ROW"><field type="CARD8" name="a" /><pad align="4" /></struct>"#;
    for row in [
        r#"<field type="ROW" name="row" />"#,
        r#"<list type="ROW" name="rows"><value>2</value></list>"#,
    ] {
        let text = DESCRIPTION
            .replacen("<request", &format!("{aligned}<request"), 1)
            .replacen(moment, row, 1);
        let why = code(&text).unwrap_err();
        assert!(why.contains("fixed size"), "{why}");
    }
    let why = refused(
        moment,
        r#"<list type="POINT" name="points"><value>9</value></list>"#,
    );
    assert!(why.contains("32 bytes"), "{why}");
}

/// What is said through another name of a structure is checked as through its own.
#[test]
fn another_name_of_a_structure_hides_nothing() {
    let asks = r#"<struct name="ASKS"><list type="CARD8" name="all"><paramref type="CARD8">asked</paramref></list></struct>
        <typedef oldname="ASKS" newname="ALSO" />"#;
    let held = |member: &str| {
        let holds = format!(
            r#"{asks}<struct name="HOLDS">{member}<field type="ALSO" name="it" /></struct>"#
        );
        let text = DESCRIPTION.replacen("<request", &format!("{holds}<request"), 1);
        Library::new(vec![read(&text).unwrap()]).map(drop)
    };
    assert!(held("").unwrap_err().contains("asked"));
    held(r#"<field type="CARD8" name="asked" />"#).unwrap();

    let summed = |name: &str| {
        let rest = format!(
            r#"<typedef oldname="POINT" newname="PLACE" /><struct name="SUMS">
            <field type="CARD8" name="n" /><list type="PLACE" name="places"><fieldref>n</fieldref></list>
            <list type="CARD8" name="rest"><sumof ref="places"><fieldref>{name}</fieldref></sumof></list></struct>"#
        );
        let text = DESCRIPTION.replacen("<request", &format!("{rest}<request"), 1);
        Library::new(vec![read(&text).unwrap()]).map(drop)
    };
    summed("x").unwrap();
    assert!(summed("z").is_err());
}

/// Names that lead back to themselves are found before anything follows them, whatever stands first.
#[test]
fn names_that_go_round_are_refused() {
    let round = r#"<struct name="S"><field type="A" name="a" /></struct>
        <typedef oldname="B" newname="A" /><typedef oldname="A" newname="B" />"#;
    let text = DESCRIPTION.replacen("<request", &format!("{round}<request"), 1);
    let why = Library::new(vec![read(&text).unwrap()])
        .map(drop)
        .unwrap_err();
    assert!(why.contains("holds itself"), "{why}");
}

/// What a name says is what is nearest, and a length may name what comes after it.
#[test]
fn what_a_name_says_is_found_where_it_stands() {
    let library = |types: &str| {
        let text = DESCRIPTION.replacen("<request", &format!("{types}<request"), 1);
        Library::new(vec![read(&text).unwrap()]).map(drop)
    };
    let long = |counted: &str| {
        library(&format!(
            r#"<struct name="LONG"><field type="CARD8" name="n" /><length>{counted}</length>
            <field type="POINT" name="p" /><list type="CARD8" name="ps"><fieldref>n</fieldref></list></struct>"#
        ))
    };
    long(r#"<sumof ref="ps" />"#).unwrap();
    for no_number in ["<fieldref>p</fieldref>", "<fieldref>ps</fieldref>"] {
        assert!(
            long(no_number).unwrap_err().contains("no number"),
            "{no_number}"
        );
    }
    let asks = r#"<struct name="ASKS"><list type="CARD8" name="all"><paramref type="CARD8">p</paramref></list></struct>"#;
    let why = library(&format!(
        r#"{asks}<struct name="HOLDS"><field type="POINT" name="p" /><field type="ASKS" name="it" /></struct>"#
    ))
    .unwrap_err();
    assert!(why.contains("no number"), "{why}");
    let list = r#"<list type="CARD8" name="n"><value>2</value></list>"#;
    for around in [r#"<field type="POINT" name="n" />"#, list] {
        library(&format!(
            r#"<struct name="CASES">{around}<field type="CARD32" name="on" />
            <switch name="which"><fieldref>on</fieldref><bitcase><enumref ref="Parts">Left</enumref>
            <field type="CARD8" name="n" /><list type="CARD8" name="all"><fieldref>n</fieldref></list>
            </bitcase></switch></struct>"#
        ))
        .unwrap();
    }
}

/// `BOOL32` is a truth where it is a number of 4 bytes, and what it says elsewhere.
#[test]
fn a_wide_truth_is_one_only_where_it_is_said_so() {
    let truth = |held: &str| {
        let types = format!(r#"<typedef oldname="{held}" newname="BOOL32" /><request"#);
        let text = DESCRIPTION.replacen("<request", &types, 1).replacen(
            r#"<field type="MOMENT" name="moment" />"#,
            r#"<field type="BOOL32" name="moment" />"#,
            1,
        );
        code(&text).unwrap()
    };
    let wide = truth("CARD32");
    assert!(wide.contains("pub moment: bool,"), "{wide}");
    let other = truth("CARD8");
    assert!(other.contains("pub moment: Bool32,"), "{other}");
    assert!(other.contains("pub type Bool32 = u8;"), "{other}");
}

/// Types that each hold the next twice would double the work at each.
#[test]
fn types_held_many_times_are_checked_once() {
    let mut types = String::from(r#"<struct name="S0"><field type="CARD8" name="a" /></struct>"#);
    for at in 1..200 {
        let (held, a, b) = (at - 1, "a", "b");
        types += &format!(
            r#"<struct name="S{at}"><field type="S{held}" name="{a}" /><field type="S{held}" name="{b}" /></struct>"#
        );
    }
    let text = DESCRIPTION.replacen("<request", &format!("{types}<request"), 1);
    assert!(Library::new(vec![read(&text).unwrap()]).is_ok());
}

#[test]
fn a_damaged_description_is_refused_or_written() {
    damage::damage(DESCRIPTION.as_bytes(), |bytes| {
        std::str::from_utf8(bytes).map(code)
    });
}
