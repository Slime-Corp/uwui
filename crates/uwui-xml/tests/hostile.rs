//! The reader given hostile input: damaged copies of a document, and random sequences of XML's
//! tokens. It never panics, and what it reads can be asked for.
//!
//! The random inputs come from a seed, new at each run, printed when a case fails:
//! `UWUI_XML_SEED=<seed> cargo test -p uwui-xml --test hostile` replays it.

use std::panic::{self, AssertUnwindSafe};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use uwui_xml::Element;

#[path = "../../uwui-kdl/tests/common/damage.rs"]
mod damage;

/// Reads `bytes` as a document and, if it reads, asks for all that it holds.
fn read_whole(bytes: &[u8]) {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return;
    };
    if let Ok(document) = uwui_xml::read(text) {
        walk(document.root());
    }
}

/// The reader's limit of depth bounds it.
fn walk(element: Element<'_, '_>) {
    assert!(!element.name().is_empty());
    let _ = element.text();
    for (name, _) in element.attributes() {
        assert!(element.attribute(name).is_some());
    }
    element.elements().for_each(walk);
}

const DOCUMENT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!-- A protocol. -->
<protocol name="thing">
  <copyright>Someone &#169; 2026 &amp; others <![CDATA[<none>]]></copyright>
  <interface name="thing" version='2'>
    <request name="give"><arg name="é" type="fd" allow-null="true"/></request>
    <?ignored really?>
  </interface>
</protocol>
"#;

#[test]
fn a_damaged_document_is_refused_or_read_never_panicking() {
    damage::damage(DOCUMENT.as_bytes(), read_whole);
}

/// How long the random test lasts, on a debug build.
const BUDGET: Duration = Duration::from_secs(2);

/// Pieces of XML's syntax, which random sequences of make far more documents that read than random
/// bytes do.
const TOKENS: [&str; 36] = [
    "<",
    ">",
    "</",
    "/>",
    "<a",
    "<a>",
    "</a>",
    "<b>",
    "</b>",
    "a",
    " ",
    "\n",
    "\r",
    "\t",
    "=",
    "\"",
    "'",
    " c='d'",
    " e=\"&lt;\"",
    "&",
    "&amp;",
    "&#x",
    "&#65;",
    ";",
    "<!--",
    "-->",
    "--",
    "<![CDATA[",
    "]]>",
    "<?",
    "?>",
    "<?xml version='1.0'?>",
    "<!DOCTYPE a>",
    "é",
    "\u{feff}",
    "\0",
];

#[test]
fn random_sequences_of_xml_s_tokens_never_make_the_reader_panic() {
    let seed = std::env::var("UWUI_XML_SEED")
        .ok()
        .and_then(|seed| seed.parse().ok())
        .unwrap_or_else(|| {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(1, |time| time.as_nanos() as u64)
        })
        | 1;
    // Xorshift: numbers that look random, the same for the same seed.
    let mut state = seed;
    let mut next = |below: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state % below as u64) as usize
    };
    let start = Instant::now();
    while start.elapsed() < BUDGET {
        // Within an element half of the time: what comes first is refused most often.
        let inside = next(2) == 0;
        let tokens: String = (0..next(24)).map(|_| TOKENS[next(TOKENS.len())]).collect();
        let text = if inside {
            format!("<a>{tokens}</a>")
        } else {
            tokens
        };
        if panic::catch_unwind(AssertUnwindSafe(|| read_whole(text.as_bytes()))).is_err() {
            panic!("the reader failed on {text:?}, from the seed UWUI_XML_SEED={seed}");
        }
    }
}
