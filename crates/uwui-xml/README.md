# uwui-xml

uwui's reader of XML 1.0, for the files that others write in it. Yuna, the owner's compositor, writes its
code for Wayland's messages from the protocols' XML with it; uwui will read with it the systems'
descriptions of their functions, and SVG
([what uwui writes itself](../../docs/rules/independence.md)). uwui's own documents are in
[KDL](../uwui-kdl/README.md), never in XML.

## Role

- `read` and `read_within` read a text into a `Document`: a flat tree of elements, each placed in the
  text by its offset, its names and values borrowed from it. The reader checks that the text is well
  formed; what an element means is its caller's work.
- `Limits` bound what a text from outside may hold: its size, its depth, its count of elements,
  attributes and pieces of text. The reader never recurses.
- An `Error` names its line, its column in characters, and what is wrong; `Error::at` places one that
  the caller finds, as the reader places its own.

The crate's rustdoc holds each item's contract, and what the reader leaves out: document types, whose
entities may grow without end, are refused.

## Dependencies

None.

## What it must not do

- Depend on any crate.
- Recurse on its input, or hold more than its limits allow.
- Open a file, or know what an element means.

## Tests

- `tests/reader.rs` checks a document's contents, its errors' places and its limits.
- `tests/hostile.rs` gives the reader damaged documents, through `uwui-kdl`'s helper that damages files,
  and random sequences of XML's tokens, from a seed printed on failure, which `UWUI_XML_SEED` replays.
