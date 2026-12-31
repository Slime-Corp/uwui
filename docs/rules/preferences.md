# The user's layer: what a person chose over every look

Concerns: `crates/uwui-types/src/preferences.rs`, `crates/uwui-system-preferences`, `crates/uwui-desktop/src/preferences.rs`

What a person may set that changes any interface of uwui, whatever its look and its code: the size of text, motion, transparency,
contrast, colours, density. What each one reaches, and who gives it. The type is `uwui::preferences::Preferences`.

## How they are given

- **One value, `Preferences`,** holds light or dark, contrast, the size of text, less motion and less transparency, each said or not. It goes
  through one door, `Ui::set_preferences`: a setter for each would grow the API, and be called several times at one change.
- **What the person sets in the application comes before the system's,** each setting on its own: one that they left to the system follows it.
  `Preferences` stays what the person chose; the host completes it with what the system says (`Preferences::or`), then gives the interface both.
  So a program under uwui's desktop host says what the person chose by `Windows::set_preferences`; the interface's own door is the host's there.
- **Where nothing is said:** no preference of light or dark, normal contrast, full motion and transparency, text at the look's sizes.

## The system's preferences

- **One crate reads them, `uwui-system-preferences`,** with a part for each system. uwui's hosts and SlimeEngine's platform layer call it; an application never does.
- **The first frame waits for none of them.** A desktop may hold an answer back 100 ms, all the budget of the start. It is drawn in the last values known,
  which the host keeps in a file for each application, and changes if the answer differs. Without a bus,
  a portal or settings in it, they are forgotten; a bus too busy, a portal or a setting of Windows that fails to answer leaves them.
- **Nothing runs while nothing changes.** The system tells a change, which wakes the host's loop: by a socket on Linux, on a thread of its
  own on Windows, where another loads the settings, then ends. One untold is read with the next. A busy bus is tried again, then left alone.
- **On Linux, the desktop's settings portal is read,** through [uwui's client of D-Bus](dbus.md). Its namespace that all desktops share comes first; GNOME's own
  settings stand in for what an older one lacks. Less motion holds where any of its three settings asks for it: GNOME keeps an older
  switch of the animations beside the newer one.
- **Only GNOME's factor gives the size of text on Linux, and no desktop gives less transparency:** both are left unsaid elsewhere, never guessed from a font
  nor a theme.
- **On Windows, `UISettings` and `AccessibilitySettings` are read,** by the crate `windows` (owner). Refused: the registry's keys, undocumented.
- **Any program of the session may write to this one,** so the bus alone is believed about who holds the portal's name, and that holder alone about the
  settings. What does not read there is as not said. A portal that comes back is asked again: an update may have changed what it says.
- **Tests never change the person's settings nor use their bus:** they have their own, or CI's machine.

## The size of text

- **It reaches every text, whoever wrote its size,** a rule or code, as [the last step of its style](styles.md#which-source-wins).
  Icons alone keep theirs, so that they stay in their boxes: a text is an icon when its first font is its style's font of icons
  (`icons.font`).
- **It is a curve,** from the size that the style gives to the size drawn, and not a factor alone: some systems enlarge large text
  less.
- **A list's rows grow with it,** by its ratio at the list's own size of text, to a height whole in pixels of the screen. All code
  reads a row's height in one place (`Ui::row_pixels`), so that rows never overlap.
- **No other length grows.** Give a box that holds a text a least size, not a fixed one, or the text overflows.

## Density and more contrast

- **They reach a style by the themes' names alone.** A theme gives other values under the same names; the rules and the
  [tokens](themes.md) that name them follow. No factor is applied, not even to a token that the density's theme lacks: one missed a compact theme
  on 52 of its 128 uses.
- **A length or a colour that code writes as a number stays the author's,** exact, as every toolkit read keeps it: a colour replaced alone parts a text
  from its background.
- **A program whose own tokens should follow** gives its own themes for each density and for high contrast, or gives them the
  look's values by name in its theme: `mixer_knob_gap $space_m`.
- **Durations and plain numbers never change with density.**
- **The program chooses the look's themes itself,** of colours, high contrast among them, and of density: nothing reads light or dark nor contrast in
  `Preferences` but the program, until the look is a value.

## Less motion, less transparency

- **Less motion ends every transition at once,** those under way too, and a bar of progress that shows no share stands still.
- **Less transparency makes [the frame that uwui draws around a window](frame-bar.md) solid,** at once.

## Not built yet

They come at uwui's [Stage 1](stages.md), unless a rule says otherwise.

- **Light or dark, more contrast:** the interface chooses the look's set of values itself, once the look is [a value](themes.md). Without a preference of
  light or dark, it takes the one that the look's author chose. The system's accent is not followed.
- **Forced colours,** Windows' contrast themes and the web's `forced-colors`, come [beside Pluto](../ROADMAP.md#beside-pluto-what-stage-1-left), and join `Preferences`
  with the first code that reads them: the system gives a few colours by role, for text and
  its background, selected text and its background, disabled text, links, a button's face and its text.
  - Any look keeps its shapes and takes these colours. Every colour that names no role gives way, a sheet's as code's; one written
    in code, to the role that pairs with its property, never to nothing.
  - An element whose colour is its content, a swatch, an image, a game's view, may opt out, and what lies below it then does too.
- **Less motion:** a move, a scale, a shape or a blur changes at once; an opacity or a colour keeps a brief fade. A motion that
  lasts stops, and shows a still state that its part gives.
- **Less transparency:** glass and backdrops are drawn opaque. A look gives a set of values for it, reached by their names as for
  contrast.
- **Icons grow with the text** (owner), and so do a check box, a switch and the button that holds an icon alone, with [uwui's look](../plan/1.30-uwuis-look.md). Kept at their
  size, they are lost beside a text at 200 %, for the very person who enlarged it. The buttons of the window's bar, whose height stays, keep theirs. Until then icons keep their size.
- **Saving power,** on battery or in the system's saving mode: effects [lighten](motion.md).
- **The *couch* density,** for a screen across the room, enlarges a whole root, numbers written in code included, by a factor over
  its target's scale, with a theme for the named values. It is built with its first reader.

## See also

- [Style sheets, an element's own style, transitions](styles.md)
- [Themes, tokens and looks](themes.md): what a component that draws itself reads of these
- [Motion and effects at their lowest cost](motion.md): effects made lighter
