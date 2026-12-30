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
