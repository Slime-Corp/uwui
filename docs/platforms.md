# What works on each platform

What uwui's desktop host does today, function by function, and the test that proves it. Where uwui is
going is in [the roadmap](ROADMAP.md).

uwui is not usable yet: its public API changes until [the 1.0](ROADMAP.md).

## Four words

- **Available**: it works, and a test that CI runs on that platform fails when it breaks,
  [named below](#the-tests).
- **Experimental**: it works in part, or no test in CI holds it there. A note says what is missing.
- **Planned**: it does not exist yet. [Below](#what-is-planned), when.
- **Not checked**: it is written, and neither a test nor a person has tried it there.

A dash: it has no meaning there; or, where a note says so, it is left out.

A cell changes with the code or the test that changes it. [`scripts/platforms.py`](../scripts/platforms.py),
which `scripts/check.sh` runs, refuses a fifth word, and an available cell whose test is not named below or
does not exist. That CI runs the test, and that it checks what the row says, is for the review to see.

## The table

| Function | Linux, Wayland | Linux, X11 | Windows | macOS |
|---|---|---|---|---|
| A window: opened, drawn, at rest, closed | Available | Available | Available | Available |
| Several windows | Available | Available | Available | Available |
| The mouse's pointer and buttons | Available | Available | Available | Available |
| The wheel and the trackpad | Experimental (1) | Experimental (1) | Experimental (1) | Available |
| The cursor's shape | Available | Available | Available | Available |
| The keyboard | Available | Available | Available | Planned |
| Touch | Experimental (1) | Experimental (1) | Available | — |
| Gestures | Planned | Planned | Planned | Planned |
| The display's scale | Available | Available (2) | Available | Experimental (3) |
| The window's bar | Available | Experimental (4) | Available | Available (5) |
| Text copied and pasted | Available | Available | Available | Planned |
| Input methods, for Chinese, Japanese or Korean | Available (6) | — (7) | Available | Planned |
| Screen readers | Available (8) | Available (8) | Available (8) | Planned |
| The system's preferences: light or dark, contrast, less motion | Available (9) | Available (9) | Available (9) | Planned |
| Files chosen in the system's own window | Available (11) | Available (11) | Available | Planned |
| A window brought to the front by another program's word | Available (12) | Experimental (4) | Not checked | Planned |
| One instance: a second start gives way to the first | Available (12) | Available | Available | Planned |
| The system's notifications, their buttons, and the window that comes for a press | Available (12) | Available | Available | Planned |
| An icon in the tray, by which a program without a window comes back | Available (12) | Available | Available | Planned |
| Drawn again once the graphics card is lost | Available | Available | Available | Available |
| An agent let in by the person | Available | Not checked | Available | Available |
| A report left by a crash | Available | Not checked | Available | Experimental (10) |
| A program tested without a window | Available | Available | Available | Available |
| Timers, and what other threads send | Available | Available | Available | Available |
| Drawing without Vulkan or Direct3D 12 | Planned | Planned | Planned | — |

1. What the system sends is translated by code that tests cover, but no test sends it to a window.
2. One scale for the whole screen, from the X resources' `Xft.dpi`.
3. Its windows are drawn at the display's scale; no test moves one to another scale.
4. The window manager's own. A test reads what uwui asks of it, to maximize, restore, minimize and come to the front; none runs
   under a window manager.
5. The system's own: uwui's comes after the 1.0.
6. Tested in Yuna, sway and KWin. GNOME takes no other input method than its own: tried there by hand.
7. Left out until a person asks for it
   ([ADR-0380](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0380-m6d8-cut-by-subject-in-five-the-middle-buttons-paste-with-the-desktops-settings.md)).
8. A test reads the window and acts in it as a screen reader does, through the system's own service: AT-SPI
   on Linux, UI Automation on Windows. No test runs Orca, Narrator or another screen reader itself.
9. On Linux, read from the desktop's settings portal; the tests answer in its place, and no desktop's own portal was tried. The
   size of text comes from GNOME alone, less transparency from none. Windows says them all. The interface follows them all, light or dark and
   contrast where its look [gives values for each](rules/themes.md#a-look).
10. A test checks how the program ends after a panic, not the report that it leaves.
11. Asked of the desktop's portal; the tests answer in its place. GTK's own was tried by hand. The window stands over the program's
    where the compositor lets one program name its window to another, which Yuna does not yet.
12. By the token that comes with it. The compositor decides: sway, as it is set at first, only marks the window.

## What is planned

- **Gestures**: [beside Pluto](ROADMAP.md#beside-pluto-what-stage-1-left).
- **The rest of macOS**, its screen readers among it, and **drawing without Vulkan or Direct3D 12**, on the
  processor by uwui's own means: [after the 1.0](ROADMAP.md#after-the-10).

## The tests

One line for a function of the table and its platforms. *Linux* is both Wayland and X11. The tests are in
`crates/uwui-desktop/tests`: `rest.rs` for Linux, `windows.rs`, `macos.rs`, and `application.rs` for them all; those of X11's own are in
`crates/uwui-windowing/tests/x11.rs`.

- **A window: opened, drawn, at rest, closed**
  - Linux: `the_application_rests_wakes_for_the_pointer_and_ends_on_a_signal`
  - Windows: `the_application_rests_wakes_for_the_mouse_and_closes_when_asked`
  - macOS: `the_application_rests_wakes_for_the_mouse_and_closes_by_its_button`
- **Several windows**
  - Linux: `several_windows_rest_close_one_by_one_and_end_on_one_question`
  - Windows: `two_windows_rest_and_the_program_hears_a_wake_and_ctrl_break_once_its_first_closed`
  - macOS: `each_window_opens_below_and_right_of_the_one_in_use_and_goes_alone`
- **The mouse's pointer and buttons**
  - Linux: `the_application_rests_wakes_for_the_pointer_and_ends_on_a_signal`
  - Windows: `the_application_rests_wakes_for_the_mouse_and_closes_when_asked`, and for the buttons
    `a_name_typed_into_the_field_is_the_row_that_add_makes`
  - macOS: `the_application_rests_wakes_for_the_mouse_and_closes_by_its_button`, and for the buttons
    `an_agent_attaches_as_the_person_allows_it`
- **The wheel and the trackpad**
  - macOS: `the_application_rests_wakes_for_the_mouse_and_closes_by_its_button` (the wheel),
    `the_trackpad_scrolls_and_its_momentum_goes_on_then_it_rests`
- **The cursor's shape**
  - Wayland: `the_application_rests_wakes_for_the_pointer_and_ends_on_a_signal`
  - X11: `the_cursor_shows_each_shape_asked_over_the_window`
  - Windows: `the_application_rests_wakes_for_the_mouse_and_closes_when_asked`
  - macOS: `the_cursor_takes_the_shape_of_what_lies_under_it`
- **The keyboard**
  - Linux: `the_application_rests_wakes_for_the_pointer_and_ends_on_a_signal`
  - X11: `keys_typed_reach_the_window_with_the_servers_keymap_and_repeat`
  - Windows: `a_name_typed_into_the_field_is_the_row_that_add_makes`
- **Touch**
  - Windows: `a_tap_on_add_through_touch_makes_one_row_where_the_runner_injects_it`
- **The display's scale**
  - Wayland: `the_window_draws_at_the_scale_that_the_compositor_prefers`
  - X11: `the_scale_follows_the_x_resources_dpi`
  - Windows: `a_change_of_the_displays_scale_keeps_the_windows_size_in_logical_pixels`
- **The window's bar**
  - Wayland: `the_window_moves_resizes_maximizes_minimizes_and_closes_by_its_bar`
  - Windows: `uwuis_bar_moves_maximizes_restores_minimizes_and_closes_the_window`
  - macOS: `the_systems_buttons_zoom_minimize_and_fill_the_display`
- **Text copied and pasted**
  - Linux: `a_text_is_copied_and_pasted_between_programs`
  - Windows: `a_text_is_copied_and_pasted_with_another_program`
- **Input methods, for Chinese, Japanese or Korean**
  - Wayland: `an_input_method_writes_in_a_field`
  - Windows: `microsofts_japanese_method_writes_in_the_fields`
- **Screen readers**
  - Linux: `scripts/screen-reader-check.sh`, no test of those files
  - Windows: `a_screen_reader_reads_the_application_and_acts_in_it`
- **The system's preferences: light or dark, contrast, less motion**
  - Linux: `the_desktops_preferences_reach_the_window_and_the_next_start`
  - Windows: `the_persons_settings_reach_the_window_as_they_change`
- **Files chosen in the system's own window**
  - Linux: `the_window_that_chooses_a_file_stands_on_the_programs_and_closes_with_it`
  - Windows: `windows_own_window_that_chooses_a_file_stands_over_the_examples_and_goes_with_it`
- **A window brought to the front by another program's word**
  - Wayland: `another_programs_token_brings_the_window_to_the_front`
  - X11: `a_start_from_another_program_brings_the_window_to_the_front`
- **One instance: a second start gives way to the first**
  - Linux: `another_start_gives_what_it_was_given_to_the_first_which_comes_to_the_front`
  - Windows: `another_start_gives_what_it_was_given_to_the_first_which_comes_to_the_front`
- **The system's notifications, their buttons, and the window that comes for a press**
  - Linux, Windows: `a_notification_pressed_names_its_button_and_brings_the_window_to_the_front`
- **An icon in the tray, by which a program without a window comes back**
  - Linux, Windows: `a_program_stays_without_a_window_while_its_icon_shows`
- **Drawn again once the graphics card is lost**
  - Linux, Windows: `the_application_draws_again_after_its_device_and_its_surface_are_lost`
  - macOS: `it_draws_again_after_its_device_and_its_surface_are_lost`
- **An agent let in by the person**
  - Wayland, Windows, macOS: `an_agent_attaches_as_the_person_allows_it`
- **A report left by a crash**
  - Wayland: `a_panic_leaves_its_report_and_the_next_start_finds_each_runs_marker`
  - Windows: `a_stop_that_panics_as_the_session_ends_is_a_crash`
- **A program tested without a window**
  - Linux, Windows, macOS: `a_name_written_then_added_is_the_lists_last_row`
- **Timers, and what other threads send**
  - Linux: `a_hidden_windows_tasks_run_without_a_frame`
  - Windows: `two_windows_rest_and_the_program_hears_a_wake_and_ctrl_break_once_its_first_closed`
  - macOS: `each_window_opens_below_and_right_of_the_one_in_use_and_goes_alone`

## In each compositor

The desktop host's example, `application`, run without a screen in five compositors: Yuna, in which
`scripts/check.sh` runs too, and the reference of each family, sway (wlroots), KWin (KDE), Mutter (GNOME),
and X11 through Xvfb. Niri runs beside them for two rows alone, the window that chooses a file and
the window brought to the front. [`scripts/compositors.sh`](../scripts/compositors.sh) observes each row and fails where
an observation differs from its cell: a change of behaviour then changes the table, or the code. CI's
`compositors` workflow runs it for each.

```sh
nix develop .#compositors -c scripts/compositors.sh yuna|sway|kwin|mutter|niri|x11
```

Each run writes its report, the compositor's protocols as `wayland-info` lists them, and its logs to
`target/compositors/<compositor>/`. KWin and Mutter draw with Mesa on the CPU, as on CI's runners, which have
no GPU; on a machine that has one, Mutter still opens it to allocate its buffers. Since 6.8, KWin draws
nothing without a graphics card or `/dev/udmabuf`, the kernel's buffers in memory, which CI's workflow opens
to it. Niri has no output without a screen: it runs in a window that fills a headless sway's, on CI's machines
alone, since on a developer's it may be the session's own. CI's runs set the table. A cell that starts with "—" is not observed: what it says comes from
elsewhere.

| | Yuna | sway | KWin | Mutter | Niri | X11 (Xvfb) |
|---|---|---|---|---|---|---|
| Version | — 0.1.0 | — 1.12 | — 6.8.4 | — 51.1 | — 26.04 | — 21.1.25 |
| Input | — wlroots' virtual pointer and keyboard | — wlroots' virtual pointer and keyboard | — libei | — libei | — wlroots' virtual pointer and keyboard | — XTest |
| Output's refresh | 240 Hz | 240 Hz | 60 Hz | 240 Hz | 60 Hz | — none |
| Presentation times | CLOCK_MONOTONIC | CLOCK_MONOTONIC | CLOCK_MONOTONIC | CLOCK_MONOTONIC | CLOCK_MONOTONIC | — none |
| At rest | pass | pass | pass | pass | — not run | pass |
| Hidden | a timer ends and a message comes without a frame | not run, the window still shows | a timer ends and a message comes without a frame | a timer ends and a message comes without a frame | — not run | not run, the window still shows |
| Bar | the compositor's | the compositor's | the compositor's | uwui's, no protocol | — not run | — no window manager under Xvfb |
| Bar's parts | not run, the compositor's | not run, the compositor's | not run, the compositor's | moved, resized by its margin, passed through beyond it, maximized, restored, minimized, closed | — not run | — the window manager's |
| Frame | not run, the compositor's | not run, the compositor's | not run, the compositor's | margins, regions and alpha given | — not run | — the window manager's |
| Period told | 4.167 ms | none, measured from the signals | 16.667 ms | 4.167 ms | — not run | none, measured from the signals |
| Keys | typed | typed | typed | typed | — not run | typed |
| Cursor | by shape | by shape | by shape | by shape | — not run | by shape |
| Scale | 1.5 | 1.5 | 1.5 | 1.5 | — not run | 1.5 |
| Losses | drawn again | drawn again | drawn again | drawn again | — not run | drawn again |
| Windows | two at rest, closed one by one | two at rest, closed one by one | two at rest, closed one by one | two at rest, closed one by one | — not run | two at rest, closed one by one |
| Clipboard | copied and pasted, lost after its program's end | copied and pasted, lost after its program's end | copied and pasted, lost after its program's end | copied and pasted, kept after its program's end | — not run | copied and pasted, lost after its program's end |
| Preferences | followed | followed | followed | followed, the bar's buttons placed | — not run | followed |
| File dialog | alone, closed with it | over its window, closed with it | over its window, closed with it | over its window, closed with it | over its window, closed with it | over its window, closed with it |
| Front | comes with another program's token, and not without | stays behind | comes with another program's token, and not without | comes with another program's token, and not without | comes with another program's token, and not without | — not run, no window manager under Xvfb |
| One instance | comes to the front for another start | stays behind | comes to the front for another start | comes to the front for another start | comes to the front for another start | — not run, no window manager under Xvfb |
| Notification | a press brings the window to the front | a press leaves it behind | a press brings the window to the front | a press brings the window to the front | a press brings the window to the front | — not run, no window manager under Xvfb |
| Tray | a press opens a window in front | a press opens a window in front | a press opens a window in front | a press opens a window in front | a press opens a window in front | — not run, no window manager under Xvfb |
| Input method | kept when left; at rest; never ends; composed, written | kept when left; at rest; ends, another comes; composed, written, deleted, told | kept when left; at rest; never ends; composed, written, deleted, told | — GNOME Shell's alone, checked by hand | — not run | — not served |
| Screen readers | read and used, right at scale 1.5, margins of 0 and 0 | read and used, right at scale 1.5, margins of 0 and 0 | read and used, right at scale 1.5, margins of 0 and 0 | read and used, right at scale 1.5, margins of 24 and 22 | — not run | read and used, right on the screen, the window moved |

The rows:

- **Version**: nixpkgs' at the revision that `flake.lock` pins; Yuna's own, at the revision that `flake.nix`
  does.
- **Input**: how the series gives a person's input
  ([`scripts/compositor-input.py`](../scripts/compositor-input.py)).
- **Output's refresh** and **Presentation times**: the output's current rate, and the clock of
  `wp_presentation`, as `wayland-info` lists them; the series asks Yuna, sway and Mutter for 240 Hz.
- **At rest**: an image presented and at rest after its start; the pointer put on the button *Add*, whose hover
  draws frames, and at rest again; then ended by SIGTERM through its closing. On X11, at rest too while
  `xdotool` clicks, scrolls and types Shift over the root window, far from the example's own.
- **Hidden**: the example's window minimized, where the compositor does so; then a timer of its own ends and a thread's message
  comes, each changing what it shows, and it gives the compositor no image.
- **Bar**: whether the compositor took `zxdg_toplevel_decoration_v1`'s server side, in the example's log written
  with `WAYLAND_DEBUG=client`; else uwui draws the bar. Xvfb has no window manager, which would draw it on X11.
- **Bar's parts**: where uwui draws the bar, its frame's shadow forced on lavapipe (`UWUI_FRAME_SHADOW=1`), the
  window moved by its caption, resized by its bottom right corner from its margin, a click in its bottom margin
  beyond the edges' reach passing through to what lies behind, maximized without margins, its image opaque, and
  restored, then minimized, by its buttons, each by the request that the compositor took, seen from the window's
  place under the pointer, its geometry and the size of its buffers; then a second run closed by its button,
  which ends it with status 0.
- **Frame**: where uwui draws the frame, its shadow forced on lavapipe, what the example gives the compositor of
  its window's shape with its images, as its protocol tells: the window within margins of its surface, wider
  below; its geometry, the window's size; an input region of the window and the edges' reach into each margin,
  short of its end; an opaque region of the window less its rounded corners; its image with alpha.
- **Period told**: the display's period that `wp_presentation` tells with the first image shown, in the example's
  log. Where it tells none, the host takes the current mode's period of the output that the image was in step
  with, and where that output tells none either, measures the period from the signals' gaps: the row tells the
  compositor's presentation alone. On X11, Present tells the images shown where the driver presents through it,
  which lavapipe does not, and RandR the period, which Xvfb does not: the trace of the same run tells whether any
  showed.
- **Keys**, **Cursor** and **Scale**: the example's field clicked, `s` and `a` typed through the compositor, and
  the row that *Add* makes named `sa`; its cursor set by `wp_cursor_shape_v1`'s shape, or left to the compositor;
  the scale that its window drew at on an output at 1.5, its image's width over its logical width. On X11, the
  keys go to the window that the series gives the focus, the one under the pointer; the cursor and the scale are
  read from `uwui-windowing`'s own test under the same server: each cursor's shape over the window as XFixes
  shows it to another client, and the scale that the window drew at with the X resources' `Xft.dpi` set to 144.
- **Losses**: the GPU device lost on purpose, then the surface given up, each followed by a new swap chain's image
  presented and the example at rest; then the fourth device lost ending it with status 1, the application stopped.
- **Windows**: a second window opened, both draw their first image and rest; the first closes while the second goes
  on and settles; a third opens; a termination signal is asked once for both, which end with the run; then the
  only window closed ends the run with status 0.
- **Clipboard**: two examples: a text copied by the keys in one's field and pasted by them, a long one copied by
  one program and read by the other, then whether the copy is still there once its program ended, which is the
  compositor's choice, or on X11 the clipboard manager's, none running under Xvfb.
- **Preferences**: the desktop's settings, given by a portal that the test plays on a bus of its own: those of the start, then
  each change, written on the example's screen, at rest between them; where uwui draws the bar, its buttons at the ends that the
  desktop gives them, and none that it leaves out; then a second run whose portal never answers, which starts on the last ones.
- **File dialog**: the item *Open…* of the example's menu chosen, a portal that the test plays on a bus of its own asked for a window, and over
  which; the example at rest while it shows; what it answers written; then one asked again and the example's window closed, which takes it back.
- **Front**: the example behind another program's window, maximized, which the person presses; asked to come without a token, then with
  the one that the compositor gave the other for that press.
- **One instance**: the example with `--once`, on a bus that the test starts, started again: the second start opens nothing and ends, the first writes
  what it was given and rests; started again with the token of another program that lies over it, it comes to the front or not; ended,
  it leaves its place to the next start.
- **Tray**: the example has an icon, in a bar that the test plays, and no window: at rest, then its icon pressed while another program has the
  keyboard, whether the window that it opens takes it; another start, a bar that ends and comes back, one that does not, and its menu.
- **Notification**: the example shows one, on a server that the test plays; pressed while another program that lies over the example has
  the keyboard, with the token that the compositor gave that one, it names its button, goes, and the window comes to the front or not.
- **Input method**: the example's fields written in through the compositor's input method, `zwp_text_input_v3`,
  which the test drives: what it composes, commits and deletes around the caret, the text and the caret's place
  told back to it; a composition kept as its field, or its window, is left, or ended by the program's own text,
  none of it coming late in the next field; a method that ends, and another that comes; the example at rest while
  its field takes text. sway takes the method as a client, and KWin starts it. Yuna's is for agents alone: it
  deletes nothing, and tells it only that a field takes text.
- **Screen readers**: the example read and used through AT-SPI, on a private bus, by
  [`scripts/screen-reader-check.sh`](../scripts/screen-reader-check.sh): whether each element's box is where the
  example says that it is, at the output's scale, and the margins of the frame that uwui draws, which the boxes
  leave out. X11 tells the window's place on the screen, Wayland none.

### What differs

- **The bar.** Mutter draws none: uwui draws its own there. Yuna takes the server's side of xdg-decoration and
  draws no bar, as a tiling compositor may: a window there has none.
- **The window that chooses files.** Yuna has no `xdg_foreign`, by which a window of the portal's is told to stand on the program's: it stands alone
  there, and closes with it still.
- **Coming to the front.** sway only marks a window that asks for it, even with another program's token, unless its `focus_on_window_activation` says
  otherwise. X11 has no token of the compositor's to give: `uwui-windowing`'s own test reads what is asked of a window manager.
- **The clipboard.** On Wayland, the host reads and writes through the core protocol, which all four give to the
  program that holds the keyboard. Mutter alone keeps a copy once its program ended; it refuses, without a word, a
  second copy that names the same press while the first lives, which the host lets go of before.
- **Input methods.** sway takes any program that speaks `zwp_input_method_v2`, KWin the one that its settings
  name, Yuna its own. Mutter gives a program none: GNOME's is IBus, through GNOME Shell. When the window loses the
  keyboard, KWin writes what was being composed, sway, Yuna and GNOME leave it to the program. GNOME sends what it
  composed in the last field after the next one started.
- **Rates and clocks.** KWin's virtual output refreshes at 60 Hz: neither an option nor a custom mode of its
  settings changes it. Xvfb gives no refresh rate, but its Present notifies each refresh asked, on a timer of the
  server's own at 60 Hz, in microseconds of `CLOCK_MONOTONIC`: the host's frames follow them (read on 2026-11-19,
  Xvfb 21.1.24). It refuses, about once, a connection made just as another closes: the X11 layer's own tests wait
  a tenth of a second before each window.
- **Focus on X11.** Without a window manager, Xvfb gives no window the keyboard's focus: the series gives it to the
  window under the pointer, as a manager whose focus follows the pointer would.

### What the series does not check

- Variable refresh rates: no headless compositor emulates one; they are checked by hand on the owner's displays.
- A compositor that gives integer scales alone, another presentation clock than `CLOCK_MONOTONIC`, no
  `wp_cursor_shape_v1` or no `xdg_activation_v1`: none of the four on Wayland is such ([debt](debt.md)).
- The shadow of uwui's frame on a screen: Mutter's headless output keeps no image to read, so GNOME's is checked by
  hand, and uwui draws no frame in Yuna.
- On X11, a window manager's bar, its minimizing and its cursors: Xvfb runs no window manager.
- Real input methods, with their dictionaries and their windows: tried by hand, headless, fcitx5 in sway and KWin,
  IBus in GNOME Shell.
- KWin at 240 Hz, which its virtual output does not give.

## Versions and graphics cards

- **Windows** 10 or later; CI runs it on Windows Server. **macOS** 15 or later; CI runs it on macOS 26,
  and on macOS 15 each week.
- uwui draws through Vulkan on Linux, Direct3D 12 on Windows, Metal on macOS, by its own calls
  ([ADR-0400](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0400-the-gpu-reached-directly-uwui-then-the-engine-leave-wgpu.md)).
- Run on AMD's cards, on Linux. CI has none: it draws on the processor, through lavapipe on Linux and
  WARP on Windows, and on macOS through the Metal of GitHub's machines. NVIDIA's and Intel's cards are
  not checked.

## Where nothing runs yet

- **Android**, phones: at [Stage 5](ROADMAP.md#stage-5-pluto-on-android-phones). CI compiles the core and the
  renderer on Vulkan for it.
- **The web**, through WebGPU alone: at [Stage 5b](ROADMAP.md#stage-5b-pluto-on-the-web). CI draws the renderer's
  test images in Chromium, on its WebGPU on the processor.
- **Televisions**, **iOS** and **tvOS**:
  [after the 1.0](ROADMAP.md#after-the-10).

Each has its column once uwui's host runs on it.
