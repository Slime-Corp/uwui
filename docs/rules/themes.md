# Themes, tokens and looks

Concerns: `crates/uwui/src/theme.rs`, `crates/uwui/src/theme`, `crates/uwui/src/tree/look.rs`

Where an interface's colours, lengths and durations come from, how code names them, and whose look a program wears (`uwui::theme`).

A *theme* is a document of named values: `accent`, a colour; `space_m`, a length. A [*style sheet*](styles.md) is a document of rules, which give values to the elements that they select. A *look* dresses a whole interface.

## A theme's values

- **A rule names a theme's value,** `$accent`, in place of a value of its own. So a dark theme and a light one share one style sheet, and the program changes its theme while it runs, the rules unchanged.
- **A value may name another, or compute a colour from others:** mixed, lighter, darker, of another opacity. It is computed in OKLCH, a space where equal steps look equal whatever the colour.
- **Themes stack.** A later value replaces an earlier one of the same name, and the values that name it follow: a theme of one value, `accent`, changes every colour that the look computes from it.
- **Themes or sheets at fault are refused, and the interface keeps the style it had.** The error names the document and the place of the fault.

## Tokens: a theme's values named in code

- **Code names a theme's value by a *token*,** `Token<Color>`, in place of a literal. A change of theme styles the elements again without running the interface's code.
- **A token is a colour, a length, a duration or a number,** each a type of its own: a duration given to a padding does not compile. A theme that gives a token a value of another kind, a number that is not finite or a negative
  duration is refused. Texts have no token until code needs one.
- **A widget reads tokens as it draws, measures or says what it means,** `World::token`, and whether the person wants less motion, `World::reduced_motion`: these calls alone are made again once the value changes. Checked by
  `a_call_is_made_again_once_what_it_read_changed_and_no_other_is`.
- **A token that the themes lack takes its fallback,** a value or another token that its author writes, with a [problem](errors.md) once there is a theme; never a panic.
- **A crate lists its tokens, and the program declares each list once,** with its look, `Look::tokens`, or by `Ui::declare_tokens`. A token that no list declared takes its fallback, whatever the themes give, and is told where it is
  read.
- **A crate's tokens start with its name,** so that they never meet the look's. A name declared again with another kind or fallback is refused: to replace a value, stack a theme that gives it.
- **Seven colours are the core's *roles*,** tokens that every interface has: `canvas_text`, `gray_text`, `button_face`, `accent`, `highlight`, `highlight_text`, `focus`. [Widgets](styles.md#which-source-wins) take their default colours
  from them. Their fallbacks serve a look that lacks one; they are not a look.

## A look

- **It is one value, `uwui::theme::Look`:** its fonts, that of its icons among them, its themes, its sheets, the kinds and the tokens that they name, and [the pieces that draw widgets](parts.md). It is built in code, from any crate, its
  documents read from texts wherever they come from.
- **It holds its values for light, for dark and for more contrast, and the interface chooses among them** by what the person [prefers](preferences.md), as it runs. Where they prefer neither light nor dark, or the look
  has not that one, it is the first that the look gives, which its author chose; where it gives nothing for more contrast, its values stay. Checked by `a_look_follows_what_the_person_prefers`.
- **All that it holds is read when it is given,** what the person does not prefer today too: a fault is found by its author, not by the first person who prefers the other. Changing the preference reads nothing again.
- **Given in two calls:** `Ui::in_look` makes an interface in it, `Ui::set_look` replaces it as the interface runs, what each element holds kept. One that does not read leaves the one before, with the error. Checked by
  `a_look_takes_the_place_of_another_and_the_widgets_keep_what_they_hold`.
- **The program's own sheets and themes lie over it,** `Ui::set_style`, whatever its look and what the person prefers; then the element's own style in code, then what the person chose. A higher layer's values replace a lower one's by their names; its
  rules add, in order.
- **A density is a theme that the program adds to its look,** which it gives again to change it: a look cannot know which densities suit a program (owner).

## Whose look

- **uwui takes in one look, its own; every other belongs to its program** (owner): the editor's to the engine, Material 3 Expressive to Opium, in a crate of its own. Glass is a [material](motion.md) of uwui's, which any program lays on its panels;
  no theme is named so.
- **None is chosen in silence** (owner): an application [names its look](start.md) to its host, or none. A widget works without any: it keeps its behaviour, its focus and its meaning, and draws in the roles' fallbacks.
- **Until [1.30](../plan/1.30-uwuis-look.md) brings uwui's look, it has none.** Its tests and its desktop host's example draw in a small one of their own, `crates/uwui/tests/look`, which no program takes.

## Not built yet

- **uwui's own look** is sober (owner): light, dark and of more contrast, compact and comfortable. It is a program's start, enough for a small tool, and what CI checks contrasts, states and sizes of text on. It imitates no system's; its fonts are Geist and
  Geist Mono, its icons Lucide's, those used alone embedded; it has no sounds. It comes with [1.30](../plan/1.30-uwuis-look.md).
- **Each root names its look** (owner), with [1.31](../plan/1.31-facade.md). A layer opened over a root, a menu, a dialog, has the root's and follows it. Until then an interface has one look for all its roots.
- **Three more roles,** `canvas`, `button_text` and `link_text`, and a colour for selected text come with [forced colours](preferences.md), which read them. Until then a field's selected text keeps the text's colour.
- **A test kit for looks,** the density for a couch and forced colours come [beside Pluto](../ROADMAP.md#beside-pluto-what-stage-1-left). The kit draws a look's widgets in each state, density and direction of writing, checks that each token is given,
  and flags the literal colours of code, which stay possible.
- **A catalogue of the community's themes** comes later, in a repository of its own.

## See also

- [Style sheets, an element's own style, transitions](styles.md): which source of a style wins
- [uwui's documents](documents.md): how a theme is written
- [uwui's colour](colour.md): what a token of colour becomes
