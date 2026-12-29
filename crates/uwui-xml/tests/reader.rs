//! What the reader gives of a document, what it refuses and where, and its limits.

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
    refuses("<a></a b='1'>", 1, 8, "closing tag");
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
    refuses("<![CDATA[a]]>", 1, 2, "without a name");
    refuses("<a>\u{1}</a>", 1, 4, "does not allow");
    refuses("<a>\u{ffff}</a>", 1, 4, "does not allow");
}

#[test]
fn a_reference_to_nothing_is_refused() {
    for wrong in [
        "&",
        "& ",
        "&;",
        "&amp",
        "&é;",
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
    let mut text = "<a".to_owned();
    for number in 0..200_000 {
        text += &format!(" b{number}=''");
    }
    text += "/>";
    let document = read(&text).expect("read");
    assert_eq!(document.root().attributes().count(), 200_000);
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
