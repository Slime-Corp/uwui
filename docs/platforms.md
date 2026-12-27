# What works on each platform

What uwui's desktop host does today, function by function, and the test that proves it. Where uwui is
going is in [the roadmap](ROADMAP.md).

uwui is not usable yet: its code and its tests live in
[SlimeEngine](https://github.com/Slime-Corp/SlimeEngine), whose CI runs them, until its milestone
M6d.11 moves them here
([ADR-0393](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0393-uwuis-platforms-on-a-page-of-its-own-available-names-its-test.md)).

## Four words

- **Available**: it works, and a test that CI runs on that platform fails when it breaks,
  [named below](#the-tests).
- **Experimental**: it works in part, or no test in CI holds it there. A note says what is missing.
- **Planned**: it does not exist yet. [Below](#what-is-planned), when.
- **Not checked**: it is written, and neither a test nor a person has tried it there.

A dash: it has no meaning there, or it is left out, which a note tells.

A cell changes with the code or the test that changes it.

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
| Drawn again once the graphics card is lost | Available | Available | Available | Available |
| An agent let in by the person | Available | Not checked | Available | Available |
| A report left by a crash | Available | Not checked | Available | Experimental (9) |
| Drawing without Vulkan or Direct3D 12 | Planned | Planned | Planned | — |

1. What the system sends is translated by code that tests cover, but no test sends it to a window.
2. One scale for the whole screen, from the X resources' `Xft.dpi`.
3. Its windows are drawn at the display's scale; no test moves one to another scale.
4. The window manager's own. A test reads what uwui asks of it, to maximize, restore and minimize; none runs
   under a window manager.
5. The system's own: uwui's comes after the 1.0.
6. Tested in Yuna, sway and KWin. GNOME takes no other input method than its own: tried there by hand.
7. Left out until a person asks for it
   ([ADR-0380](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0380-m6d8-cut-by-subject-in-five-the-middle-buttons-paste-with-the-desktops-settings.md)).
8. A test reads the window and acts in it as a screen reader does, through the system's own service: AT-SPI
   on Linux, UI Automation on Windows. No test runs Orca, Narrator or another screen reader itself.
9. A test checks how the program ends after a panic, not the report that it leaves.

## What is planned

- **Gestures**: [Stage 1](ROADMAP.md#stage-1-writing-an-application).
- **The rest of macOS**, its screen readers among it, and **drawing without Vulkan or Direct3D 12**, on the
  processor by uwui's own means: [after the 1.0](ROADMAP.md#after-the-10).

## The tests

In `crates/uwui-desktop/tests`: `rest.rs` for Linux, `windows.rs`, `macos.rs`; those marked † are in
`crates/uwui-windowing/tests/x11.rs`. A test named for Linux alone runs on Wayland and on X11.

- **A window**, and **the mouse's pointer and buttons**
  - Linux: `the_application_rests_wakes_for_the_pointer_and_ends_on_a_signal`
  - Windows: `the_application_rests_wakes_for_the_mouse_and_closes_when_asked`; for the buttons,
    `a_name_typed_into_the_field_is_the_row_that_add_makes`
  - macOS: `the_application_rests_wakes_for_the_mouse_and_closes_by_its_button`; for the buttons,
    `an_agent_attaches_as_the_person_allows_it`
- **Several windows**
  - Linux: `several_windows_rest_close_one_by_one_and_end_on_one_question`
  - Windows: `two_windows_rest_and_the_program_hears_a_wake_and_ctrl_break_once_its_first_closed`
  - macOS: `each_window_opens_below_and_right_of_the_one_in_use_and_goes_alone`
- **The wheel and the trackpad**
  - macOS: `the_application_rests_wakes_for_the_mouse_and_closes_by_its_button` (the wheel),
    `the_trackpad_scrolls_and_its_momentum_goes_on_then_it_rests`
- **The cursor's shape**
  - Wayland: `the_application_rests_wakes_for_the_pointer_and_ends_on_a_signal`
  - X11: `the_cursor_shows_each_shape_asked_over_the_window` †
  - Windows: `the_application_rests_wakes_for_the_mouse_and_closes_when_asked`
  - macOS: `the_cursor_takes_the_shape_of_what_lies_under_it`
- **The keyboard**
  - Linux: `the_application_rests_wakes_for_the_pointer_and_ends_on_a_signal`; X11 also:
    `keys_typed_reach_the_window_with_the_servers_keymap_and_repeat` †
  - Windows: `a_name_typed_into_the_field_is_the_row_that_add_makes`
- **Touch**
  - Windows: `a_tap_on_add_through_touch_makes_one_row_where_the_runner_injects_it`
- **The display's scale**
  - Wayland: `the_window_draws_at_the_scale_that_the_compositor_prefers`
  - X11: `the_scale_follows_the_x_resources_dpi` †
  - Windows: `a_change_of_the_displays_scale_keeps_the_windows_size_in_logical_pixels`
- **The window's bar**
  - Wayland: `the_window_moves_resizes_maximizes_minimizes_and_closes_by_its_bar`
  - Windows: `uwuis_bar_moves_maximizes_restores_minimizes_and_closes_the_window`
  - macOS: `the_systems_buttons_zoom_minimize_and_fill_the_display`
- **Text copied and pasted**
  - Linux: `a_text_is_copied_and_pasted_between_programs`
  - Windows: `a_text_is_copied_and_pasted_with_another_program`
- **Input methods**
  - Wayland: `an_input_method_writes_in_a_field`
  - Windows: `microsofts_japanese_method_writes_in_the_fields`
- **Screen readers**
  - Linux: no test of these files, but `scripts/screen-reader-check.sh application`
  - Windows: `a_screen_reader_reads_the_application_and_acts_in_it`
- **Drawn again once the graphics card is lost**
  - Linux, Windows: `the_application_draws_again_after_its_device_and_its_surface_are_lost`
  - macOS: `it_draws_again_after_its_device_and_its_surface_are_lost`
- **An agent let in by the person**
  - Wayland, Windows, macOS: `an_agent_attaches_as_the_person_allows_it`
- **A report left by a crash**
  - Wayland: `a_panic_leaves_its_report_and_the_next_start_finds_each_runs_marker`
  - Windows: `a_stop_that_panics_as_the_session_ends_is_a_crash`

How uwui's host behaves in each of five compositors is in
[SlimeEngine's table](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/compositors.md), until
the move brings uwui's rows here.

## Versions and graphics cards

- **Windows** 10 or later; CI runs it on Windows Server. **macOS** 15 or later; CI runs it on macOS 26,
  and on macOS 15 each week.
- uwui draws through Vulkan on Linux, Direct3D 12 on Windows, Metal on macOS: by wgpu today, soon by itself
  ([ADR-0400](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0400-the-gpu-reached-directly-uwui-then-the-engine-leave-wgpu.md)).
- Run on AMD's cards, on Linux. CI has none: it draws on the processor, through lavapipe on Linux and
  WARP on Windows, and on macOS through the Metal of GitHub's machines. NVIDIA's and Intel's cards are
  not checked.

## Where nothing runs yet

- **Android**, phones: at [Stage 5](ROADMAP.md#stage-5-pluto-on-android-phones).
- **The web**, through WebGPU alone: at [Stage 5b](ROADMAP.md#stage-5b-pluto-on-the-web).
- **Televisions**, **iOS** and **tvOS**:
  [after the 1.0](ROADMAP.md#after-the-10).

Each has its column once uwui's host runs on it.
