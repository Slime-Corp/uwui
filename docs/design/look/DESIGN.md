# uwui's look

A mock-up in HTML of the look that an interface on uwui has when it brings none of its own: sober, readable, finished. The owner has not validated it yet.
[Milestone 1.30](../../plan/1.30-uwuis-look.md) builds it; its code is a model for whoever builds, and none of it is taken over.

Open `index.html` in a browser: its bar chooses the page, the theme, the contrast, the density, the size of the text and the motion. `values.css` alone holds the
values, `look.css` the controls, `surfaces.css` what is larger; the rest is what they are shown on. `python3 contrast.py` checks the contrasts.

## What it is

- **After Pluto's desktop** (owner): its blacks, its sizes, its slider. Neutral greys, Geist, Lucide's icons.
- **No accent of its own.** `--main`, white on dark and black on light, says what is on and the main action. A program gives its colour in its place.
- **One light, from above.** What can be pressed catches it on its upper edge; what takes a text or a value is sunk; what is on is bright.
- **Panels are docked** (owner): areas of the window, told apart by their shade and one line. Only what comes over the rest has a shadow: a menu, a dialog, a notice, a
  panel that the person took out.
- **A state is never said by a colour alone:** a disc with a mark waits for the person, a ring is at work, a cross failed, a tick is done.
- **Nothing moves at rest, nor while something works.** Colours fade in 110 ms, a switch slides in 160 ms.

## Parts and states

Every control has these states: at rest, under the pointer, pressed, with the keyboard's focus, off. The focus is a line of 2 px, around what is raised, inside what
touches its neighbours. The table says what comes beside them.

| Component | Parts | States of its own |
|---|---|---|
| Button | ground, icon, label | main, ordinary, quiet, one that destroys, icon alone; one that stays pressed is on or off |
| Check box | box, tick, label | on, off |
| Switch | rail, knob | on is full and bright, off is hollow with a smaller knob |
| Segments | well, segment | chosen is raised, with an edge that is seen |
| Slider | well, filled part, knob; name and figure above | |
| List to choose from | label, chevron; then its menu, whose lines stand under the label | open; an option is chosen, or under the pointer |
| Field | frame, text, placeholder, caret, chosen part; before it an icon, after it a unit, steps, a mark or a button | empty, being composed, being checked, refused with why below |
| Fields for a search, a secret, a number, several lines | the same frame | the search has something to clear; the secret is hidden or shown |
| Progress | track, filled part | with a share; without one, dim and still |
| Section | header, chevron, title, a control of its own, content | open, folded |
| Tabs | bar, tab, icon, title, count, bar of light, button that closes | shown, in the stack that holds the keyboard or in another; not kept yet; too many, the last ones in a menu |
| Row of a list or a tree | lines of the levels, chevron, icon, name, figure, bar of light | open, folded, chosen, chosen with its neighbour, taken away by a drag, about to receive |
| A list without rows | title, text, button | nothing yet, on their way, not to be had |
| Scroll bar, line between two areas | thumb; line | thin at rest, wide under the pointer, bright when held |
| Window bar | menus or nothing, title, buttons | in use, or another window is |
| Menu | ground, line, tick, label, shortcut, chevron, separator | ticked, submenu open, off |
| Tooltip | title, text | without a title |
| Floating panel | bar, chevron, title, button that closes, content, corner | open, folded |
| Notice | mark, text, button that closes, buttons, progress | tells, went well, warns, failed, at work |
| Palette of commands | field, line, name, shortcut | the chosen line |
| Dialog | veil, title, text, buttons | |
| Sheet of shortcuts | title, scope, keys, name | |
| An agent asks | title, what it says of itself, the program that connected, level, buttons | every button is alike: none is the main one, and none holds the focus; all off for the first half second |
| Agents attached | name, *asked to act*, level, *Detach*, *Forget this agent* | asked to act, or not |

## What a preference changes

- **More contrast:** black or white, texts at 7 to 1, an edge around every part, no shadow. The usual themes hold 4.5 to 1 for a text and 3 to 1 for an edge or a mark.
- **Density:** the compact one has a text of 13 and controls of 28 in place of 15 and 32.
- **Size of the text:** icons, check boxes, switches and the buttons that hold an icon alone grow with it (owner): kept at their size, they are lost beside a text at
  200 %, for the very person who enlarged it. Every height is a least height and gives way. What stood on one line takes two where the room is short. The name of a tab or
  a row ends with dots, and its tooltip says it whole. The window's bar keeps its height, and its buttons their size.
- **Less motion:** what moves or changes its size does so at once; a colour keeps its short fade.
- **Less transparency:** nothing changes but the frame of the window, solid. The look has no glass; its veil and its washes are there to be read through.

## Not settled

- **A progress without a share is still here,** and moves in uwui.
- **Menus in the window's bar** wait for a program's own content there, [not built yet](../../rules/frame-bar.md).

## Refused

- Panels that float on the ground (owner), tiles, a capsule.
- A coloured button to close the window: closing destroys nothing.
- A drawing that shimmers while rows are on their way.
