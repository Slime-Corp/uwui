# Text laid out and drawn, and its fonts

Concerns: `crates/uwui/src/text`

How uwui turns a text into letters on the screen, and which fonts it takes. *Shaping* gives a text its *glyphs*, the shapes that fonts draw: a letter,
several joined, an emoji. The module is `uwui::text`; what a text says, in which language, is in [Messages and the locale](messages.md), and text that a person edits in
[Fields](fields.md).

## Laying out

- **Every writing system, right to left included, and emoji in colour.** The crate parley shapes, orders and breaks text; its
  feature `complex-scripts` stays on, for without it Thai does not break between its words.
- **One module names parley,** and fontique, which finds fonts: `crates/uwui/src/text/shaping.rs`, held by `scripts/check.sh`, so that another
  library may take their place. None of their types, nor of swash's, which draws glyphs, is shown outside `uwui`. Text is a module there until a second user asks for a crate.
- **uwui's own interface leaves room for what comes:** a text is asked for as a `StyledText`, which ranges of other styles will join, and a layout gives its
  paragraphs, each with no lines where it is not laid out yet, and its lines and glyphs by value.
- **All of it on the processor, without a window or a GPU.**
- **uwui cuts a text to its box itself,** which parley does not do. The text ends in `…`, and what is left of it is shaped
  again: an Arabic letter before the cut takes its final form.
- **A text laid out is shared, not copied:** the display list holds the one that the cache of texts keeps, in each of the last
  four boxes that it was asked in: a layout asks for a text in several, a drawing in another, each frame. Past the cache's budget of memory, the texts used
  least recently leave. A long text, past 1 KB, stays outside that budget, which it would take from hundreds of labels: it is kept while something holds it, and the last
  few after.

## Long texts

- **A text is laid out by paragraph (owner),** shown or edited; code, line by line. Only the paragraph that changed is laid out again: a letter typed in
  100,000 characters takes 0.2 ms, where the same in one paragraph takes 23. It stays on the interface's thread, as the web needs: a huge paragraph in one piece stays slow. Refused: texts laid out in the background, a
  case for each component to handle without a proof of the need; and fields alone, where each program would cut its long texts itself.
- **What nobody sees waits, its height estimated,** in a label and an area of text past some 4,000 letters: the frame lays out what shows before it draws, never the next one. A
  screen reader that asks for a field's text has all of it laid out.
- **What a person sees stays where it is** as heights become known: what scrolls around the text, or the area itself, scrolls by as much; what
  was scrolled to its end stays there. Checked by `tests/long_text.rs`. The estimate is made once for a text and its edits: one that changed would move the rest.
- **A text that may wait takes the whole width of its box,** or a wide line seen for the first time would widen it.
- **Nothing in a paragraph knows where the paragraph is:** its lines, glyphs and bytes count from its own start. That is why a letter typed above costs nothing below; a
  place in the whole text is added as it is asked for.
- **Carets, words and selections across paragraphs are uwui's own,** after parley's within one: random moves go where parley's do on the text laid out whole.

## Fonts

- **A style names its fonts, in order of preference:** its *stack*. A font is never left to the system's fallback alone, which
  can cost a hundred times one that is named: 172 ms against 1.3 for a paragraph of Japanese.
- **The system's fonts are for a program that asks** (`Fonts::with_system_fonts`), for the writing systems that it does not ship. A game never asks: it
  ships the fonts that it draws with. On Linux, fontconfig is opened as the program runs, not linked.
- **A font that the system found is kept for its writing system and the text's language,** and named after the stack's own for
  those letters alone. Named for the whole text, it would draw other writing systems too, and the order of texts would change
  their fonts.
- **No face is made up:** where a family lacks the italic or the weight asked for, its closest face draws.
- **A font may be under the SIL Open Font License (owner),** which code may not, and each font's file has its licence beside it: a program that embeds or ships
  the font puts that licence beside itself. The change that adds a font records it in [`docs/dependencies.md`](../dependencies.md); no tool checks it, its review does.
- **Tests lay text out with fonts held in the repository,** parts of Noto's, so that the results are the same on every machine.
  `scripts/subset-fonts.sh` makes them again. A font cut down takes another name if its licence reserves its own.

## Drawing the letters

- **Glyphs are not hinted (owner),** that is, bent to fit the pixels: hinting changes their shapes from one size to the next.
- **A glyph's origin is on a whole pixel or at one of three places before the next,** along the line, its baseline on a whole
  pixel. The corner of a text is rounded to a whole pixel as it is drawn, so that the images of its glyphs show pixel for pixel.
- **A glyph's image is named by its key:** its face, its number there, its size, its place between two pixels, and what the
  image holds, *coverage*, how much of each pixel the glyph covers, or colours. Distance fields, for effects on letters, will
  come as another kind.
- **These images lie in the *atlas*,** pages of textures that `uwui-render` keeps within a budget of memory, coverage and
  colours apart. Past it, the glyphs of a kind that no draw asked for the longest leave first, one by one, never those of the
  draw under way; then the pages, of either kind, that this draw does not read. A glyph that still finds no room is left out and
  counted, with a warning the first time.

## Not built yet

- **Several styles in one text** come at uwui's Stage 4. Until then, a text has one.
- **An element in a line of text** is one character, U+FFFC, whose room is the element's. Erasing takes it whole, and an input
  method sees one character. The same character typed, pasted or given by an agent names no element. Stage 4 builds it; Stage 1 leaves its types room.
- **Text shown may be selected and copied,** across elements, as the application chooses.
- **For Android and the web, fonts come without the system's:** given as bytes, loaded when a text first needs them, with a
  fallback for each writing system.

## See also

- [Messages and the locale](messages.md)
- [The canvas and its display list](canvas.md)
- [The user's layer](preferences.md): the size of text that a person asks
- [Input methods](input-methods.md)
