# Style sheets, an element's own style, transitions

Concerns: `crates/uwui/src/style.rs`, `crates/uwui/src/style`, `crates/uwui/src/theme`, `crates/uwui/src/tree/cascade.rs`

What gives an element of uwui its style, which source wins, and how a change of it shows. The modules are `uwui::style` and `uwui::theme`. An element is of a *kind*, a button or a list; has
*classes*, names that its code gives it; and is in *states*, as hovered or checked.

## A style

- **A style is a typed set of fields,** `Style`, in groups: the layout, the paint, the text, the controls, the transition, the icons. Lengths are in logical pixels. Sides and corners are
  named by the start and the end of a line, never left and right: an interface read from right to left mirrors them.
- **What sheets may write and what transitions move are generated from that type** (`uwui_macros::Declare`), so that no field is forgotten. A field that holds a colour or a number is marked
  as a colour, a length, a duration or a number, or does not compile; an array of colours is refused, a field for each instead.

## Which source wins

- **Field by field, in this order,** each step over those before it, the *mask order* of the code.
  1. The defaults of the element's kind.
  2. The rules that select it, in the order of the sheets and of each file: of two that set one field, the later wins, whether they name a state or not. Unlike in CSS, a more precise rule gains
     nothing.
  3. What its code writes outside any state, its *base*, but not a field that a rule naming a state was the last to set.
  4. What its code writes for the states that hold, the last of this list winning: hovered, focused, focus visible, pressed, checked, expanded, selected, disabled.
  5. The size of text that [the person chose](preferences.md).
- **So the look's hover still shows over a background written in code.** But a hover written in code alone wins over the look's press too: give such an element a press.
- **The defaults** hold the [core's roles](themes.md) as colours, no background and no border. One table, `read_by` in `theme.rs`, written by hand, gives them to each kind, with the list of
  the fields that it reads. `Style::default` holds no colour but transparent.

## Rules, in files

- **Rules stay in files, the style sheets:** none is built in Rust.
- **A rule selects** by kind, classes, key, states, and the kind or a class of an ancestor, at any depth. Every condition that it gives must hold.
- **A class that nothing names is told,** in a debug build: no rule, once a program gives any, for the element or for what lies in it, nor any [scope of the shortcuts](input.md). Not told: uwui's own, and one that starts with `$`, the program's own mark.
- **A rule that names a kind sets only what that kind reads,** and [what it has of its own](kinds.md#what-a-rule-sets-of-it), else the interface refuses its sheet, as for a wrong type. One that names no kind may set anything.
  `crates/uwui/src/tree/reads_tests.rs` holds the table to what each kind draws.

## An element's own style, in code

- **One way to write it:** `Element::style(|s| …)`, where the element is made. No constructor takes a style; `Ui::add_root` and `Ui::open_layer` take the same function.
- **What code sets counts, whatever its value:** a field set to its default still wins over a rule.
- **A hover or a press written in code cannot change the element's box:** the compiler refuses the layout, the border's width, the text's style and a control's size there. An element that
  shrank under the pointer would leave it and come back without end.
- **The pointer hovers and presses only the kinds that take it,** a button or a control, not a label or a box. It hovers a field too, but a press there places the caret, and never shows as
  pressed. In a debug build, one written in vain is a [problem](errors.md), but not a field's press.
- **An array is set one element at a time:** a width written in code leaves the height to the rules. A sheet writes both. A colour, a list or an option, as a shadow, is set whole, in a sheet
  too: one channel of a colour alone is refused.
- **Each call keeps its place in the code,** with what it set, for [agents](agent-interface.md) and the live inspector to come.
- **The marks that controls draw,** ticks and chevrons, are glyphs that the style names with their font (`Style::icons`), else plain shapes.

## What a change makes again

- **Only what a change may touch is styled again:** the element, when it is new, for its state or its own style; it and all below it, for its classes, since rules select by ancestors;
  everything, for new sheets or themes, or another size of text. It is laid out again only if a field that lays out changed, else only drawn.
- **Elements alike share one style, made once:** the same rules, defaults, own style and states of it that hold. So do elements whose transitions start at the same frame, from the same
  colours, towards the same style; one styled again meanwhile leaves the others. Not shared: a person's root, what a folded section holds, and past 64 styles for one set of rules.
- **A change of theme has targets of allocations,** for its frame and for those of the transition that it starts, which CI checks (the benchmark `ui.tree.look`).

## Transitions

- **A transition is declared in the style:** how long a change takes, and along which curve. The look declares them; a program's sheet
  changes or removes them.
- **It moves every colour that the style holds, its opacity, and the height of a section that opens or folds.** An element styled again on the way starts anew from what it shows.
- **An opacity multiplies the alpha** of all that the element and its descendants draw: parts that overlap show through each other, until [groups are drawn apart](motion.md).

## Not built yet

They come at uwui's [Stage 1](stages.md).

- **A rule for a [part](parts.md) of a component** sets only what that part reads.
- **A sheet's hover or press cannot change the element's box** either, once rules are typed for each state. Until then, nothing checks it.
- **A theme may add a group of fields of its own to a style,** with the look that a root is given. Sheets take it once the theme names its type, and its colours are listed as the core's are,
  for transitions.
- **Constructors of elements get new names;** what is written within `style` stays.

## See also

- [Kinds](kinds.md): the kinds of any crate, and their own properties
- [Themes, tokens and looks](themes.md): the values that rules and code name; a sheet at fault
- [uwui's documents in KDL](documents.md): how a sheet is written
- [The time that motion reads](time.md): the clock of a transition
- [Input and focus](input.md): when a focus is visible
- [Who lets an agent in](agent-rights.md): its prompt, which takes only its fonts from a program's rules
