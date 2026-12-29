//! What the reader gives of a document, what it refuses and where, and its limits.

use std::time::{Duration, Instant};

use uwui_xml::{Element, Error, Limits, read, read_within};

/// The element and all that it holds, on one line.
fn tree(element: Element<'_, '_>) -> String {
    let mut whole = element.name().to_owned();
    for (name, value) in element.attributes() {
        whole += &format!(" {name}={value:?}");
    }
    whole += &format!(" {:?}", element.text());
    for held in element.elements() {
        whole += &format!(" ({})", tree(held));
    }
    whole
}

#[track_caller]
fn reads(text: &str, expected: &str) {
    let document = read(text).unwrap_or_else(|error| panic!("{text:?}: {error}"));
    assert_eq!(tree(document.root()), expected, "{text:?}");
}

#[track_caller]
fn refuses(text: &str, line: u32, column: u32, message: &str) {
    let error = read(text).expect_err(text);
    let place = (error.line, error.column);
    assert!(error.message.contains(message), "{text:?}: {error}");
    assert_eq!(place, (line, column), "{text:?}: {error}");
}

#[test]
fn elements_attributes_and_texts_in_their_order() {
    reads("<a/>", r#"a """#);
    reads("<a></a >", r#"a """#);
    reads(
        "<a b='1' c = \"2\"\n d='3'>x<e/>y<f>z<g/></f></a>",
        r#"a b="1" c="2" d="3" "xy" (e "") (f "z" (g ""))"#,
    );
    reads("<é:à.1-b/>", r#"é:à.1-b """#);
    reads(
        "<a><b c='1'/><b c='2'/></a>",
        r#"a "" (b c="1" "") (b c="2" "")"#,
    );
    reads("<a\tb='1'\rc='2'\n/>", r#"a b="1" c="2" """#);
}

#[test]
fn what_surrounds_the_root_and_what_is_dropped() {
    reads(
        "\u{feff}<?xml version='1.0' encoding=\"UTF-8\" standalone='yes' ?>\n<!-- a - b --><?do it ?>\n<a/>\n<!----><?done?>\n",
        r#"a """#,
    );
    reads("<a>x<!-- <b> & -->y<?do <c> ?>z</a>", r#"a "xyz""#);
}

#[test]
fn references_and_ends_of_lines_are_translated() {
    reads(
        "<a b='&lt;&gt;&amp;&quot;&apos;&#233;&#x1F600;&#0065;'>&lt;&#10;&#xd;</a>",
        r#"a b="<>&\"'é😀A" "<\n\r""#,
    );
    reads("<a b='1\r\n2\n3\t4\r5&#10;'/>", r#"a b="1 2 3 4 5\n" """#);
    reads("<a>1\r\n2\r3\n\t4</a>", r#"a "1\n2\n3\n\t4""#);
    reads(
        "<a>x<![CDATA[<b> &amp; ]] >\r\n]]>y</a>",
        r#"a "x<b> &amp; ]] >\ny""#,
    );
}

#[test]
fn an_attribute_is_found_by_its_name() {
    let document = read("<a b='1' c=''/>").expect("read");
    assert_eq!(document.root().attribute("b").as_deref(), Some("1"));
    assert_eq!(document.root().attribute("c").as_deref(), Some(""));
    assert_eq!(document.root().attribute("d"), None);
}

#[test]
fn what_is_not_well_formed_is_refused_where_it_is() {
    refuses("", 1, 1, "no element");
    refuses(" <!-- a --> ", 1, 13, "no element");
    refuses("a", 1, 1, "outside the root");
    refuses("<a/>b", 1, 5, "outside the root");
    refuses("<a/>&#32;", 1, 5, "outside the root");
    refuses("<a/>\n<b/>", 2, 1, "a second root");
    refuses("<a>\n<b>", 2, 2, "`b` is never closed");
    refuses("<a", 1, 2, "cut short");
    refuses("<a><b></a>", 1, 7, "`a` is closed, and `b` is open");
    refuses("</a>", 1, 1, "was not open");
    refuses("<a/></a>", 1, 5, "was not open");
    refuses("<a/></b>", 1, 5, "was not open");
    refuses("<a></a b='1'>", 1, 8, "closing tag");
    refuses("<a></>", 1, 6, "without a name");
    refuses("<?a&?><a/>", 1, 4, "instruction of a wrong form");
    refuses("<? a?><a/>", 1, 3, "without a name");
    refuses("<?a <b/>", 1, 5, "without its end");
    refuses("<a/><?XmL ?>", 1, 7, "no instruction");
    refuses("<?XML version='1.0'?><a/>", 1, 3, "`<?xml`");
    refuses("< a/>", 1, 2, "without a name");
    refuses("<1/>", 1, 2, "without a name");
    refuses("<a b/>", 1, 5, "without a value");
    refuses("<a b=1/>", 1, 6, "without quotes");
    refuses("<a b='1/>", 1, 7, "without its end");
    refuses("<a b='1'c='2'/>", 1, 9, "wrong form");
    refuses("<a b='<'/>", 1, 7, "`<` within a value");
    refuses("<a é='1' é='2'/>", 1, 10, "`é` is given twice");
    refuses("<a>]]></a>", 1, 4, "`]]>`");
    refuses("<a><!-- -- --></a>", 1, 9, "`--`");
    refuses("<a><!-- ---></a>", 1, 9, "`--`");
    refuses("<a><![CDATA[</a>", 1, 13, "without its end");
    refuses("<a><!b></a>", 1, 5, "without a name");
    refuses("<a/><!b>", 1, 6, "without a name");
    refuses("<![CDATA[a]]>", 1, 1, "outside the root");
    refuses("<a/><![CDATA[a]]>", 1, 5, "outside the root");
}

#[test]
fn of_two_faults_the_first_is_told() {
    refuses("<a>& ]]></a>", 1, 4, "`&`");
    refuses("<a>]]> &</a>", 1, 4, "`]]>`");
    refuses("<a b='< &'/>", 1, 7, "`<`");
    refuses("<a b='& <'/>", 1, 7, "`&`");
    refuses("<a b='1' b='2' c=3/>", 1, 10, "`b` is given twice");
    refuses("<a b='1' b='2'", 1, 10, "`b` is given twice");
    refuses("<a z='' z='' b='' b=''/>", 1, 9, "`z` is given twice");
    refuses("<a b='' b='' b=''/>", 1, 9, "`b` is given twice");
}

/// As the values are read: each of `\n`, `\r\n` and `\r` ends a line.
#[test]
fn an_error_s_line_is_counted_by_any_end_of_line() {
    refuses("<a>\n<1/></a>", 2, 2, "without a name");
    refuses("<a>\r\n<1/></a>", 2, 2, "without a name");
    refuses("<a>\r<1/></a>", 2, 2, "without a name");
    refuses("<a>\r\r\n\n é<1/></a>", 4, 4, "without a name");
}

/// XML 1.0's productions 2, 4 and 4a, at the edges of their ranges.
#[test]
fn the_characters_of_names_and_texts_are_xml_s() {
    for first in
        "_AZazÀÖØöø\u{2ff}\u{370}\u{37d}\u{37f}\u{1fff}\u{200c}\u{2070}\u{fffd}\u{10000}\u{effff}"
            .chars()
    {
        reads(&format!("<{first}/>"), &format!(r#"{first} """#));
    }
    for later in "-.09\u{b7}\u{300}\u{36f}\u{203f}\u{2040}".chars() {
        reads(&format!("<a{later}/>"), &format!(r#"a{later} """#));
        refuses(&format!("<{later}/>"), 1, 2, "without a name");
    }
    for never in "@[`{×÷\u{37e}\u{2000}\u{2190}\u{3000}\u{f0000}".chars() {
        refuses(&format!("<{never}/>"), 1, 2, "without a name");
        refuses(&format!("<a{never}/>"), 1, 3, "wrong form");
    }
    for refused in "\0\u{1}\u{8}\u{b}\u{c}\u{e}\u{1f}\u{fffe}\u{ffff}".chars() {
        refuses(&format!("<a>{refused}</a>"), 1, 4, "does not allow");
    }
    reads(
        "<a>\u{7f}\u{fffd}\u{10ffff}</a>",
        "a \"\\u{7f}\u{fffd}\\u{10ffff}\"",
    );
}

/// A hostile name does not fill the logs.
#[test]
fn an_error_s_message_is_short() {
    let name = "é".repeat(1 << 16);
    for text in [
        format!("<{name}>"),
        format!("</{name}>"),
        format!("<a {name}/>"),
        format!("<a {name}='' {name}=''/>"),
        format!("<?xml version='{name}'?><a/>"),
        format!("<?xml {name}='1.0'?><a/>"),
    ] {
        let error = read(&text).expect_err("refused");
        assert!(error.message.len() < 300, "{} bytes", error.message.len());
    }
}

#[test]
fn a_reference_to_nothing_is_refused() {
    for wrong in [
        "&",
        "& ",
        "&;",
        "&amp",
        "&é;",
        "&my-entity;",
        "&nbsp;",
        "&#;",
        "&#x;",
        "&#0;",
        "&#-1;",
        "&#+65;",
        "&#X41;",
        "&#xD800;",
        "&#x110000;",
        "&#xFFFF;",
        "&#99999999999;",
        "&##65;",
    ] {
        refuses(&format!("<a>é{wrong}</a>"), 1, 5, "");
        refuses(&format!("<a b='{wrong}'/>"), 1, 7, "");
    }
}

/// It could define an entity that grows to gigabytes, or name a file.
#[test]
fn a_document_type_is_refused() {
    let text = "<!DOCTYPE a [<!ENTITY b 'c'>]>\n<a>&b;</a>";
    refuses(text, 1, 1, "a document type");
}

#[test]
fn a_declaration_of_a_wrong_form_is_refused() {
    for (wrong, column) in [
        ("<?xml?><a/>", 8),
        ("<?xml encoding='UTF-8'?><a/>", 7),
        ("<?xml version='2.0'?><a/>", 7),
        ("<?xml version='1.'?><a/>", 7),
        ("<?xml version='1.0' standalone='maybe'?><a/>", 21),
        (
            "<?xml version='1.0' standalone='no' encoding='UTF-8'?><a/>",
            37,
        ),
        ("<?xml version='1.0'encoding='UTF-8'?><a/>", 20),
        ("<?xml version='1.x'?><a/>", 7),
        ("<?xml version='1.0' encoding=''?><a/>", 21),
        ("<?xml version='1.0' encoding='8-UTF'?><a/>", 21),
        ("<?xml version='1.0' encoding='UTF 8'?><a/>", 21),
        ("<?xml", 1),
        ("<?xml version='1.0'", 1),
        (" <?xml version='1.0'?><a/>", 4),
    ] {
        refuses(wrong, 1, column, "");
    }
}

#[test]
fn each_limit_holds_at_its_edge() {
    let within = |text: &str, limits: Limits| read_within(text, &limits).map(drop);
    let limits = Limits::DEFAULT;
    let text = "<a><b c='1'/>d</a>";
    let size = text.len();
    assert_eq!(within(text, Limits { size, ..limits }), Ok(()));
    let error = within(
        text,
        Limits {
            size: size - 1,
            ..limits
        },
    );
    assert!(error.expect_err("too long").message.contains("bytes"));

    assert_eq!(within(text, Limits { depth: 1, ..limits }), Ok(()));
    let error = within(text, Limits { depth: 0, ..limits });
    let error = error.expect_err("too deep");
    assert_eq!((error.column, error.message.contains("nested")), (5, true));

    assert_eq!(within(text, Limits { items: 4, ..limits }), Ok(()));
    for items in 0..4 {
        let error = within(text, Limits { items, ..limits });
        assert!(error.expect_err("too many").message.contains("more than"));
    }
}

/// Nothing recurses: neither the reading nor the drop of a document deeper than any stack.
#[test]
fn a_million_levels_take_no_stack() {
    let depth = 1 << 20;
    let limits = Limits {
        depth,
        items: 2 * depth,
        ..Limits::DEFAULT
    };
    let text = "<a>".repeat(depth) + &"</a>".repeat(depth);
    let document = read_within(&text, &limits).expect("read");
    assert_eq!(document.root().elements().count(), 1);
    assert!(read(&text).is_err());
}

/// Comparing each name with each other would take hours.
#[test]
fn an_element_of_very_many_attributes_is_read_at_once() {
    const COUNT: usize = 100_000;
    let mut text = "<a".to_owned();
    let start = Instant::now();
    for number in 0..COUNT {
        text += &format!(" b{number}=''");
    }
    text += "/>";
    let document = read(&text).expect("read");
    assert_eq!(document.root().attributes().count(), COUNT);
    // A twentieth of a second on a debug build, and minutes if each were compared with each.
    assert!(start.elapsed() < Duration::from_secs(10));
}

#[test]
fn an_error_of_the_caller_s_is_placed_as_the_reader_s_own() {
    let text = "<a>\n é<b/></a>";
    let document = read(text).expect("read");
    let held = document.root().elements().next().expect("b");
    let error = Error::at(text, held.offset(), "no `b` here");
    assert_eq!(error.to_string(), "line 2, column 4: no `b` here");
    assert_eq!(Error::at(text, 6, "").offset, 5, "inside the é");
    assert_eq!(Error::at(text, 99, "").offset, text.len());
}
