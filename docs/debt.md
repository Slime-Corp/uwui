# Known debt

This file holds uwui's known debt that is still open.
Each item says what is missing or wrong, why it stayed, and where it is followed, when it is: a milestone, a stage or a decision.
A milestone to come, a file of its own in `plan/`, names the items that it settles by their bold titles; an item leaves this file once settled, but for the
parts that it says are followed elsewhere, which stay.
What the code does by choice, and its documentation says, is not debt.

Until 2026-12-28 this file was a part of [SlimeEngine's](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/debt.md), where uwui was written: the milestones done that it names, M6d.7c or M6d.9a1, are that repository's, and an item that
says so has its other half there.
An *ADR* is a record of a past decision, kept in SlimeEngine's repository. The *series* is the headless compositors in which uwui's desktop host is tested.

## Decisions left open

Where two decisions of the past contradict each other, or leave a case out. Each waits for the owner, and is put when a milestone needs its answer: read the code and the decisions it
names again first, since one of them may have settled it. Once answered, it goes on its topic's [page of rules](rules/README.md), and leaves this list.

- **Which modest computer measures a slow processor, little memory and a battery,** before the 1.0: the owner's laptop no longer starts, and was never measured. [The lowest GPU](quality-bar.md#machines) stands in
  for its GPU alone. Until then no figure says that uwui is smooth on such a computer; what [1.29](plan/1.29-canvas-keeps-its-items.md) saves there, [what is drawn between Stages 4 and 5](ROADMAP.md#between-stages-4-and-5-only-what-changed-is-drawn), whose exit is an energy, and the
  rules that name the laptop wait for it.
- **Escape, and a press outside, on a floating panel:** whether they close it ([ADR-0404](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0404-what-a-frame-of-uwui-does-again-its-layers-seats-groups-and-elements-in-a-text.md)).
- **A stylus that acts as a mouse** where a program does not read it, before the 1.0 ([ADR-0318](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0318-windows-keys-from-their-messages-altgr-neither-control-nor-alt-touch-and-the-pen-through-pointer-messages.md), [ADR-0353](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0353-uwuis-1-0-for-the-owners-projects-linux-windows-and-android-phones-what-waits-what-is-withdrawn.md)).
- **An application's warm start** within 100 ms or 150 ms, before the 1.0 ([ADR-0190](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0190-uwuis-requirements.md), [ADR-0192](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0192-the-budget-of-a-cold-start.md)).
- **What a component shows without a look,** before the 1.0 ([ADR-0230](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0230-the-cores-roles-and-each-kinds-defaults.md), [ADR-0356](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0356-one-base-look-in-uwui-every-other-look-its-programs.md)).
- **Whether an application may refuse the system's power saving,** before the 1.0 ([ADR-0190](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0190-uwuis-requirements.md)).
- **One seat whose pointer and keys are in two windows,** before the 1.0 ([ADR-0256](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0256-each-root-on-its-target-each-target-its-input-the-active-target-m6d5c3-cut-in-two.md), [ADR-0404](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0404-what-a-frame-of-uwui-does-again-its-layers-seats-groups-and-elements-in-a-text.md)).
- **A level of right that holds the declared actions alone.** To run one action, an agent is let read all that the program shows and do all that a person could. Waiting for a program that asks for it is what is
  recommended: a level more is one more question to the person.
- **What passes from SlimeEngine to uwui,** decided with it: the licence of engine code written again here at the port ([ADR-0279](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0279-one-windowing-layer-a-seam-in-uwuis-host-now-the-engine-moved-onto-it-at-a-port.md), [ADR-0321](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0321-m6d9a3a2-cut-in-five-agents-attach-through-sockets-and-pipes-asked-each-time-or-granted-marked-and-named-the-windowed-checks-in-yuna.md)).

## What is missing or wrong

- **The kit of tests does not try a widget that stands only within another:** a tab, a segment, a splitter, the header of a section, a floating panel, a window's own buttons. `uwui_testing::Kit` gives a widget alone, and presses its middle. Their own tests hold
  what an agent may not do to them, but no list of ways is gone through. To add once a program writes such a pair.
- **No case of `uwui-hosting` makes a guest panic in `lend` or `release`, nor `lend` find the device lacking:** the stand-in host then closes every interface and tells the person, which nothing
  checks; nor that a device found lacking once the host closed its door closes none. A case needs a moment more to fail at, in `lend`, which each guest in a case must know, and a `Watched` that takes
  a panic in `release` for one, not for a guest dropped with the device lent. To add with uwui's guest.
- **The bounds of memory of the channel for agents are its carrier's, estimated, and leave room** ([ADR-0252](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0252-the-channels-bounds-of-memory-kept-by-its-carrier-until-a-second-one.md)).
  The bytes unwritten and the connections welcomed are kept by `uwui-agent-channel`'s listener, not by the core, until a second carrier; their figures are estimates.
  The program stops taking a connection's requests once its writer is behind, but what it took already is answered still: a connection's requests in flight may each bring an answer as large as a capture, which no bound counts until it is made.
  A reader blocked on its socket when the bound is passed holds the one request it read until it is not.
  A tool that sends a line that is not a message, then stays connected without reading, holds its place among those welcomed until it goes.
  A request's line costs many times its size while it is read ([`measurements.md`](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/measurements.md#m6d9a1b1-requests-in-flight)), and the program then holds the value and its request a moment, which no test measures.
  A tool that uses again a number that it has in flight gets the refusal under that number, which its own session reads as that request's answer; the core's tool never does.
  The values of events waiting to be written are not counted in the bytes unwritten: one of each event subscribed to, on each connection ([ADR-0254](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0254-events-declared-in-the-welcome-replaced-in-the-carrier-published-at-the-frames-end.md)).
  An event waits behind the message being written on its connection, which may be an image of 1 GiB.
  Followed [beside Pluto](ROADMAP.md#beside-pluto-what-stage-1-left), whose carrier of `uwui dev` is the second to keep the bounds, and which moves them into the core.
- **An agent's tool does not find an application in Apple's sandbox** ([ADR-0338](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0338-m6d7d-cut-in-four-uwuis-crates-tested-on-a-hosted-mac-the-channels-sockets-in-the-users-folder.md)).
  Such an application, as every one of the Mac App Store, gets from macOS a folder of caches of its own, where it listens and no tool looks; with a long identifier, the path leaves no room for a socket's name, and it does not listen.
  Read in Apple's sources of OS X 10.9, the last published, and not tried.
  Followed after the 1.0, with uwui's packaging for macOS.
- **An application on uwui alone gives agents no capture, and no tool starts one** ([ADR-0336](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0336-m6d9a3a2c2b-the-persons-roots-drawn-apart-one-consent-for-both-hosts-in-the-looks-colors.md)).
  `uwui-desktop` answers the interface's family but `interface/capture_element`, which it refuses: it has no path that reads its window's image back from the GPU.
  An agent reaches such an application once the person started it and turned listening on; no tool starts one with a token, as SlimeEngine's `slime-mcp` starts a game.
  Followed [beside Pluto](ROADMAP.md#beside-pluto-what-stage-1-left), whose MCP library starts what it drives.
- **No test reads the pixels of the prompt and the mark on uwui's desktop host** ([ADR-0336](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0336-m6d9a3a2c2b-the-persons-roots-drawn-apart-one-consent-for-both-hosts-in-the-looks-colors.md)).
  `uwui-desktop`'s tests click the prompt and the mark in a headless Yuna and on Windows' CI, where they find them in the interface's layout; that they show was seen by eye, on images of Yuna's screen, on 2026-12-24.
  SlimeEngine's `slime-app` has such a test of its own pixels, `the_frame_rendered_holds_the_mark`.
  Nor does a test see that a host calls its channel where it must as a window closes, takes the focus, loses its device or its surface, holds its frames hidden while a request waits, or fails to draw the prompt: the parts are tested without a window, their calls in `host.rs` read alone.
  Followed at [1.24](plan/1.24-palette-notices-prompt.md).
- **A tool that gives up attaching to a program leaves the person's prompt up** ([ADR-0321](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0321-m6d9a3a2-cut-in-five-agents-attach-through-sockets-and-pipes-asked-each-time-or-granted-marked-and-named-the-windowed-checks-in-yuna.md)).
  `uwui_agent_channel::Client::attach` cannot be cancelled yet: the thread that attaches waits on until the person answers or the client's ten minutes pass, its hello still asking; an agent that tries again meanwhile is asked about behind it.
  SlimeEngine's `slime-mcp`, whose `attach_program` gives the call up at once, holds the other half.
  Followed [beside Pluto](ROADMAP.md#beside-pluto-what-stage-1-left), whose MCP library carries a cancel to its carrier.
- **`uwui-agent-channel` writes its files and reads their version itself** ([ADR-0333](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0333-m6d9a3a2c2-cut-in-two-grants-hashed-by-blake3-in-kdl-refuse-first-the-persons-actions-the-hosts.md)).
  Its grants' documents are written whole by a writer of its own, the third beside SlimeEngine's `slime-files`' and `uwui-desktop`'s crash directory's, and their `version` node read by a reader of its own, the second beside `uwui`'s: it may depend on no crate of SlimeEngine's nor on `uwui`.
  Its writer syncs the file and, on Unix, its folder, and locks the document while it reads it again and writes it; it keeps no backup, which `slime-files` does not either for such small state.
  uwui's desktop host writes again what SlimeEngine's files and signals do, one copy under each licence: its crash directory finds the user's state directory, writes the tally beside and renames it, and holds its marker by a lock (`crates/uwui-desktop/src/crash.rs`), as `slime-files` does; its second termination signal follows SlimeEngine's `crates/slime-app/src/signal.rs` (`crates/uwui-windowing/src/wake.rs`).
  Its tally's write does not sync its directory, which `slime-files` does: a power cut just after may leave one run uncounted.
  Followed [beside Pluto](ROADMAP.md#beside-pluto-what-stage-1-left), where one small crate writes and reads such files for the others; the engine takes it as it stands on uwui's host.
- **Yuna tiles otherwise by default since [its pull request 64](https://github.com/Slime-Corp/Yuna/pull/64)** (revision `a21ff682`), which nothing here meets while `flake.nix` pins the revision before.
  A window alone will fill the output less its gaps, 1888 × 1048 at 1080p, where it takes the left half. The comments of `crates/uwui-desktop/tests/rest.rs` that lay a first window in a column at the left, on `window_origin` too, become false then, and the output's middle, tried first, lies in the window.
  Followed when the pin is raised past it: correct them, and run `scripts/check.sh windowed`.
- **`scripts/host-cost.py` still runs in a headless sway** ([ADR-0337](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0337-yuna-in-westons-place.md)).
  It moves to Yuna, against a new baseline: no figure compares across compositors. The audit of 2026-12-29 took [its figures](quality-bar.md#budgets) in sway still, the script not being moved yet.
  Followed by [N1](PLAN.md#beside-it), which measures again on the present machine.
- **No compositor of the series lacks the protocols that Weston lacked** ([ADR-0337](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0337-yuna-in-westons-place.md)).
  Weston gave integer scales alone, `CLOCK_MONOTONIC_RAW` as its presentation's clock, and neither `wp_cursor_shape_v1` nor `xdg_activation_v1`.
  An image drawn at an integer scale, and a time of that clock placed on the host's, are tested in `uwui-windowing` without a compositor.
  Nothing tests the scale read from the outputs that a window lies on, where the compositor prefers none for its surface, nor the desktop host's start where either protocol is missing.
  Followed when a compositor of the series lacks one of them, or a person's report names one that does.
- **The code's comments, its public documentation among them, name decisions by a path that this repository does not have**, `docs/adr/…`.
  They are SlimeEngine's files, where uwui was written: some 500 comments, left as they were so that each file moved is the same to the byte. [`AGENTS.md`](../AGENTS.md) says where to read them.
  A reader of uwui's rustdoc finds no such file. The reason itself takes the path's place wherever a comment is touched; what is left in a public item goes at [1.33](plan/1.33-stage-ends.md).
- **A test of the channel's subscriptions fails on Windows now and then** ([ADR-0254](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0254-events-declared-in-the-welcome-replaced-in-the-carrier-published-at-the-frames-end.md)).
  `a_subscription_cancelled_before_its_answer_is_answered_so_and_starts_nothing`, `slime-channel`'s until M6d.9a3a2b and `uwui-agent-channel`'s since, failed twice in a row on `feeb792`, then passed on `e3ba654`, the same binary passing on `b1bd343`: the cancel of a subscription was not seen in ten seconds.
  The test sees the cancel only while the connection's writer, blocked by an answer of 32 MiB that the tool does not read, has not taken the subscription; if the system lets the writer write it whole, the writer takes the subscription at once, and the cancel is gone before the test looks. Not confirmed.
  Its failure now says the bytes unwritten, the items to write and the cancels: 0 bytes unwritten confirms it, and the test then needs a writer held otherwise than by the system's buffers.
  It failed so on 2026-12-14, on M6d.7e2b1's run of `d91d25a8`: "0 bytes unwritten, 0 items to write, cancels {}, the connection open", which confirms it.
  Followed at the next failure.
- **The budget of a frame for the tools' requests is not measured from input to present** ([ADR-0252](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0252-the-channels-bounds-of-memory-kept-by-its-carrier-until-a-second-one.md)).
  It is measured by a headless run's frames of SlimeEngine's, with agents at the channel's bounds; no measure of input to present gives its program an agent.
  A frame takes one request of each connection whatever the budget; a page of a list takes its share of it past a floor of visits, so that seven agents listing make frames of about 1.7 ms, 1 ms of it the measure's rest ([`measurements.md`](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/measurements.md#m6d9a1b3b1-lists)), where they made frames of about 4 ms before; a request of another kind that costs much, as a capture, still takes what it costs.
  Followed [beside Pluto](ROADMAP.md#beside-pluto-what-stage-1-left), whose measures of input to present run on uwui's own host, with its agents.
- **A key that the interface keeps from the person's own action says nothing on the screen** ([ADR-0382](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0382-the-declared-action-its-names-text-and-typed-parameters-asked-of-the-person-by-default.md)).
  Enter on what an agent focused, or in a palette that an agent had a hand in, runs nothing that asks the person: the log alone says why, and a person who does not read it presses again. The reason that an action cannot run now (`Ui::unavailable`) is not shown on what it greys either.
  uwui writes no words of its own to a person but those that the program gives it; followed at [1.24](plan/1.24-palette-notices-prompt.md), with its own texts.
- **Nothing checks that an action's name never comes back for another** ([ADR-0382](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0382-the-declared-action-its-names-text-and-typed-parameters-asked-of-the-person-by-default.md)).
  `Actions::new` sees one version's set alone; a record of the names that a program gave, held by a test, would.
  Followed at [1.32](plan/1.32-reference-for-agents.md), which writes the reference that agents read: no name is promised before a first stable version.
- **The core for agents writes a float that is not finite as `null`** ([ADR-0246](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0246-one-core-for-agents-cut-in-five-a-session-without-input-or-output.md)).
  JSON holds no other; a family's float reads `null` as a fault, so such a float is refused where it is read, not where it is written, and a family holds no optional float, which would read it as none (`uwui_agent::write`).
  Followed [beside Pluto](ROADMAP.md#beside-pluto-what-stage-1-left), whose carrier of the core writes its messages.
- **A list of elements read by pages may stop before its end** ([ADR-0260](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0260-a-long-list-read-by-pages-a-cursor-bound-to-its-maker-pages-bounded-by-time-m6d9a1b3b-cut-in-two.md)).
  A cursor of elements grows with the depth of the tree: past the depth that `uwui_agent::page::MARGIN` gives, a page for a tool whose line is short may pass that line, and the list stops there.
  SlimeEngine's debt holds the answers of its own families that are not paged.
  Followed [beside Pluto](ROADMAP.md#beside-pluto-what-stage-1-left), whose families page what can grow.
- **A page of a list costs more than what it gives** ([ADR-0260](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0260-a-long-list-read-by-pages-a-cursor-bound-to-its-maker-pages-bounded-by-time-m6d9a1b3b-cut-in-two.md)).
  A page counts its items' JSON as it makes them, and the listener counts the answer again (`Outgoing::answer`), outside the page's share of time.
  An element visited is made into its whole meaning, its value and its description copied, before the filter reads its role and name.
  Followed [beside Pluto](ROADMAP.md#beside-pluto-what-stage-1-left), whose carrier of the core counts once, and which benchmarks its walks.
  SlimeEngine's debt holds what its own lists cost, its entities' and its journal's.
- **A host lets the waits on elements go itself** ([ADR-0312](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0312-waits-on-elements-kept-by-uwui-a-reader-for-waits-reads-what-a-condition-reads.md)).
  `uwui::agents::Waits` checks a target's waits only after its frames, and `Ui::remove_target`, which removes a target's roots, leaves the waits that a `Waits` holds on it, and the readers of meaning made on it, each one of the interface's 64 slots: a host of several windows cancels the waits of one that closes, and drops its readers, itself.
  Followed [beside Pluto](ROADMAP.md#beside-pluto-what-stage-1-left), whose hosts hold several windows.
- **Part of the core's messages is described by hand** ([ADR-0308](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0308-m6d9a2c-cut-in-four-each-familys-messages-described-in-lines-read-from-its-types-a-kept-copy-for-each-version.md)).
  The envelope, written by two private types, and the replies to `subscribe` and `unsubscribe` are lines that the core's test writes by hand; the parameters of `subscribe`, typed for their description, are still read by hand, to say what is wrong with each name.
  A change of them escapes the test, which a review catches; so does a field read or written by a function of its own, which `schemars` describes as its type says.
  Followed [beside Pluto](ROADMAP.md#beside-pluto-what-stage-1-left), with `uwui dev`'s carrier, which adds the minor to the descriptions ([ADR-0278](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0278-families-versioned-by-major-and-minor-tools-speaking-several-majors.md)).
- **The process's number that binds the cursors has no randomness on the web** ([ADR-0260](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0260-a-long-list-read-by-pages-a-cursor-bound-to-its-maker-pages-bounded-by-time-m6d9a1b3b-cut-in-two.md)).
  `uwui-agent-channel` draws it with `getrandom`, falling back on `std`'s hashing keys, which are not random on `wasm32-unknown-unknown`.
  Followed at the web's carrier, which draws it from its host.
- **The rest of an application on uwui is measured on Wayland alone** ([measured at M6d.0b](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/measurements.md#m6d0b-a-program-on-uwuis-start-and-rest-measured-from-outside)).
  SlimeEngine's example `widgets`, which [ADR-0180](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0180-one-canvas-and-the-frameworks-foundations.md) names, moves two progress bars without end and draws 60 frames a second.
  Since M6d.7a1, `uwui-desktop`'s `application` example is checked at rest in Yuna, sway, KWin and Mutter, none of its threads waking in 10 s ([`compositors.md`](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/compositors.md)).
  Its rest is measured on Wayland since M6d.7a2c1: no frame, no wake-up, no time on the processor ([`measurements.md`](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/measurements.md#m6d7a2c1-uwuis-desktop-host-measured)); on X11, it is checked under Xvfb since M6d.7b1, not measured, and Xwayland is checked by hand alone; on Windows, it is checked on CI's runner since M6d.7c1, each thread's cycles unchanged in 10 s, not measured.
- **On X11, uwui's desktop host's touch and layouts reach no test against a server, its scale is one for the screen, and a pointer grabbed elsewhere can leave it told focused** ([ADR-0313](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0313-x11s-keyboard-through-xinput2-and-libxkbcommon-x11-its-cursor-themed-its-scale-from-xft-dpi.md)).
  Xvfb has no touch device and XTest makes none: XInput 2.2's touches are translated by tests without a server (`crates/uwui-windowing/src/x11/touch.rs`), and reach a window nowhere in CI.
  A layout switched, and XKB's `NewKeyboardNotify` of a new keymap, reach no test against a server: the core protocol's keymap that the tests change gives one layout, and loading a keymap of two through XKB's `GetKbdByName` was not tried; XKB's state is translated by tests without a server.
  The scale is the X resources' `Xft.dpi`, one for the whole screen: a window moved to a display of another density keeps its scale.
  Where the server's focus follows the pointer, another client's grab of the pointer through XInput2 that ends over another window tells the window nothing: it stays told focused, and a modifier typed into the other window is told to it, until the pointer crosses its border again; no key reaches it meanwhile. Recorded rather than followed by asking the server where the pointer is, the owner's choice of 2026-11-20.
  Followed by the owner's check by hand under Xwayland ([`checks-by-hand.md`](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/checks-by-hand.md)); a scale per display [beside Pluto](ROADMAP.md#beside-pluto-what-stage-1-left), if a person asks for it.
- **uwui's desktop host on Windows draws on the signal rather than just in time, unmeasured on a graphics card, may hold a covered window wrongly or late, reads its keys and pointers through calls not seen in CI, and runs in CI on one display without a GPU** ([ADR-0317](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0317-m6d7c-cut-in-three-windows-on-windows-sys-its-frames-on-the-displays-vertical-blank-direct3d-12-by-default.md), [ADR-0320](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0320-m6d7c3-cut-in-three-a-windows-window-held-while-hidden-its-resume-told-at-once-its-sessions-end-never-held-back.md), [ADR-0322](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0322-a-windows-window-covered-by-others-chromiums-rule-borderless-displays-a-net-while-held.md)).
  The keys and the focus come from Windows' messages, touch and the pen from its pointer messages, since M6d.7c2 ([ADR-0318](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0318-windows-keys-from-their-messages-altgr-neither-control-nor-alt-touch-and-the-pen-through-pointer-messages.md)): their translation is unit-tested, on every platform for the keys; Windows' order of a press's character messages, the time that AltGr's Control shares with the right Alt, `GetKeyState` at `WM_SETFOCUS` and after a modal loop, and that answering the pointer messages stops Windows' mouse messages of them are read in Microsoft's documents, not seen. CI types plain keys into the example and presses its F11; French's and the international layout's dead keys, AltGr, both Shift keys, Alt+Space, Alt+F4, F10 and the media keys were seen once on hosted machines ([H1](https://github.com/Slime-Corp/SlimeEngine/blob/21a3c678541b01d74cd614354d939970b984b0a2/docs/stage-6d.md#h1--windows-checks-by-hand-made-on-hosted-machines)), and no test keeps them; a touch screen, a pen, and Win+V, which Windows Server lacks, are checked by hand.
  Of two Shift keys held, the first let go is told released at the second's release, which Windows tells alone, or sooner at a turn where `GetKeyState` already finds it up.
  A key held across Win32's modal loop of a move, a resize or the system's menu is forgotten: its release afterwards is told alone, as a key held as the focus comes; a modifier's release whose press the layer did not tell is not told, the modifiers telling its state. A release told alone is not paired, which the Linux layers do not promise either.
  A `WM_POINTERCAPTURECHANGED` that names the window itself, which Microsoft says internal processing can send, keeps the pointer: whether Windows then tells its lift is not seen; a finger that it would leave held is checked by hand with the touch screen.
  A dead key that Windows keeps across a change of the focus or of the layout gives the next key's press its character, and Space after it the dead key's, which Windows types: it keeps it from one window of the program to another, and spends it in another program's (seen on 2026-12-25). While AltGr is held, Windows' state does not tell the person's own left Control from the one that AltGr adds: it is told released.
  The layout's table, 2,048 calls of `ToUnicodeEx`, is built as the window opens and again at each change of layout; its cost at the start is not measured.
  A pen that Windows cancels, or whose capture another window takes, lets the mouse leave without its release: uwui gives up a mouse's press only at its next press, so that a drag that the pen began follows the mouse until then. A move of the mouse that Windows makes of touch without its signature, which another framework's report describes, reaches the host as the mouse's. Each point's time is the performance counter's, the host's own clock, but given as anchored: `uwui::time` has no source yet for a clock that the host knows.
  Its frames start on the signal, not just in time, unless `UWUI_JUST_IN_TIME=1` asks it, since M6d.7c3b ([ADR-0341](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0341-windows-images-times-from-dxgis-statistics-borrowed-from-wgpu-just-in-time-asked-until-measured.md)): the gain, input to shown and the frames missed, was measured on no graphics card, as the hosted machines have none, so that the default waits. `scripts/windows-host-times.ps1` makes the measure in about two minutes, in the virtual machine that the owner may give the graphics card, or on any Windows PC that has one ([checks by hand](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/checks-by-hand.md)); its result decides the default, on the page of rules.
  No frame drawn just in time was seen on Windows: WARP's last longer than half a period, which keeps them on the signal, so that the rule of the miss runs on a model alone (`pacing`'s tests), and nothing tests that the variable, and the period that DXGI's refreshes tell, reach the pacing: without either, frames would stay on the signal. When an image showed is read on `windows-2022` in CI, whose GitHub image will one day go, where DXGI tells it: `windows-2025` gives no time. What a real driver tells is not seen: several displays, which Microsoft calls unreliable, a variable refresh, a window on a plane of its own, and Hardware Flip Queue, which may need a `DwmFlush` that the host does not make. The last image shown alone is told: one followed by another before a reading is left out of the trace.
  A window covered whole by others holds its frames since M6d.7c4, computed from Windows' events and the windows' rectangles by a rule that cannot see everything. A window seen through a translucent window that Windows describes as opaque, drawn through DirectComposition with alpha or with a redirection bitmap's alpha, is held while seen, as through Windows Terminal at an opacity (seen on 2026-12-25), which ADR-0322 names as a reason to reconsider its rule; so is one that another program captures (a screen's sharing, a recording) while it is covered, which no API tells. `UWUI_COVERED_DRAWS=1` keeps such a window drawing; the application's own choice, with a game that must go on while hidden, waits for [beside Pluto](ROADMAP.md#beside-pluto-what-stage-1-left). A borderless window that fills its display, in the foreground, covers: a surface of the shell's or an overlay of that shape whose class the rule does not know would hold a window seen through it; the classes of Alt+Tab, the tasks' view, the taskbar's previews and Snap Assist were read on Windows Server 2025, whose shell is Windows 11's; those of Windows 10's shell come from Chromium's source, and Game Bar, which the server lacks, was not seen. An event that Windows does not tell, as a cover made translucent, is found by the walks made while the window is held, seconds later; a window that comes over the one followed without an event that the hooks hear keeps it drawing. Windows' moves are heard for a bounded number of processes. Windows gives a layered window a region of many rectangles, as CI's runner shows: an opaque layered window covers nothing, as in Chromium. The watch, and its hooks, end as the host waits without a frame asked and without a deadline soon: an application whose frames come further apart than that, on a timer, is never held, and each of its frames walks the windows anew. A click's end anywhere, which ends a capture, walks the windows while the host draws, as Chromium does for the taskbar's list of buttons, which ends one. The walk's cost among many windows is not measured; CI's runner has few. CI covers the example with a window of the test's own, opaque, partly, translucent, hidden, shown and closed, and previews it by Alt+Tab, on one display; the taskbar's previews, the tasks' view, a window at a scale of 150 %, and a window and a browser that fill the display without borders were seen once on a hosted machine; several displays are checked by hand. One cover's thread follows every window of the run since M6d.7e1b, the program's own among those that cover, their events told by their procedures ([ADR-0325](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0325-several-windows-on-windows-the-runs-state-apart-a-window-of-messages-a-signal-per-display.md)): a window that the program makes outside the layer, as a system's dialog, is walked but its events, which the hooks skip as the program's own, are not heard, so that its move is found by the walks made while a window is held. A window minimized, cloaked, its session locked or its display off holds its frames since M6d.7c3a; CI posts the lock's message and has the example cloak its own window; a cloak by the shell, on another virtual desktop, a session really locked or disconnected and a display off were seen once on hosted machines, the frames stopping and coming back each time. One cloak's hook serves every window of the run. A registration that Windows refuses leaves its reason unheard, with a warning: the session's lock, which may fail early in a log-on, is not tried again. A window that opens in a session already locked is held where another window of the run was told the lock; else it is not held until the session changes: Windows tells the lock's changes alone. The cloak's hook follows the program's own windows, so that other programs' cloaks wake nothing.
  Windows' notice of a resume turns the loop at once since M6d.7c3a; CI posts the suspend's and the resume's notices. Whether the clocks part on Modern Standby, and whether Windows tells the suspend there before it freezes the program, are not known: the time since the suspend's notice may then be short of the time frozen. A real sleep and hibernation are checked by hand.
  A deadline armed before a suspend is a relative waitable timer, assumed to count the sleep as the performance counter does; not checked.
  Filling the display is tested as the window opens, and through the example's F11 on CI's runner, there and back at one scale; a refused activation turned into a flash is not: seen once on a hosted machine, through the example's F8 and F9.
  A window that fills its display follows a change of its display's scale, not of its size alone, which `WM_DISPLAYCHANGE` tells the signal only: after a change of the display's resolution it keeps its size until it leaves the display. Leaving it, it comes back at its place, at the size in logical pixels that it had there, at the scale of the display that then holds it; the arithmetic is unit-tested, its way back seen in CI at one scale, and once across a change of scale on a hosted machine. A window that Windows had snapped to a side comes back at its place before the snap (seen on CI's runner), Windows' placement holding that one.
  A window may keep a wrong size after two changes of its display's scale close to each other: Windows, not done with the first, sizes the window once more by itself, by the ratio of both scales, without a word of it (a `WM_WINDOWPOSCHANGING` alone, no `WM_DPICHANGED`). A free window loses or gains a pixel or two; a snapped one may fall to two thirds of its size, or lose its place. Traced on a hosted machine on 2026-12-25: it resized after 19 of 59 changes 0.3 s apart, never after 120 changes 1 to 3 s apart; in CI, on a busier machine, once after a second; on 2026-12-26, a second apart, on two hosted machines of eight, and 4 times in 15 on one, never in 30 on two others; on 2026-12-27 and 2026-12-30, once each 3 s apart, in CI, a snapped window: CI's test of it fails so at times. The pixels missed by a snapped window earlier that day probably have this cause. Nothing corrects it: no documented sign tells this resize from one that is wanted. Whether a dock that changes the scale twice shows it, and whether other programs' windows suffer it, are not known: to be looked at on a Windows PC.
  CI's test of the bar's buttons through touch and the pen failed twice on 2026-12-30, the bar's buttons not found by the test after the window was maximized, both times at the same step, once F11 had filled the display and brought the window back; the next run passed each time, the second on the same commit, the first with the host's code the same. Why is not known: on 2026-12-31 it ran 400 times on hosted machines, alone or with the other touch test, some kept busy, some with the processes of Windows' touch keyboard ended before each run, and never failed so; CI's other tests, which come before it on the same desktop, were not run there. The failure now says what the window answered. Once in those runs, Windows refused the finger instead, its injection timed out (`ERROR_TIMEOUT`).
  Windows gives the mouse's moves coalesced, one a message; the points between, which `GetMouseMovePointsEx` keeps, are not read, nor the points of touch and the pen that Windows coalesces into one pointer message, which `GetPointerInfoHistory` keeps.
  The vertical blank followed is the one of the display that holds most of the window; a window across two displays draws at that one's rate.
  A Windows session's end gives the application its `stop` within `WM_ENDSESSION`, never held back, since M6d.7c3a; CI sends the messages; a real log-off was seen once on a hosted machine, the application stopping in it; a restart is checked by hand. A `stop` longer than Windows' limit, which `App::stop`'s rustdoc gives, may be cut short when the person or Windows ends the program. An end told while the host's own turn runs, which pumps no message today, is left to Windows without `stop`. After `stop`, the process ends at once through `TerminateProcess`, as Chromium ends it: no library's handler of a process's exit runs, as one could wait for a thread that Windows already stopped. An end that comes after the window closed, while `stop` runs, ends the process within five seconds, as Windows ends a program without a visible window. The application is not registered for a restart after an update (`RegisterApplicationRestart`, its command line its own), nor does the host read the battery saver's state (`GUID_POWER_SAVING_STATUS`): both followed [beside Pluto](ROADMAP.md#beside-pluto-what-stage-1-left).
  Closing the console that the program runs in ends it at once, with no clean end (the application may begin its `close_requested`, but its `stop` is not assured): Windows ends the process as soon as `ctrlc`'s handler returns (`crates/uwui-windowing/src/wake.rs`, [ADR-0012](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0012-clean-shutdown-on-termination-signals.md)), and the handler does not tell that event from Ctrl+C. Ctrl+C and Ctrl+Break ask. Asking for the close needs a handler of Windows' own, or a dependency: the owner's to decide.
  Not checked on Windows: whether the driver's wait for a vertical blank blocks or returns while the display is off, which ADR-0317 assumes it returns, so that a display's signal's thread ends within a period as the run ends or its display goes; and the resolution of `GetMessageTime`, which the mouse's times are anchored from: the system's tick, 15.6 ms by default, would give them in steps.
  The layer turns the host from Win32's loops of a move or a resize, which `WM_ENTERSIZEMOVE` starts. Windows' own wait after a press on the window's title, before its move begins, takes no message of the layer's: its frames and a termination signal wait for the move to begin, about half a second by winit's account; on a hosted machine, on 2026-12-25, no frame came from 0.3 to 0.6 s after the press, then they went on. Windows' loops while a button of the title (close, minimize, maximize) or the right button on the title is held take none either: they wait for the button's release. Since M6d.7e1b, every window of the program waits so, not the pressed one alone. With uwui's own bar, whose buttons answer the press themselves, the frames went on there while the close button or the right button was held; Windows' own caption was not tried.
  CI's runner has one display at 96 dots an inch, and no GPU; a test changes the display's scale there, by a call that Windows does not document (`DisplayConfigSetDeviceInfo`, of the kind -4), which an update of Windows may take away: two displays and a real driver's vertical blank run by hand alone.
  Followed by the owner's [checks by hand](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/checks-by-hand.md) on a Windows PC.
- **uwui's desktop host's notice of a resume on Linux is tested through a clock set, not a suspend** ([ADR-0315](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0315-a-resume-told-by-the-kernels-own-notice-and-given-to-the-program-as-an-action.md)).
  The kernel cancels the layer's timer on `CLOCK_REALTIME` as the system resumes or its clock is set: CI's headless job sets its runner's clock through `sudo`, and no test suspends a machine, so the kernel's call at a resume, `timerfd_resume`, is checked by hand alone.
  A suspend to idle whose timekeeping keeps running, as without a driver of the processor's idle states, is not told: the kernel measures no sleep.
  A step of a runner's wall clock while `uwui-desktop`'s rest test watches wakes the loop once and fails that test, which has no retry; its message names the step.
  The host's call of `Session::resumed` in its turn, before the turn's inputs, is checked by review alone: no test drives the host on a fake platform (the item on `Handler::closing` below).
  Followed by the owner's check by hand of a real suspend, deep and to idle, on Wayland and under Xwayland ([`checks-by-hand.md`](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/checks-by-hand.md)).
- **uwui's desktop host's X11 layer runs under Xvfb alone, with a software driver** ([ADR-0311](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0311-m6d7b-cut-in-three-x11s-window-frames-and-pointer-first-on-x11rb.md)).
  Xvfb has no window manager and no display: the window's requests to a window manager, RandR's period and a GPU's driver presenting through Present run nowhere in CI.
  The images shown are matched to the images asked by their order, which holds only if the driver presents each image asked once, through Present (`crates/uwui-windowing/src/x11/frames.rs`); lavapipe copies its images without Present, and tells none.
  A present that never reaches the server, as one the driver refuses or drops as it makes its swap chain again, a resize being the likeliest moment, would shift every later image's time onto the image before its own, a refresh late, for the rest of the run; nothing tells the layer of such a present, for which the host asked before it, though Vulkan's call answers the host since it left wgpu. Forgetting the images asked at a resize was tried and dropped: a present still waiting in the server at a resize is told after it.
  Where a window manager names itself, the layer's own hint of filling the screen, written before the map, is told as the window's state until the manager writes its own; one that never does leaves it for good.
  The loop's read of libxcb's queue before it waits is checked by review alone: no test makes events arrive while a reply is awaited.
  Followed by the owner's check by hand under Xwayland ([`checks-by-hand.md`](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/checks-by-hand.md)).
- **uwui's desktop host's frames drawn just in time are measured in a headless sway alone** ([ADR-0309](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0309-input-to-shown-measured-beside-input-to-present-in-motion-an-input-reaches-the-next-image.md)).
  Its margin, its prediction and the frames that miss are measured where wlroots' headless output composes on a timer, and composes a late image when it comes rather than at the next refresh as a display does.
  How a real compositor shows images composed while frames run and from idle, the lags that the host learns apart, is reasoned, not observed.
  A real display, under a variable refresh too, is checked by hand on the owner's machine, the frames that missed counted in a trace ([`checks-by-hand.md`](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/checks-by-hand.md)).
- **uwui's desktop host measures the display's period where the compositor tells none** ([ADR-0227](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0227-the-time-that-motion-reads.md)).
  Where `wp_presentation` tells a period of zero, the Wayland layer gives the current mode's period of the output that the image was in step with, since M6d.7e1a; where that output gives none either, as a virtual one may, the period is the median of the frame callbacks' gaps while frames follow each other, as before M6d.7a2c2 ([`compositors.md`](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/compositors.md)).
  Which headless compositor's output tells a mode is not recorded: the series' row tells the presentation's period alone.
  The grid is anchored on every presentation, also those without the `vsync` flag, whose times the compositor takes in software.
  Followed by the series, whose row of the period told reads the host's own from M6d.7e2's work on Wayland.
- **uwui's bar is uwui's on Linux and Windows, its shadow unmeasured on a compositor** ([ADR-0326](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0326-uwuis-bar-in-a-frame-of-its-own-the-kinds-of-a-point-m6d7e2-cut-in-three.md), [ADR-0328](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0328-the-frames-shape-decided-by-uwui-four-rounded-corners-a-solid-frame-m6d7e2b-cut-in-two.md), [ADR-0332](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0332-the-frames-shadow-forced-by-a-variable-of-the-environment-its-pixels-read-on-westons-screen.md)).
  The frame shows its margins, shadow and rounded corners on Wayland since M6d.7e2b2; a solid frame's edges are a band of four logical pixels of the window's own, which the content's border loses to the resize.
  Yuna takes the server's side of xdg-decoration and draws no bar: `scripts/check.sh` never shows uwui's frame, which CI's series alone tests, under Mutter.
  No test reads the shadow's pixels on a compositor's screen since Weston left the series ([ADR-0337](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0337-yuna-in-westons-place.md)): Mutter's headless output keeps no image to read, and Yuna leaves no window its own frame: it answers xdg-decoration with the server's side always, tells every window that it is tiled on its four edges, and cuts a window to its geometry as it draws it.
  What uwui draws is tested without a compositor (`uwui-render`'s `drawing` test). Followed by Yuna, asked for an option of tests that leaves the frame to the program.
  A tiled side has no margin, so no edge: a tiled window is resized from its shared side by the compositor's own means alone, where libadwaita keeps a transparent margin there.
  A floating panel's place is kept in the target's pixels, its margins included: it moves by the margins against the content as the window is maximized or restored.
  The minimal tier's machine keeps the shadow, unmeasured; what the compositor pays to blend the margins, and the power, are unmeasured: they need a compositor on a real display, the owner's present machine, then GNOME's by hand ([`checks-by-hand.md`](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/checks-by-hand.md)).
  The opaque region spares the compositor the window's inside.
  On Windows, uwui's bar lies within Windows' own frame ([ADR-0334](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0334-windows-bar-in-uwuis-layout-dwms-frame-kept-windows-caption-the-point-asked-of-the-host-m6d7e2c-cut-in-two.md)). A finger held on the button of maximizing is told to uwui alone: whether Windows would show Snap Layouts to it is not looked into, and the pen's and a finger's contact there are checked through injected ones alone. Snap Layouts are seen on CI's Windows Server 2025 alone, whose shell is Windows 11's: Windows 11 itself is unchecked. macOS's bar comes in uwui's layout at [M6d.7d4](plan/m6d.7d4.md).
  Windows 10's top, without DWM's visible border, is unchecked: CI's runner is Windows Server 2025, whose shell is Windows 11's.
  A maximized window's buttons stop short of the display's corner, by the bar's padding: a press in the corner itself falls on the caption, where Windows' own buttons reach it.
  CI does not check an auto-hidden taskbar under a maximized window, a scale changed while maximized, the pen on the bar's caption, a menu closed by a press on the caption through the layer, or Narrator reading one bar: by hand ([`checks-by-hand.md`](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/checks-by-hand.md)).
  Weston gives no window's menu, which a secondary click on the bar then does not show, and no cursor's shape over the edges.
  The bar's height is a constant of uwui's, `BAR_HEIGHT`, not a token of its themes: the host adds it to a window's size before the interface is styled.
  The bar's direction is the window's root's as the frame is first given; a root that changes its direction later leaves the buttons where they were.
  A finger that moves a window is tested on the layer's records alone, not in the series, which gives no touch: by hand on the Deck ([`checks-by-hand.md`](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/checks-by-hand.md)).
- **uwui's desktop host gives Windows' input methods one place to compose and one box, and some of them were not tried** ([ADR-0389](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0389-windows-input-methods-through-tsf-on-the-windows-crate-the-hosts-word-held-while-a-method-composes.md)).
  A method that moves the caret alone, without an edit, moves nothing: no edit says it, and TSF is told the caret's place back.
  Whatever part of the text a method asks the place of, it is given the caret's box, or that of the clause being converted; it is told no character under a point of the screen, so that a method cannot be pointed at a word.
  The clause being converted shows under a thicker line, as on Wayland; the other looks that a method gives its clauses, their colours and their dotted lines, do not show.
  TSF reads the text that the host tells, 4,000 bytes on each side of the selection: a method that would read further finds the text's end.
  What the program writes in a field while a method composes reaches the method once it ends: a completion that it offers meanwhile rests on the text before.
  A secret takes neither the emoji panel nor dictation, as in Windows' own fields.
  Dictation, which needs a microphone, Microsoft's Bopomofo, which composes nothing on the hosted machine, in its Notepad either, a second screen and scales above 100 % were not tried: by hand ([`checks-by-hand.md`](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/checks-by-hand.md)). Windows Terminal's contributors saw Bopomofo stop composing once another program had taken the keyboard in the middle of a composition: tried first.
  Until TSF hears that the keyboard is the program's, a moment after the first field that takes text, no method has the keys: a word typed in another field within that time stays in Latin letters.
  Where a program put its thread in COM's apartment of several threads, no method writes, and the log alone says it.
  No test reads a clause that a method marks by its look, which TSF refuses to a method that a test plays: seen with Microsoft's Japanese one, by the log and by the thicker line.
  Two edits taken in one turn are told back to TSF as the second undone, then done again: the text ends right, a place that a method keeps in it collapses. TSF told once a turn, as Wayland's compositors are, would settle it.
  A method that kept a composition alive once it is empty would hold the host's word back, and edit at the wrong place once the person moved the caret; none of Microsoft's does.
- **uwui's desktop host has no clipboard on macOS, no input method on X11, and loses a copy where the desktop keeps none** ([ADR-0379](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0379-the-clipboard-always-read-through-the-system-its-text-carried-within-the-loop.md), [ADR-0384](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0384-x11s-clipboard-a-copy-at-the-persons-time-a-read-at-the-servers.md), [ADR-0380](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0380-m6d8-cut-by-subject-in-five-the-middle-buttons-paste-with-the-desktops-settings.md)).
  On macOS, fields copy and paste nothing until [M6d.7d3](plan/m6d.7d3.md).
  On X11, a person who composes, Chinese, Japanese or Korean, on Xfce, MATE, i3 or KDE's X11 session, composes nothing there; dead keys and Compose work. Left out, the owner's choice; reopened if a person asks for it.
  On Wayland ([ADR-0387](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0387-text-input-one-contract-for-every-platform-a-composition-kept-as-its-field-is-left.md)), an on-screen keyboard is asked and never seen, and niri and COSMIC, whose numbers a test plays, are not run.
  sway drops, without a word, an edit that a method sends as the field tells a change.
  In CI's job of compositors, `an_input_method_writes_in_a_field` fails under sway at random, twice by 2026-12-31: the field holds にほん, not 日本; whether it is this same drop is not known.
  Each change of the field copies up to 8,000 bytes of its text to the layer, and a selection whole, however long; only what differs is sent.
  Of version 2's hints of what is composed, the clause alone is read: a `prediction`, a text that the person did not type, shows as composed, and is kept as typed when the focus leaves.
  The on-screen keyboard is asked as an input starts alone: once the person closed it, a tap in the same field does not bring it back.
  On Linux, a copy goes as its program ends, unless the desktop has a manager of the clipboard; one made before a press of the person's does nothing, on Wayland before a window of the program had the keyboard or a press, nor what `App::stop` copies. A copy asked without a press, as an assistive technology does, names the last press: it does nothing once another program copied since.
  A text past 16 MiB, or as many units of Windows' UTF-16, is not pasted, and nothing but the log tells the person.
  On Wayland, a paste asked within some 50 ms of its holder's end may give nothing; an old X11 program that offers `STRING` alone, in Latin-1, has its accents replaced.
  The middle button pastes nothing: with the desktop's settings, [beside Pluto](ROADMAP.md#beside-pluto-what-stage-1-left).
  On Wayland, a program that was stopped while others gave up reading it counts those readers among its sixteen until its next wait: a paste asked as it goes on may give nothing. Found by M6d.8a2's test, left to the next milestone that touches Wayland's pipes.
  A seat without a keyboard is tested by no test: seen by hand in a compositor.
  On X11, a program on Tk does not paste a text of 400,001 to 524,289 bytes, given on one property for GTK 4's sake ([ADR-0384](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0384-x11s-clipboard-a-copy-at-the-persons-time-a-read-at-the-servers.md)).
  X11's hand-over is tested with a clipboard manager that the test plays, not with a desktop's own.
- **uwui's desktop host reads one Wayland seat** ([ADR-0324](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0324-several-windows-the-run-ends-with-the-last-a-signal-asked-once-targets-removed-m6d7e-cut-in-three.md)).
  The outputs and the seats that come or go during the run are followed since M6d.7e1a, but the layer reads one seat at a time, the first that the compositor names, another once it goes: a second seat's pointer and keyboard, as sway's several seats give, reach no window.
  An output that comes or goes, a seat replaced, and the period read from the output that an image was in step with are not tested: their objects are a compositor's, which no unit test makes, and the series adds no output during a run; Yuna can, through `yuna msg request`.
  Followed [beside Pluto](ROADMAP.md#beside-pluto-what-stage-1-left), should a program read several seats.
- **That uwui's desktop host lets go of a window's surface in `Handler::closing` is checked by the runs alone** ([ADR-0302](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0302-m6d7a2b-cut-in-three-the-platform-layer-runs-the-loop-waylands-mouse-and-touch.md), [ADR-0324](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0324-several-windows-the-run-ends-with-the-last-a-signal-asked-once-targets-removed-m6d7e-cut-in-three.md)).
  The host's surface stands on the layer's raw handles. The layer's side is tested: every layer runs through `crates/uwui-windowing/src/running.rs`, whose tests on a fake platform find each window told closing before it is destroyed, those that the host closes during the run and those left as it ends, and the handler dropped before the windows, a panic's unwinding included.
  The host's side, a window's surface dropped in `closing` and the device with the last (`crates/uwui-desktop/src/host.rs`), fails no unit test if it changes: no test drives the host on a fake platform, whose windows the layer keeps private. The `rest` test that closes a window while another goes on runs it in each compositor of the series and under Xvfb, without telling the order apart.
  Followed at [Stage 5](ROADMAP.md#stage-5-pluto-on-android-phones), whose test host stands on a fake layer.
- **The cursor over a button was twice not the arrow on CI's Windows runner** ([ADR-0329](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0329-the-hosts-windows-job-made-reliable-a-pools-release-watched-again-turns-within-a-drag-yield-to-input.md)).
  On 2026-12-14, on a slow runner, `the_application_rests_wakes_for_the_mouse_and_closes_when_asked`
  (`crates/uwui-desktop/tests/windows.rs`) found another cursor than the arrow over *Add* for 2 s,
  after the hover drew, outside any modal loop; its cause is not known.
  On M6d.7e1a's run of `3491c40a`, `the_application_draws_while_the_person_resizes_its_window_down_to_its_smallest`
  found the cursor still Windows' own after the border: a resize's modal loop starved of the
  button's release, as the drag's was of the mouse's moves, would leave it so, which W1's fix
  would cover; not confirmed.
  Both tests now name the cursor shown and the window under it.
  On 2026-12-25, on M6d.9a3b2's run of `94bd0d68`, the second test failed so again, and named
  Windows' cursor of a program that starts (`IDC_APPSTARTING`), not an arrow of resizing, over the
  example's own window: the feedback that Windows gives as a process starts. M6d.8a1
  looked for it on a hosted machine: in six starts, the example showed the cursor of waiting, then the
  arrow within 0.7 s, never that one. Another program that starts on the runner may show it, over any
  window; not confirmed. If it comes again, the test may wait for that cursor to end, the owner's
  choice, as it waits longer.
- **A hidden window draws a frame at random in a test on CI's Windows runner** ([#78](https://github.com/Slime-Corp/uwui/issues/78), which lists the runs).
  `a_hidden_window_holds_its_frames_and_draws_again_once_shown` (`crates/uwui-desktop/tests/windows.rs`) counts one frame or two in the two seconds after a whole second without any, its session locked or the window cloaked.
  Not known: a frame on its way, late on a slow machine, or the one that an event of the window runs while it is hidden, which is meant (`crates/uwui-desktop/src/pacing.rs`) and which the test would then count wrongly.
- **uwui's desktop host's several windows share one thread and their costs are not measured** ([ADR-0324](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0324-several-windows-the-run-ends-with-the-last-a-signal-asked-once-targets-removed-m6d7e-cut-in-three.md)).
  One turn runs the application's step once, then draws each window whose frame is due, one after the other: under Fifo, which the host takes where a surface offers no Mailbox, a window whose image waits blocks the others' frames, and a hidden window whose interface moves draws once its signal is late after a wake, up to three times if a screen reader reads it, which on a driver without `wp_fifo_v1` may wait for a frame callback that a hidden surface never gets. Mesa's Vulkan driver offers Mailbox on Wayland.
  Each window's swap chain holds its images: the memory of several windows at 4K, and the turns and wakes of ten windows that move, are not measured; the quality bar sets no figure for them.
  A window whose surface cannot be made, as one on a display that the device's GPU does not draw, ends the run, as a surface lost past its budget does.
  On Windows, the windows share the host's one deadline: a window at rest stays watched by the cover's thread, its hooks alive, while another window's timer comes within a second. A later window opens beside the window in use, on its display; several displays, of different rates and scales, are checked by hand ([ADR-0325](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0325-several-windows-on-windows-the-runs-state-apart-a-window-of-messages-a-signal-per-display.md)).
  Followed [beside Pluto](ROADMAP.md#beside-pluto-what-stage-1-left), whose hosts hold many windows, the figures with them.
- **On X11, a window covered whole keeps drawing under a compositing manager** ([ADR-0264](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0264-the-lifecycle-before-each-targets-size-a-lost-surface-made-again-within-a-budget-m6d5e-cut-in-two.md)).
  Such a window holds its frames once the system says so; under a compositing manager, Xwayland included, the X server reports every window visible, and the window keeps drawing.
  uwui's layer reads that same notice, `VisibilityNotify` (`crates/uwui-windowing/src/x11/mod.rs`). SlimeEngine's debt holds what its own host does.
- **WARP's shader compiler crashes the process, now and then, when several threads compile shaders at once**, even on separate devices.
  It is an access violation (`STATUS_ACCESS_VIOLATION`) that other projects trace to `d3d10warp.dll`; no test can catch it, and no code of uwui's is involved.
  Seen once in SlimeEngine's CI on Windows, on 2026-10-13, in its own tests of textures, after about ten green runs.
  Other projects that test on WARP report it, and that running the tests one at a time avoids it.
  uwui's tests that draw on WARP are run so too.
- **uwui's image tests, budgets and machines rest on few graphics cards** ([ADR-0114](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0114-hardware-tiers-and-the-gpus-limits.md)).
  NVIDIA's and Intel's GPUs are untried, and stay so for now, the owner having no other machine ([ADR-0097](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0097-an-audit-pass-and-a-foundations-pass-before-stage-6.md)).
  A GPU rented in the cloud, a Steam Deck, or contributors would end it.
  The ratios that scale the hardware tiers' budgets to the RX 6900 XT are estimates from public benchmarks until the tiers' machines are measured.
  The handheld's ratio, a tenth, may be generous for the interface's canvas, whose cost lies more in writing pixels than in computing them: the Steam Deck writes them about twenty times slower than the RX 6900 XT ([ADR-0137](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0137-the-canvas.md)).
  SlimeEngine's debt holds what this means to its own renderer.
- **The calibration of the measuring machine is partial** ([ADR-0335](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0335-budgets-kept-on-the-rx-6900-xt-checked-on-the-measuring-machine-through-ratios-measured-on-the-engines-own-benchmarks.md), [ADR-0358](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0358-a-calibration-at-profile-peak-each-benchmark-at-the-commit-that-recorded-it.md)).
  `ui.tree.look` has no ratio of its own. Why the interface gains nothing on the RX 9070 XT is not known.
  SlimeEngine's debt holds the benchmarks of its own that have none.
- **The canvas draws nothing turned or scaled** ([ADR-0137](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0137-the-canvas.md)).
  The items name a transform, which the store holds after them, the identity alone; transforms of their own come with [Stage 2](ROADMAP.md#stage-2-a-games-interface), which builds what turns and scales items ([ADR-0194](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0194-stage-6d-uwui-leaving-the-engine.md), [ADR-0243](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0243-the-canvas-reads-its-items-by-index-from-a-buffer-or-a-texture.md)).
  Drawn turned on radeonsi's OpenGL ES, an image of colours differs from Vulkan's by up to 10/255 on a few pixels, in M6d.4a's prototype; Mesa's GL on the CPU does not show it; its cause is not known; followed at [Stage 2](ROADMAP.md#stage-2-a-games-interface), which turns items ([ADR-0243](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0243-the-canvas-reads-its-items-by-index-from-a-buffer-or-a-texture.md)).
  An image is read at its first level: one drawn much smaller than it is shows steps.
  An image's edges are neither rounded nor smoothed between two pixels.
  An image of colors darkens where an opaque texel meets a transparent one of another color, its texels filtered before they are multiplied by their alpha.
  A shadow is an approximation, a few hundredths of its alpha from the box blurred exactly.
  An image's number that is none, or infinite, is kept out by `min` and `max`, whose result Vulkan and Metal do not promise there: right on lavapipe, on CI's Macs and Windows machine and in the browser, not tried on a phone's GPU, and to be tried when Android comes.
  A canvas draws at most as many items as its store holds, a storage buffer, and never more than `MAX_CANVAS_ITEMS`; those past them are left out, with a warning.
  The interface's budget is checked on the RX 6900 XT alone, through ADR-0114's ratios.
  Writing a canvas's items into its buffer costs the CPU in proportion to their number, item by item ([`measurements.md`](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/measurements.md), M6b.3a): 100,000 items made in 3.1 ms and written in 2.9 ms, one written alone in 1.2 µs ([M6d.4a](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/measurements.md#m6d4a-the-canvass-prototype)); followed at [1.29](plan/1.29-canvas-keeps-its-items.md), where the canvas keeps its items across frames and writes what changed ([ADR-0243](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0243-the-canvas-reads-its-items-by-index-from-a-buffer-or-a-texture.md)).
- **An image whose description is not sRGB's is drawn as if it were** ([the rule](rules/colour.md)).
  Its colors come out wrong: duller for Display P3 and BT.2020, washed out for PQ and HLG. `UiStats::images_taken_for_srgb` counts such images, and a warning says so once for the whole program.
  Linear numbers are drawn right only from a texture that holds linear ones, encoded ones only from one of an sRGB format: nothing checks that a description and its texture agree.
  Followed after the 1.0, with wide gamuts and HDR images ([ADR-0354](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0354-uwuis-stages-to-its-1-0-each-ended-by-a-program-the-core-alone-frozen.md)).
- **uwui drawn with Direct3D 12 itself has run on Windows' renderer on the processor alone** ([ADR-0400](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0400-the-gpu-reached-directly-uwui-then-the-engine-leave-wgpu.md)).
  CI's Windows machine has no graphics card: no driver of one has drawn the canvas, the display lists nor the desktop host's windows, and their speed and their memory are not measured there.
  Not seen for the same reason: the choice among several GPUs, a window shown on a display wired to another GPU than the one that draws, how a window looks while a person resizes it, and a GPU really reset by Windows. CI has Direct3D take the device away (`RemoveDevice`), has the queue wait in place of a GPU that never answers, and tries the choice's rules on plain values (`crates/uwui-desktop/src/gpu/direct3d`).
  A window shows nothing behind it: DXGI refuses alpha to the swap chain of a window. A translucent window needs one made for DirectComposition, which nothing asks yet, as Windows draws the shadow and the corners around uwui's bar.
  Each draw sets a heap of descriptors of its own, which Microsoft says may cost a wait on some cards: to be measured on one, with several canvases in a frame; if it shows, one heap for the renderer, a range of it for each draw.
  Each draw copies its items into the card's own memory, since a pixel reads them several times: the gain and the copy's cost are not measured either.
  The shader's programs come from FXC, which runs on Windows alone: who changes the shader elsewhere takes them from what CI publishes when its test fails.
  No test refuses the mapping of a buffer that was made: the device that stands in refuses the device's own calls.
  Followed by the owner's [checks by hand](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/checks-by-hand.md) on a Windows PC, which draw with it since the host does.
- **A window that grows on an older Windows is black past its image until the next one** ([ADR-0400](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0400-the-gpu-reached-directly-uwui-then-the-engine-leave-wgpu.md)).
  uwui's desktop host asks DXGI for the window's color there; Windows Server 2025 shows it, Windows Server 2022 shows black, seen on GitHub's machines, whose GPU is the processor.
  The host draws the new size at once, so a person sees it for a frame, on a light look above all.
  Its test, `a_window_that_grew_shows_its_image_as_it_was`, fails there; CI runs it on Windows Server 2025 alone.
  Followed by the owner's [checks by hand](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/checks-by-hand.md) on a Windows PC.
- **uwui drawn with Metal itself gives no time of the GPU's** ([ADR-0400](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0400-the-gpu-reached-directly-uwui-then-the-engine-leave-wgpu.md)).
  Apple's GPUs time a pass at the ends of its stages and others between its draws, each to be written apart; CI's Macs, whose device lists no counter, can check neither.
  Until then a host reads the time of its whole command buffer, `GPUStartTime` and `GPUEndTime`; `tests/canvas_times.rs`, which measures by hand on Linux, does not run on a Mac.
  Followed by [the plan](PLAN.md#beside-it).
- **uwui drawn with Metal itself has run on GitHub's virtual Macs alone** ([ADR-0400](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0400-the-gpu-reached-directly-uwui-then-the-engine-leave-wgpu.md)).
  No real card has drawn it, and its speed and its memory are not measured there.
  macOS 15 also runs on Macs with Intel's processors, some with an AMD card whose memory is its own: CI has one with Intel's processor, whose virtual GPU says so of its memory, but which is neither Intel's nor AMD's.
  GitHub said in 2025 that it keeps this machine, `macos-15-intel`, until August 2027.
  No GPU has failed a frame in a test: an object stands in for the encoder of the copies, and loses them; in the desktop host's tests, one stands in for the frame's commands, and says that they failed.
  That host hears of such a frame at its next turn, mostly the display's next refresh: where the GPU fails it later, a window that came to rest shows what the GPU left until its next event. A block of Metal's (`addCompletedHandler:`) would wake it, by the crate named in the next item.
  uwui's desktop host draws its windows on macOS with it; its checks by hand, on a Mac with two GPUs and one with a GPU outside it, wait for such a machine.
- **uwui's desktop host is not told that a GPU outside the Mac is about to go** ([ADR-0400](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0400-the-gpu-reached-directly-uwui-then-the-engine-leave-wgpu.md)).
  Metal tells it through a block that the program gives it as it lists the GPUs (`MTLCopyAllDevicesWithObserver`): the crate of blocks, `block2`, which ctrlc brings already, would become a dependency of the host's own.
  The host learns that the GPU is gone from the first frame that fails there, or the first image that the window's layer does not give, and draws the next one on another: the frame between shows late, and a window at rest keeps its last image. No machine has shown it. By default the host draws on such a GPU only where it is the last one; with `UWUI_POWER_PREFERENCE=high`, also where it drives the main display, or where the Mac's own are all integrated.
  Followed by [the plan](PLAN.md#beside-it).
- **CI turns off one check of Metal's validation of shaders, how textures are used** (`MTL_SHADER_VALIDATION_TEXTURE_USAGE`, `.github/workflows/ci.yml`): in a virtual Mac on macOS 26, it finds fault with every texture that a shader reads, a right program's included (seen on macOS 26.7.3, not on macOS 15), until Apple mends it.
  On the Mac with Intel's processor, that validation is off whole: its virtual GPU gives no argument encoder, with which the validation begins each pass, and the program stops there without a word (macOS 15.7.9).
  The crate's shader is the same on every Mac, and validated on the two others.
- **A window that goes to full screen on macOS showed white once** (`the_program_fills_the_display_with_its_window_zooms_and_minimizes_it`, `crates/uwui-desktop/tests/macos.rs`).
  On GitHub's macOS 26, a capture begun 505 ms after the change found a white point 4 pixels from the display's right edge, as the host still drew with wgpu there. Not diagnosed.
  A guess: AppKit gives the window its last size while it says that the window is hidden, for which the host draws nothing until the change ends, half a second later. Watched on a loaded Mac, it did so in 5 changes of 104, each a return asked as the window had just filled the display: in each, AppKit then said that the window showed, for some 15 ms, in which the host now draws. The change that showed white was a first way to full screen.
  The test now says each white point, and CI publishes what it captured when it fails.
  Followed here since the move.
- **Two windows of uwui's on macOS drew too few frames once** (`each_window_opens_below_and_right_of_the_one_in_use_and_goes_alone`, `crates/uwui-desktop/tests/macos.rs`).
  On GitHub's machine, on 2026-12-28, 74 frames in the one second watched, where four other runs drew 117 to 128; one window alone kept its 61. The same code had passed twenty minutes before.
  Not explained: a pause of the machine during that second, or a window that waited. If it comes back: the time of each frame of each window, printed when the test fails, tells which.
- **uwui's desktop host woke once on Windows while it should rest** (`the_application_draws_again_after_its_device_and_its_surface_are_lost`, `crates/uwui-desktop/tests/windows.rs`).
  On GitHub's machine, on 2026-12-28, the main thread ran for 2.6 million cycles, about a millisecond, in the 10 s watched after the start, and drew nothing; the five other runs read, the same code among them, rested.
  It came back the same day, in the third run of this repository's CI, after `the_application_draws_while_the_person_resizes_its_window_down_to_its_smallest`: 2.2 million cycles of the main thread, nothing drawn.
  Twice more on 2026-12-29. The test now tells the messages that the windows took meanwhile, and they name the cause: `WM_NCHITTEST`, `WM_SETCURSOR` and `WM_MOUSEMOVE`, twice in the 10 s, for a mouse that nobody moved.
  Windows makes them itself, as when windows elsewhere come or go; the program can neither refuse them nor sleep through them, and it draws nothing for them.
  The test still fails on them. To do, a decision of the owner's: to watch again there, a few times at most, as where the system's pool lets its idle threads go ([when the host draws](rules/frames.md#at-rest)).
- **No blank window is free of uwui** since `uwui-blank-winit` left with wgpu ([ADR-0406](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0406-wgpu-out-of-uwui-the-engine-keeps-the-half-that-draws-uwui-with-it.md)).
  uwui's lead is judged on what each program costs above a window that only clears and presents ([ADR-0213](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0213-uwuis-reach-its-lead-its-themes-and-agents.md)); `uwui-desktop`'s example `blank` holds uwui's device and renderer, whose cost would not count.
  To write, by the system's own calls, before uwui's programs are next measured beside their rivals.
- **The interface's budget is not measured where the device gives no timestamps** ([ADR-0245](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0245-the-interfaces-gpu-budget-counts-what-it-adds-to-the-frame.md)).
  ADR-0245 takes the difference there on the wall time of a loop that the GPU bounds; SlimeEngine's benchmarks `render.canvas` and `ui.draw.menu`, which judge it, give what the interface adds only from timestamps, and on OpenGL ES nothing but its passes' count.
  Their frames with and without the interface alternate in blocks of three, the times of a block's second frame kept, rather than frame by frame as ADR-0245 writes: a frame's times come back at the next frame, so that a block reports a frame of its own kind.
  Followed at the web's trial, which measures on devices without timestamps ([`stage-6d.md`](https://github.com/Slime-Corp/SlimeEngine/blob/21a3c678541b01d74cd614354d939970b984b0a2/docs/stage-6d.md#stage-6d--uwui-leaves-the-engine)).
- **The interface's images are textures that the program gives** for the keys of its display list ([ADR-0139](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0139-text-drawn-and-the-display-list.md)).
  SlimeEngine's cooked images, which its asset cache holds, come with their first user, [M6c.7](https://github.com/Slime-Corp/SlimeEngine/blob/75ac7667f1082859fe998850ee66ac4ac7f4e71a/docs/plan/m6c.7.md)'s asset browser.
  A draw that asks for more glyphs than the atlas's budget holds leaves some out; a glyph larger than a page is never drawn.
  A draw that meets glyphs no draw has asked for rasterizes them on the thread that draws: a few milliseconds for a menu's first draw ([`measurements.md`](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/measurements.md), M6b.3b).
  uwui's desktop host takes none from a program: it gives `uwui-render` none, and its `App` has no way to give one.
  When it takes them, a program gives each with its source, a file or its encoded bytes, which the host decodes and makes again after a lost device, the program told nothing ([ADR-0305](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0305-uwuis-desktop-host-makes-its-device-and-surface-again-a-programs-images-made-again-from-their-source.md)).
  Followed at [Stage 4](ROADMAP.md#stage-4-pluto-on-the-desktop).
- **The interface's text has one style per text** ([ADR-0136](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0136-the-interfaces-text.md)): spans of several styles in one text come with their first user.
  An italic or a weight that a family lacks is drawn with its closest face, its slant or boldness not made up.
  A face whose colors are only of `COLR`'s second version, as some emoji fonts of systems, draws no color: swash draws the first version alone.
  A word wider than its box, on a line before the last one shown, overflows the box rather than being cut.
  The cache's memory is an estimate fitted once to a measurement, of texts not cut.
  Fonts registered are never let go.
  Followed at [Stage 4](ROADMAP.md#stage-4-pluto-on-the-desktop), whose texts have several styles.
- **The system's list of fonts is read on the caller's thread, as a program starts** (`Fonts::with_system_fonts`, [ADR-0133](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0133-font-files-under-the-open-font-license.md)).
  fontconfig's list took some 55 to 75 ms on a Ryzen 7 5800X, measured once in a release build; the first text in a writing system found that way, some 4 ms more.
  Reading the list in the background, or at the first character that no font registered has, would take it off the start.
  Followed at [Stage 5](ROADMAP.md#stage-5-pluto-on-android-phones), with its fonts.
- **uwui's budgets are checked by hand, or not measured yet** ([ADR-0175](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0175-the-quality-bar.md)).
  CI keeps the benchmarks' counters ([ADR-0186](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0186-counters-and-ratios-in-ci.md)), on Linux only; every time is measured by hand.
  Starts and input to present are measured on the owner's machine only, their times absolute, in a headless compositor: a person's path through the desktop's compositor and display is not measured ([ADR-0189](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0189-first-measures-of-time.md)).
  Cold starts need root: a person measures them ([ADR-0192](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0192-the-budget-of-a-cold-start.md)).
  Memory, video memory and power are measured on the owner's machine alone, by hand, the GPU's power by amdgpu's sensor; no other tier's machine, nor another GPU's driver, is measured ([ADR-0193](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0193-first-measures-of-resources.md)).
  A frame of the interface standing still allocates, which `benches/counters.txt` counts without a budget, with its bytes.
  The benchmarks' allocator does not run under Miri ([ADR-0186](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0186-counters-and-ratios-in-ci.md)): no job of CI runs Miri.
  SlimeEngine's debt holds the budgets of its editor and of its games.
- **The lock file holds `blocking` at 1.6.2** ([ADR-0185](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0185-rest-checked-in-ci.md)).
  1.7.0, the latest release, keeps an idle thread of its pool waking forever, which would wake a program at rest through AccessKit's adapter on Linux.
  `deny.toml` bans 1.7.0 and later.
  SlimeEngine's holds it there too. It goes once a release of `blocking` ends its idle threads again.
- **The interface's tree** ([ADR-0140](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0140-the-tree-of-elements.md)).
  A frame walks every element of its roots, to find what to draw again and to gather the display list, even when nothing changed.
  A modal root open in which nothing can take the focus is searched for it at each frame, which `Visits::focus` counts.
  A list shows the rows of a new range one frame late, when it first shows or when it scrolls after its builder ran.
  A text in a root laid out from right to left keeps its own direction: a Latin paragraph starts at its box's left.
  No element is placed out of its parent's flow but in a layer of its own ([ADR-0150](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0150-layers.md)).
  The marks of what changed hold an element's style, layout, paint and meaning ([ADR-0146](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0146-screen-readers.md)).
  Followed at [1.26](plan/1.26-visit-what-changed.md), then [1.27](plan/1.27-fades-and-scroll-apart.md) and [1.28](plan/1.28-items-kept.md).
- **A hover that names another font of icons may still change its element's box,** where the person chose another size of text (`crates/uwui/src/tree/cascade.rs`).
  A text in the font of the icons keeps its size, another grows. To refuse it at its line, as what else lays out, changes a verdict recorded of the reader of sheets, which the owner alone decides.
- **A change of one part's style has its widget measured again** (`crates/uwui/src/behaviour/reads.rs`), for the same size: its parts are compared whole. Some microseconds as the pointer enters a row; to be cut if a list shows it.
- **Input and focus** ([ADR-0142](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0142-input-and-focus.md)).
  Only buttons, fields and widgets hold the focus; only buttons and widgets are pressed; boxes that scroll and lists scroll with the wheel.
  A press on what the interface draws is taken whether or not it does anything, from what its last frame drew: a game's interface that lets presses through draws nothing where they fall, and the wheel with it.
  The shadow that a box casts takes presses over the box, not over the blur that spreads past it.
  A root is modal from when it is added.
  The interface's actions reach no command of a program's but through the program.
  The hover follows what a layout moved under a still pointer a frame late; the focus leaves an element disabled or hidden at the next frame.
  A layout of another script than the Latin one matches a chord of a letter by the key's place, and a chord of a digit or a sign by its meaning alone.
- **A button's press carries no modifiers, and what is dragged is not shown** ([ADR-0167](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0167-the-hierarchy.md), [ADR-0168](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0168-rearranging-the-hierarchy.md)).
  A press of a row reads Ctrl and Shift as the frame finds them held (`Ui::held_modifiers`), not as the press found them.
  A drag shows where it drops, not what it carries, and does not scroll the list as it nears its edges; the wheel does meanwhile.
  Found on SlimeEngine's hierarchy, whose debt holds the rest.
  A field or a widget in a root of the person's, removed while it holds a value not committed, tells it to the program and not to the host: the root is no longer known as theirs by then. Read for the field.
  What an agent has the program check by `Ui::set_state`, or has a widget write in `laid_out`, does not count as the agent's in what that [widget](rules/behaviour.md) tells at its end: it is told as the program's, or as the person's
  where they had begun a value. Nor does a value that an agent has the program describe, once the person uses the widget and leaves it as it is.
  A slider that the person holds while an agent moves its root to another window commits as the agent's, or, guarded, commits nothing. Followed at [1.21](plan/1.21-simple-controls.md).
  A draggable button that is disabled, or that a dialog covers, while it is pressed can still be dragged; a [widget](rules/behaviour.md) cannot. Read in the code, not tried. Followed at [1.21](plan/1.21-simple-controls.md).
- **What signals do not reach yet** ([`state.md`](rules/state.md)).
  An element's own style takes no closure for one of its values: a class that a closure turns on does it, by the look. A choice's options and an element's shortcuts take none either: a child made again gives them.
  An element is disabled by an effect that calls `Ui::set_state`.
  The entries of a `SignalList` that went run nothing again, unlike a signal that went: what stays and read one alone keeps its last value.
  A memo handed out by a signal may be worked out once more before what made it runs again and takes it back: where an effect made it, or where a closure of an element reads it.
  An effect that has viewed nothing in a slot yet is not waited for: what a button viewed there runs once more before an effect that only empties the slot, so its labels read what may be gone without `expect`.
  A slot that many effects have viewed, one for each row of a list, is waited for one effect at a time: 80 ms for 800 rows, in a build not optimised. One effect for the slot has no such cost.
  An action that a handler does may come, in the program's queue, before one whose handler went at the same time.
  A program that catches a panic of its own closure and goes on with the same `Ui`, rather than [let it go](rules/crashes.md#an-interface-that-panicked), may keep what that closure had made, and the readers that wait for a memo that writes what it reads.
  A program asks its windows of its host in its step: a handler that wants one closed leaves it in a signal that the step reads, as the example `application` does.
  Opening a screen of 40 rows takes 13,310 allocations, 82 for each element, 6 for each closure or handler: most are the own styles' and the texts', whatever gives the values ([`benches/counters.txt`](../benches/counters.txt)).
- **Text edited** ([ADR-0145](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0145-text-edited.md)).
  A double or triple click selects no word or line, and the caret does not blink.
  A field of one line leaves the up and down arrows to the focus, and shows no bar of its own as its text scrolls.
  It lays its text out one caret's width within its content box, so that the caret shows at either end.
  It does not scroll up and down: a text taller than its box is cut above and below.
  Escape in a field leaves the focus, which commits what the user typed rather than giving back what it held.
  A paragraph in one piece is laid out whole at each letter: 22 ms for one of 100,000 characters, where the same text in lines takes 0.13. Each of a text's paragraphs costs each edit some 14 ns: 1.4 ms for 100,000 lines.
  A paste that fills a window of 3840 × 2160 at scale 1 with letters of 14 pixels, some 60,000, holds one frame for 4.8 ms, past the high tier's budget of 4.17.
  While a screen reader runs, a long text pasted in an area is laid out whole for it: a frame of 50 to 80 ms for 100,000 characters in the example `application`, where it takes 5 without one, from the key to the picture. A letter typed then costs its paragraph alone.
  An area of text does not scroll with the wheel, nor shows a bar: its caret alone brings the rest of a long text into sight.
  A field undoes up to 100 edits, each a whole copy of its text, and forgets them when the program gives it another text.
  A field has no length that it holds at most, so that a huge text pasted is taken whole, the owner's choice ([ADR-0255](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0255-the-clipboard-through-the-outputs-and-the-hosts-questions.md)). A paste of 4 MB takes 31 ms and 15 MB, and each letter typed then 4 MB more, by the copy that undoes it.
  A field that the program builds empty, as it did before the person typed, keeps what they typed, and nothing says so: the program empties it by `Ui::set_value`, or, where a closure gives the field its text, by the signal's `update`, which tells even an equal value. The task `tag_field` of [the bench of agents](../benches/agents/README.md) holds it, and three runs of DeepSeek's six fell into it.
  Followed at [1.16](plan/1.16-field-rules.md): undo by edits, and a maximum length that the program sets, counted in graphemes, the cut told to the person.
  A field of numbers has no bounds.
  A field of numbers without a prefix is dragged only while it does not hold the focus.
  An edit that leaves the caret inside a joined emoji, between two of its parts, is told to input methods there until the next key moves it to the emoji's edge.
  The input method's window is placed beside the caret as the last frame drew it.
  A key that an input method passes on while it composes edits nothing and runs no shortcut, since [ADR-0145](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0145-text-edited.md): Ctrl+S then does nothing.
  A text that the program gives while an input method composes, which the field reads without the composition, is left aside: a field clears itself once the composition ends.
  The clipboard holds text alone.
  A cut deletes what it wrote whether or not the host has a clipboard: uwui does not know; the undo gives it back.
  A paste of the platform's, with no field that holds the focus, is not given to the program: the web's and macOS's hosts, which give it, read it ([ADR-0255](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0255-the-clipboard-through-the-outputs-and-the-hosts-questions.md)).
  An agent sets a field's value whole, and does not type in it key by key.
  SlimeEngine's debt holds what its own host, on winit, does otherwise with input methods and the clipboard.
- **Widgets** ([ADR-0148](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0148-widgets.md)).
  A check box has no third state, mixed; [M6c.5f](https://github.com/Slime-Corp/SlimeEngine/blob/75ac7667f1082859fe998850ee66ac4ac7f4e71a/docs/plan/m6c.5f.md) gives it one.
  A slider lies across alone, and shows neither ticks nor its value.
  Tabs have no button that closes them, are not dragged, nor scrolled when the bar is too narrow for them; [M6c.8](https://github.com/Slime-Corp/SlimeEngine/blob/75ac7667f1082859fe998850ee66ac4ac7f4e71a/docs/plan/m6c.8.md) drags them and gives them one; the dock's panels close by the program ([ADR-0174](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0174-layouts-kept-floating-panels-and-closed-panels.md)).
  Two panels are two, of no least size, and a third child is folded; [M6c.8](https://github.com/Slime-Corp/SlimeEngine/blob/75ac7667f1082859fe998850ee66ac4ac7f4e71a/docs/plan/m6c.8.md) gives panels a least size.
  Scroll bars show over the content as long as it does not fit, and have no arrows.
  Whether a section is open, which tab is chosen and where a handle stands are the interface's alone: they tell the program nothing, and an element that a builder removes forgets them.
  A box or a button that toggles, which a person turns and the program does not, stays turned: built again with the value that the program gave before, it keeps the person's, and nothing says so. The program puts
  it back by `Ui::set_state`. Two tasks of [the bench of agents](../benches/agents/README.md) hold it, `full_order` and `sort_songs`.
  A test's `press` on an open section falls in its middle, on what it holds, and does not fold it, in silence: the keyboard folds it.
  Followed at [1.21](plan/1.21-simple-controls.md) and [1.22](plan/1.22-tabs-and-splits.md).
- **The look's foundations** ([ADR-0149](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0149-the-looks-foundations.md)).
  The color functions are four, and work on whole colors, not on their lightness, chroma or hue alone.
  Transitions move colors, opacity and a section's height, not sizes, places nor what a layout gives.
  They go on only while the host gives the interface its frames' times (`Ui::set_frame_shown`); a section that opens is laid out twice in the frame that starts it.
  An opacity multiplies each primitive's alpha, rather than drawing the element apart and blending it whole: overlapping parts of a translucent element show through each other, until groups are drawn apart ([ADR-0171](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0171-effects-of-the-interface.md)), at [Stage 2](ROADMAP.md#stage-2-a-games-interface).
  A shadow is not placed on whole pixels.
- **No test here looks for a text cut at 200 %** ([ADR-0237](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0237-the-users-text-size-and-less-motion-density-and-contrast-by-names.md)).
  SlimeEngine's test of its `widgets` example finds none: it reads labels, buttons, toggles, segments, tabs without a count and check boxes, not a field's text, a menu item's, a section's or a floating panel's title, a tab's count nor a list to choose from: menus, the palette of commands and the colour picker are not checked.
  Followed at [1.30](plan/1.30-uwuis-look.md), where CI looks for a text cut at 200 %. SlimeEngine's debt holds its own look and its editor.
- **A motion asks for every frame while it moves, and an event's source is not kept** ([ADR-0227](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0227-the-time-that-motion-reads.md), [ADR-0251](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0251-the-engines-host-clock-and-its-times.md)).
  An event carries its time ([ADR-0253](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0253-input-as-the-hosts-events-each-targets-outputs-m6d5c-cut-in-three.md)), of which uwui keeps the time, not its source.
  No host gives a root a clock of its own: no game's root runs on uwui yet.
  The caps of motion are built by [Stage 4](ROADMAP.md#stage-4-pluto-on-the-desktop). On macOS, the keyboard's times and the system's notice that it resumed, with the time suspended, come at [M6d.7d3](plan/m6d.7d3.md) ([ADR-0270](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0270-uwuis-desktop-host-on-a-windowing-layer-of-its-own-cut-by-platform-m6d7-cut-in-six.md)).
  The layer of games' interfaces, SlimeEngine's, feeds a game's clock to its roots ([`uwui-needs.md`](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/uwui-needs.md#slimeengines-own)). Its debt holds the times that its host, on winit, cannot give.
- **Of the window's lifecycle, uwui hears the focus and a resume alone** ([ADR-0264](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0264-the-lifecycle-before-each-targets-size-a-lost-surface-made-again-within-a-budget-m6d5e-cut-in-two.md), [ADR-0315](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0315-a-resume-told-by-the-kernels-own-notice-and-given-to-the-program-as-an-action.md)).
  No host gives it a suspend or low memory; uwui's desktop host gives a resume through `Ui::resumed` since M6d.7b3.
  A target lost or made again is not given: nothing in uwui reads them yet. A target removed is, by `Ui::remove_target`, from uwui's desktop host since M6d.7e1a.
  Whether a target is covered is not given: nothing in uwui draws it otherwise.
  The focus's loss ends a drag and Alt alone; a press of a button held as the focus left still presses it at the release that the platform makes.
  Followed by a host on a phone.
- **A modal root reaches its own target alone** ([ADR-0253](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0253-input-as-the-hosts-events-each-targets-outputs-m6d5c-cut-in-three.md), [ADR-0256](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0256-each-root-on-its-target-each-target-its-input-the-active-target-m6d5c3-cut-in-two.md), [ADR-0258](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0258-each-target-its-frame-and-its-time-a-change-asks-for-its-targets-frame.md)).
  A modal root blocks its own target alone: a dialog in a window of its own, or panels torn off into windows, would need one that blocks a parent window or every window, which nothing reads yet.
  A target's record of its frames, its time and whether it holds a change, is kept until the target is removed (`Ui::remove_target`), which forgets it, its number refused from then on ([ADR-0324](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0324-several-windows-the-run-ends-with-the-last-a-signal-asked-once-targets-removed-m6d7e-cut-in-three.md)).
  The active target is the one of the last key, button or system's focus given; a write of the program's own, without a person's gesture, goes to that window.
  A host that gives every move pays a hit test for each.
  The cost of a move on a slow processor is not measured: [no such machine](#decisions-left-open) is at hand.
  The moves between two frames, the wheel's phase, a field's purpose but a secret's, the pointer's entering and whether the cursor shows are not built: no code reads them.
  The kinds of a point came at M6d.7e2a ([ADR-0326](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0326-uwuis-bar-in-a-frame-of-its-own-the-kinds-of-a-point-m6d7e2-cut-in-three.md)).
  A question over a field of 4,000 bytes whose long word follows text of two directions costs about 0.2 ms, ten times as much as over one direction, the character at a point included; the cause, found neither in uwui nor yet in parley, is not known ([`measurements.md`](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/measurements.md#m6d5c2-the-clipboard-and-the-hosts-questions)).
  Followed by a layer's own target with its reader; the pen, inertial scrolling and the hosts of Android and the web, which read the rest.
  SlimeEngine's debt holds the moves of a frame that its host gives as one.
  Followed at [1.19](plan/1.19-layers.md).
- **Starting many transitions at once looks each one up in the list of those under way** ([ADR-0232](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0232-transitions-read-the-derives-colours-and-share-what-they-show.md)).
  `Ui`'s styling and a section's reveal search the list of transitions under way before adding an element to it: a change of look that starts a transition on each of the 12,487 elements of SlimeEngine's editor makes about 78 million comparisons, inside the frame of the change that `ui.tree.look` times.
  That loop is 16 % of the instructions of the whole bench. It was 14 % before 1.12, whose build gives it one instruction more at each turn, and that frame some 5 % more time, where no code of it changed.
  A mark on the element that it is in the list would end it.
  Followed at [1.26](plan/1.26-visit-what-changed.md), which takes away the walks over the whole tree.
- **A color of an infinite number, which code alone can give, turns black during a transition,** where the canvas shows the infinite as the brightest: `between`, in `crates/uwui/src/tree/motion.rs`.
  Found by the review of the encoded transitions; nobody gives such a color today.
- **A window minimized under Mutter draws a few frames, some 3 s later:** its `xdg_toplevel` configure of one state then, `suspended` by its time, is an event of the window like another, which has it draw, and Mutter answers that image with the signals that it held.
  uwui does not read that state, which says that nothing of the window shows. Seen on 2026-12-31, Mutter 51.1.
- **SlimeEngine's host asks for a frame at each wake** ([ADR-0251](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0251-the-engines-host-clock-and-its-times.md)).
  uwui's own host runs the interface's tasks without a frame; the engine's gives neither its clock (`Ui::set_clock`) nor the time of day, and does not wait for `Ui::next_wake`: a timer there ends at the next frame.
  Mended in the engine's repository, with its move onto uwui.
- **A live value keeps its last number or the highest, not a short history,** which the drawing of a sound needs, and `Element::progress` alone shows one.
  A program may write the [behaviour](rules/behaviour.md) that draws one, and keeps its history itself: `Values::give` reads a live value as the element is drawn, its last number alone.
- **A root's clock that slows ends a task's timer a little late** where its host gives that clock at each frame, for frames that show later: 35 ms at most as it slows to a tenth,
  each shown 33 ms ahead, and never early (`a_clock_that_slows_ends_a_timer_35_ms_late_at_most`). Each clock given is counted back from its frame, not along those still to show.
  To take up with the first game's root on uwui: keep the clocks of the frames to come.
- **No host listens for a change of the system's clock or zone:** a clock on screen mends itself at its next tick, a minute late at most ([the rule](rules/clock.md#not-built-yet)).
- **A channel of another library, read in a task, knows nothing of the task's share of a frame:** one always ready holds the interface until it is empty. uwui's own stop; [the rule](rules/tasks.md#not-built-yet).
- **Layers** ([ADR-0150](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0150-layers.md)).
  A menu's separators are boxes of the class `separator` that the look styles, not a kind of their own.
  A menu has no letters that jump to an item.
  A menu has no way to cross its siblings towards an open submenu: resting on another item on the way closes it.
  A list to choose from does not scroll its options: a list taller than the window is cut.
  Tab within an open list moves among its options rather than closing it.
  A tooltip shows for the keys' focus alone, not the program's, and is not placed beside the pointer.
  A floating panel has a least size of its own; the dock's floating panels dock again by the program's "Move to" ([ADR-0174](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0174-layouts-kept-floating-panels-and-closed-panels.md)), not by a drag, which [M6c.8](https://github.com/Slime-Corp/SlimeEngine/blob/75ac7667f1082859fe998850ee66ac4ac7f4e71a/docs/plan/m6c.8.md) adds.
  A floating panel does not keep its place against a window that shrinks: it is placed within the window, but keeps what the user left.
  The bar of menus takes Alt let go alone whenever an interface holds one: a game whose interface holds a bar loses Alt as a key of its own.
- **Rich fields** ([ADR-0151](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0151-rich-widgets.md)).
  A press on a focused field's prefix that does not drag places its caret at its start.
  A field's prefix and its unit's symbol are drawn whatever their width, cut by nothing.
  A bar of progress without a share that less motion stills stays still until it is drawn again.
  The look's fallbacks for a magnifier and a cross, without a font of icons, are one disc.
  Units are of three families, lengths, angles and times, not masses, speeds or colors.
  The box of a section's header is placed by the interface after taffy lays it out, which placed it from the wrong box.
  A content box takes its padding from the left whatever the root's direction: an asymmetric padding is mirrored wrongly from right to left, which the fields' marks allow for.
- **What the palette, the sheet of shortcuts and the notifications tell and find** ([ADR-0151](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0151-rich-widgets.md)).
  The palette finds commands by letters in order, without forgiving a letter typed wrong.
  The sheet of shortcuts takes no focus: a screen reader says nothing as it opens.
  A notification's mark that closes it is named `close` in English.
  A check hears the notifications of uwui's desktop host as a screen reader does on Linux alone.
  The stack of notifications turns from its corner as a layer at a point does, which holds for a stack wider and taller than its margin, as every notification is.
- **What a dock keeps of its floating panels, and shows without a panel** ([ADR-0174](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0174-layouts-kept-floating-panels-and-closed-panels.md)).
  A floating panel holds one panel.
  Whether a floating panel is folded to its bar, and which one stands above the others once the pointer raised one, are not kept.
  With every panel closed or floating, the regions show nothing, and nothing says how one opens.
  SlimeEngine's debt holds how its editor keeps the layout's file.
- **Regions of tabs** ([ADR-0172](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0172-regions-of-tabs.md)).
  Tabs are neither dragged nor reordered, which [M6c.8](https://github.com/Slime-Corp/SlimeEngine/blob/75ac7667f1082859fe998850ee66ac4ac7f4e71a/docs/plan/m6c.8.md) does.
  What a panel shows is built anew, its scroll at its top, when its tab is chosen again after another's.
  It is built anew too when a move changes the key of its stack or of a split around it, which the stack's first panel gives.
  So a move may build again panels that it did not move, the surfaces of SlimeEngine's viewport among them, whose gestures end.
  F6 gives the focus to a stack's first tab, not to the element that last held it there.
  From an element outside every stack, a splitter among them, F6 goes to the first stack.
  Two presses of an arrow on a splitter before the dock is built again move it once.
  A window smaller than its regions' least sizes cuts them off.
  `uwui` splits a box two ways: two panels and their handle, the share the interface's; and splitters, the shares the program's; the first is to be built on the second.
  Followed at [1.22](plan/1.22-tabs-and-splits.md) and [1.23](plan/1.23-docks-and-the-bar.md).
- **A label cannot be cut to one line** ([ADR-0163](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0163-placing-prefabs-and-the-history-panel.md)): a long name wraps.
  A list that builds only the rows in view, whose rows have one height, waits for it: SlimeEngine's history panel builds them all.
  The text itself can be, with an ellipsis (`TextBounds::line`): no style asks for it, and the owner decides the property that will. Followed at [1.17](plan/1.17-one-list.md), whose rows need it.
- **What agents see** ([ADR-0143](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0143-what-agents-see-of-the-interface.md)).
  A tool reads an interface from its last frame; a list of its elements walks the tree by pages, each within its share of a frame ([ADR-0260](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0260-a-long-list-read-by-pages-a-cursor-bound-to-its-maker-pages-bounded-by-time-m6d9a1b3b-cut-in-two.md)).
  A list's rows named by number keep their ids while their content shifts: a list read by pages while rows come and go may skip or double one, as the hierarchy of SlimeEngine's editor; so may siblings that change their order between pages, one moved to another parent, and the element where a page ended removed with the sibling that followed it ([ADR-0263](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0263-the-cursor-of-elements-anchored-on-its-next-sibling-what-a-list-may-skip-the-slots-read.md)).
  A path holds while the roots below its own stay.
  A key's name that holds `/`, or that `#` and digits make, cannot be read back from a path.
  A row of a list is found by its number; the names of its texts are not gathered into its own, unless its builder names it, as that hierarchy names its items.
  Followed at [1.17](plan/1.17-one-list.md), whose lists key their rows by what they show, and whose paths read back every key.
- **Screen readers** ([ADR-0146](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0146-screen-readers.md), [ADR-0397](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0397-screen-readers-in-uwuis-desktop-host-accesskits-adapters-in-the-layer-always-there.md)).
  No check of CI runs a screen reader itself.
  CI reads and uses the `application` example through AT-SPI on Linux ([ADR-0147](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0147-the-screen-readers-check-in-ci.md)) and through Windows' UI Automation.
  The owner checks Orca and Narrator by hand, on that example, and on SlimeEngine's own windows.
  A label's text gives no runs: a screen reader reads it whole.
  A field of numbers takes no increment or decrement, and no check reads its value through AT-SPI here: SlimeEngine's does, on its `interface` example.
  The hover and the press are given to agents, not to screen readers, which AccessKit does not ask.
  A target resized marks all that its roots hold; a modal root opened or closed makes its target's next changes whole.
  A screen reader may act on an element that changed since the person heard it, a row of a list reused for another item: no platform that AccessKit adapts tells which tree a request was asked on, so no number guards it ([ADR-0261](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0261-each-reader-of-meaning-its-changes-each-target-its-tree-no-number-on-a-screen-readers-action-m6d5d-cut-in-two.md)); a node's number, never given again, and the actions an element takes now are the guard.
  Each target's tree is a tree of its own, not a subtree grafted into the window's: a target drawn as a region of another's image, a texture in a game, is not read there.
  Each element's meaning is made again from the tree when marked, the boxes that only lay others out below it walked, and a field's runs laid out from its text, as it draws it.
  On Windows, which never says that no client reads any more, a window whose tree was asked for once is given an update after each frame until it closes.
  A text that its builder names gives screen readers its name, not its words.
  A caret at the end of a line that breaks within the text is placed at the start of the next, its side lost.
  Screen readers scroll by an item or by what shows, not to an offset.
  A host that gives `uwui-accesskit` another interface leaves the window's reader in the one it left, which keeps it until it goes, of 64 at most ([ADR-0262](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0262-uwui-accesskits-api-one-tree-per-window-the-hosts-node-made-when-needed.md)).
  `deny.toml` ignores three advisories of unmaintained crates that the adapter on Linux brings through zbus 5, zvariant, zbus_names and zvariant_derive, which zbus 6 holds: they go once AccessKit's adapter moves to zbus 6.
  Of AccessKit's adapters, in uwui's desktop host, each to be looked at again at AccessKit's next release:
  AT-SPI turned off then on within a few milliseconds is seen as one change: the program comes back on the bus without its windows, until it is turned off again.
  AT-SPI hears neither that a section opens or folds nor what a list to choose from holds ([its issue 824](https://github.com/AccessKit/accesskit/issues/824)); on Linux, a program is named after its executable's file; one object stays on the bus for each window closed while it is read.
  AT-SPI cuts a window's box to whole pixels rather than rounding it: at a fractional scale on Wayland, one a pixel too narrow or too short may be told, as 199 for 200 at 1.3 (calculated, not seen). It would be rounded in the readers' own pixels.
  Its queue to AT-SPI has no bound; its thread ends with the bus, and nothing is read again until the program restarts; the text of a field is compared whole at each change.
  Where Windows refuses an event, AccessKit panics ([912](https://github.com/AccessKit/accesskit/issues/912), corrected since, for its next release): uwui's bridge catches it, and the change is not announced, the panic's backtrace captured each time at a cost not measured.
  A client of UI Automation that asks an element's box as its window is destroyed can end the program.
  Once a window was read there, a worker of Windows' own thread pool runs for some 30 µs now and then, though the program rests: the test lets it.
  On uwui's desktop host, the end of a motion longer than some 200 ms, in a hidden window, is told at the next ask; while a window's surface is given up, what changes waits.
  A press that a screen reader makes within the first half second of a guarded element, the agents' question or mark, is left out without a word, as a person's click is, though the mark's buttons are told enabled.
  The agents' question and mark are read by a check on Windows alone; no test holds that a reader's answer is taken before what an agent asks at the same turn.
  macOS' bridge serves no screen reader yet: VoiceOver comes with [M6d.7d3](plan/m6d.7d3.md), after the 1.0.
  Followed at AccessKit's next release for the above; a target's tree grafted into another's, with its first reader, a target drawn in another's image.
- **uwui's reader of KDL** ([ADR-0241](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0241-every-document-of-uwui-in-kdl-read-by-its-own-reader.md)).
  Random inputs test it in `cargo test`, from a seed; no fuzzer guided by coverage runs on it: `cargo-fuzz` needs a nightly compiler, and `bolero` cannot join the workspace; followed [beside Pluto](ROADMAP.md#beside-pluto-what-stage-1-left), in its CI.
  `Document::normal_form` converts a number in binary, octal or hexadecimal in time quadratic in its length, and its output grows with the square of a node's depth (its rustdoc has the figures): a program that writes a document from outside in its normal form may hang for hours on one number; the documents that uwui writes, from typed values, hold neither.
  In a multi-line string, an unknown escape is named before a line indented wrongly above it: its indentation is known only at its end.
- **uwui's package for the web exceeds its budget before it reads a document** ([ADR-0181](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0181-uwuis-scope.md), [ADR-0241](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0241-every-document-of-uwui-in-kdl-read-by-its-own-reader.md)).
  A probe that lays out and draws a label and a button, built for `wasm32-unknown-unknown` in release, its size optimised, weighs 2.35 MB compressed by brotli, against the provisional budget of 1 MB ([measurements](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/measurements.md#m6d3b2-style-sheets-in-kdl)).
  1.93 MB of it are the dictionaries of words of Chinese and Japanese, Burmese, Khmer, Lao and Thai that `parley`'s feature `complex-scripts` brings; without them, the core weighs 0.42 MB.
  The owner kept it as debt on 2026-11-11: followed at the milestone of fonts given as bytes ([Stage 5](ROADMAP.md#stage-5-pluto-on-android-phones)), which loads the dictionaries when a text first needs them, as fonts, the budget leaving them out by an amendment of ADR-0181 then; the web's trial ([Stage 5b](ROADMAP.md#stage-5b-pluto-on-the-web)) confirms or corrects the budget.
- **Shortcuts on macOS are written in part by Apple's rules, and checked by no machine** ([ADR-0241](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0241-every-document-of-uwui-in-kdl-read-by-its-own-reader.md)).
  A chord's modifiers, and Escape, Tab, Delete, Return and the arrows, show as Apple's symbols; Apple's pages give none for Forward Delete, Page Up and Down, Home, End, Space and the function keys, which show by their names, `⌘PageUp`.
  A text field reads macOS's keys of ⌘ and Option, not those of Control, as Control and A to a line's start.
  CI's Mac runs their tests, which press no key of a window; followed by the owner's check on macOS ([`checks-by-hand.md`](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/checks-by-hand.md)).
- **A build for the web holds the paths of the machine that built it.**
  The probe's module, that of the item on the package's budget, holds some 160 absolute paths, of `cargo`'s registry under the home folder and of the repository, where a panic's place is written: a package for the web built on a person's machine would publish their user name.
  The `shipping` profile's `trim-paths` now takes them out of what it builds; the probe's module, built with `release`, was not built again with it: checked at [Stage 5b](ROADMAP.md#stage-5b-pluto-on-the-web), before a package is published: the maker's own path would go out with it.
- **Style sheets and themes** ([ADR-0141](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0141-style-sheets-and-themes.md), [ADR-0229](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0229-styles-typed-as-declarations.md), [ADR-0231](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0231-an-elements-own-style-written-in-code.md)).
  A token has no kind of text, though a theme gives texts in a group of their own and a sheet's field of text names them: code gets no token of text until something reads one ([ADR-0241](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0241-every-document-of-uwui-in-kdl-read-by-its-own-reader.md)).
  A token names a colour, a length, a duration or a number alone: no shadow, easing nor font, and a shadow written in code stays under high contrast; followed at [1.30](plan/1.30-uwuis-look.md).
  The frames' times since M6d.2b2b1, measured at M6d.3a under a load of 2.2 to 2.6, were not measured at rest: they need the benchmarks run before and after on the owner's machine at rest, which no milestone since has had time for; M6d.5, which changed the host that draws them, was to take them.
  A token that a reload of code adds takes its fallback until the next `Ui::set_style`, which reads the lists declared; followed when code is reloaded, [beside Pluto](ROADMAP.md#beside-pluto-what-stage-1-left).
  The styles made are kept up to a number for each set of rules, each for a kind's defaults, an element's own style and its own states that hold (`Ui::set_style`).
  Past it, an element's style is composed again at each change, its declarations applied one by one, and a transition makes a style of its own for it at each frame.
  Elements folded in a section make styles of their own too, which no other element shares.
  The frame after a change of theme has its targets ([ADR-0232](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0232-transitions-read-the-derives-colours-and-share-what-they-show.md)), but `ui.tree.look` holds a dozen styles, far below the cap: no benchmark measures a tree past it.
  Followed at [1.26](plan/1.26-visit-what-changed.md), which benchmarks its own cascade.
  Selectors hold no combinators but an ancestor's kind or class.
- **A `backdrop` that nothing draws is not told.**
  The layer's root and a person's root alone draw theirs (`crates/uwui/src/paint.rs`, `gather`): given to any other element, or to a root that the program adds, it draws nothing, and no [problem](rules/errors.md) says so.
  Followed at [1.19](plan/1.19-layers.md), which writes the layers again.
- **uwui's own layers take no defaults, and selected text no color of its own** ([ADR-0230](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0230-the-cores-roles-and-each-kinds-defaults.md)).
  The tooltip, the palette of commands, the notifications and the colour picker are containers that the look styles by their classes: without a look they draw no box, and their colors are their elements' kinds' alone.
  A field's selected text keeps the text's color, over the selection drawn at 40 % of the role `highlight`: under forced colours, whose selection is opaque, it would not show.
  The roles `canvas`, `button_text` and `link_text` are not declared, having no reader yet.
  Followed at [1.24](plan/1.24-palette-notices-prompt.md), which writes these layers as parts; forced colours come with the first program that needs them.
- **Drawing an element again allocates for each element** ([ADR-0232](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0232-transitions-read-the-derives-colours-and-share-what-they-show.md)).
  An element drawn again makes the lists of its primitives anew, and a control copies its text's look; under the look of SlimeEngine's editor, each frame of a transition allocates some eight times for each element that it draws ([measurements](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/measurements.md#m6d2b2b1-transitions-and-the-frame-of-a-change-of-theme)).
  An element of no display, folded in a section, is drawn again while it moves, unseen: `paint` does not skip it, as gathering the display list does.
  A frame whose transition only changes colours draws its elements whole again, not their colours alone.
  A frame after a change of the user's size of text lays every text out again and allocates as much as the tree's first frame at that size ([measurements](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/measurements.md#m6d2b2b2-the-users-layer-over-what-code-writes)).
  Followed at [1.26](plan/1.26-visit-what-changed.md), which benchmarks its own paint.
- **The system's fallback is checked only where the system has fonts** ([ADR-0136](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0136-the-interfaces-text.md)).
  Its test checks nothing, and says so, on a machine whose fontconfig, or whose lack of it, gives no font for Greek or Japanese, as CI's Linux runners may.
- **A test reads Cargo's build directory, whose layout Cargo keeps internal** ([R1](https://github.com/Slime-Corp/SlimeEngine/blob/21a3c678541b01d74cd614354d939970b984b0a2/docs/stage-6d.md#r1--rust-1100), [ADR-0304](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0304-rust-1100-in-a-milestone-of-its-own-after-s1-new-crate-versions-three-days-old.md)).
  ADR-0304 asks that a test or script find its programs through Cargo.
  `uwui-desktop`'s `rest` test finds its example in its nearest ancestor that holds one: with `build.build-dir` set outside the target directory, it finds none and fails.
  Asking cargo for the example's path, as SlimeEngine's `scripts/canvas-cost.sh` does, would settle it, once cargo inside `cargo test` is shown not to wait on the build directory's lock.
  SlimeEngine's debt holds another such reading, its editor's.

## Left by the audit that closed Stage 6d

Found on 2026-12-29 by fresh readers of the whole code, each run or shown by its exact lines, then left to the milestone that writes the part again.

- **The palette tells a screen reader neither the command chosen nor how many it found.**
  The focus stays in its field, and nothing names the row chosen as the active one: Enter runs a command that was never said. Followed at [1.24](plan/1.24-palette-notices-prompt.md).
- **In a long list, the keys reach only the rows built.**
  Down or Tab on the last row that shows leaves the list, and Page Down and End do nothing. A reader is told neither how many rows there are nor the place of one.
  Followed at [1.17](plan/1.17-one-list.md).
- **What scrolls and holds nothing to focus cannot be read with the keyboard:** the end of the sheet of shortcuts, a long proposal, a console.
  No key scrolls a box. A box that scrolls and holds nothing to focus should take the focus itself. Followed at [1.17](plan/1.17-one-list.md).
- **F6, a program or a screen reader can give the focus to an element scrolled out of sight.**
  Only Tab and the arrows bring it into view (`move_focus`, `crates/uwui/src/tree/interact.rs`). Followed at [1.17](plan/1.17-one-list.md).
- **Once the element in focus goes or is disabled, Tab starts again from the window's first element.** Followed at [1.19](plan/1.19-layers.md).
- **A notice leaves while the keyboard is on its button,** where the pointer's rest holds it. Followed at [1.24](plan/1.24-palette-notices-prompt.md).
- **A button that opens a menu is not told as one,** nor whether the menu is open. Followed at [1.19](plan/1.19-layers.md).
- **The colour picker's square and strips are told as sliders without a range,** which a reader's *increase* does not move. Followed at [1.21](plan/1.21-simple-controls.md).
- **A list of a million rows loses its precision.**
  Its scroll and its rows' places are `f32`: at a million rows and a scale of 1.5, a slow touchpad cannot leave the end; at ten million, rows overlap.
  Followed at [1.17](plan/1.17-one-list.md): the scroll held as a row and an offset within it.
- **A deep tree of elements ends the program.**
  taffy lays out by recursion: on a stack of 1 MiB, Windows' own, some 200 levels pass and 300 overflow it. No depth is refused, and no error told.
  Followed at [1.26](plan/1.26-visit-what-changed.md).
- **A damaged color bitmap of a font can ask for gigabytes.**
  An outline too large is refused before it is filled, but swash does not say a bitmap's size before it decodes it. skrifa, which swash brings already, says it: naming it as a dependency
  was refused by the owner on 2026-12-29, uwui's own code to replace swash. Until then, a program that opens a font from outside the machine takes that risk.
  Followed where uwui [draws glyphs itself](ROADMAP.md#uwuis-own-parts), between Pluto and the 1.0: a bitmap's size is read, and bounded, before it is decoded.
- **A text that forces a direction on isolates within it may show their letters in a wrong order.**
  parley 0.14.0 takes the end of an override (U+202D, U+202E) for that of an isolate opened in it, which [1051](https://github.com/linebender/parley/pull/1051) corrects, merged on 2026-12-24 and in no release yet.
  What that fault and the one of [1052](https://github.com/linebender/parley/pull/1052) cost, seconds for a hostile text of 100 kB, `bounded` in `crates/uwui/src/text/shaping.rs` holds meanwhile. Followed at the next release of parley: `bounded` goes then.
- **On Linux, a program may wake once for nothing after an event of the accessibility bus.**
  polling 3.12.0, which AccessKit's adapter brings through zbus and async-io, leaves the timer of a wait that an event ended early armed: the wait after it, without a limit, ends once for nothing.
  [285](https://github.com/smol-rs/polling/pull/285) corrects it, merged on 2026-12-28 and in no release yet. The tests of rest have not met it. A measure at rest that does takes polling 3.11.0 meanwhile, and says so.
  Followed at the next release of polling.
- **A caret between letters of both directions may show on the line beside its own,** at the place where a line breaks, and a selection from there show a line too many or too few.
  parley does so, whose ways uwui's carets follow. Followed at [1.16](plan/1.16-field-rules.md).
- **What was read of a long text stays laid out while its element lives:** some 75 bytes for each letter, so that 200 messages of 6,000 letters, all read, hold 90 MB. A paragraph far from what shows could keep its height alone.
  Followed at [1.20](plan/1.20-trial-of-pluto.md), whose conversations say whether it weighs.
- **Of two long texts side by side in one box that scrolls, one alone stays where it is seen:** as the box goes up, the other moves by what the heights estimated above it were wrong by, up to some 100 pixels at
  once. To hold both, all that lies above in one of them would have to be laid out first, some 60 ms for 100,000 characters. Followed at [1.20](plan/1.20-trial-of-pluto.md).
- **A page that scrolls loses the line being read as its window is made narrower,** the lines above being more in less room: only heights that become known are made up for. It does too where a screen reader reads a
  long text before and between two changes of it in one frame, one at its start and one at its end. Followed at [1.20](plan/1.20-trial-of-pluto.md).
- **A text that a program's own widget lays out is laid out whole,** however long, though an edit of it costs its paragraph alone (`crates/uwui/src/behaviour/context.rs`): nothing says to a widget what shows of it. Followed at [1.15](plan/1.15-field-moves.md), whose field is such a widget.
- **When the grants' file cannot be written, *Forget* holds until the program ends, and only the log says so.** Followed at [1.24](plan/1.24-palette-notices-prompt.md).
- **`Host::turn_of` does a whole turn of the desktop host in 376 lines** (`crates/uwui-desktop/src/host.rs`), and no test drives it apart from a window.
  To cut into its phases before it grows: what the windows told, the person's input, the agents, the step, the frames.

## Left by the review of the architecture before M6d.10

A review of 2026-11-16 read the code, then a part of SlimeEngine's, against what contributors, a change and a failure ask of it; it built and ran nothing, and its counts come from searches.
Each item below is costlier the longer it waits: more code written on it, or more files in the wild.
How SlimeEngine follows uwui is [ADR-0276](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0276-the-engine-follows-uwui-by-one-exact-commit-until-its-1-0.md); uwui's crates and their names are [ADR-0407](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0407-uwuis-crates-that-leave-and-their-names-one-crate-of-types-below-the-core.md) and [ADR-0408](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0408-uwui-names-the-core-that-its-1-0-freezes-the-facade-is-uwui-app.md).

- **A case that uwui gains is told to its own crates by no compiler** ([ADR-0282](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0282-errors-logging-assertions-uwuis-public-enumerations-open-to-new-cases.md)).
  uwui's public enumerations are `#[non_exhaustive]`: `uwui-render`, `uwui-accesskit` and SlimeEngine match them with a behaviour for the cases they do not know, nothing drawn, a plain container read.
  A case added is followed through them by hand and by their tests; nightly's `non_exhaustive_omitted_patterns` would name the cases that a wildcard hides, and is not stable.
- **A field added to a case of an enumeration still breaks the programs that write or read that case.**
  The core's structures may gain fields, which clippy holds; it has no such lint for the 54 cases with named fields, 21 of them `Kind`'s, the others in `Input`, `ActionKind`, `WindowRequest` and `Place` most of all.
  `Kind` loses its own by [1.25](plan/1.25-the-old-way-closes.md), which decides for the others that remain: `#[non_exhaustive]` on the case with a constructor, or a structure in its place.
- **A widget written outside uwui cannot do all that uwui's own can** ([ADR-0283](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0283-uwuis-widgets-and-a-programs-on-one-public-path.md)).
  A program writes a [behaviour](rules/behaviour.md) since 1.8; what uwui's other kinds do, `Kind`'s 28, stays private (`tree/control.rs`).
  A surface declares its role and name, but not its actions: a screen reader or an agent cannot use what a program draws in it (`tree/meaning.rs`).
  A widget that types, scrolls, holds rows or opens a layer still needs a kind of the core, and no kind of the core has [parts](rules/parts.md).
  The rest is decided ([ADR-0401](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0401-uwuis-widgets-composed-or-one-public-trait-its-own-kinds-on-it-ui-build-closed-at-its-first-stage.md)) and built, the rest from [1.14](plan/1.14-pointers.md) on; the surface's actions come at [1.21](plan/1.21-simple-controls.md).
- **The core's own kinds show strings, which no translation reaches.** A widget on the contract takes [messages and literals](rules/messages.md); a label, a button, a name, a tooltip or a placeholder is still a `String`, which its program writes by `Text::written` and gives again itself as the locale changes.
  The words that the core itself writes stay English: the picker of colors (`crates/uwui/src/tree/color.rs`), the agents' prompt, the palette, the sheet of shortcuts. Each leaves as its kind moves, the last at [1.25](plan/1.25-the-old-way-closes.md); a program's actions, their labels and their descriptions, with them.
  There is no catalogue, no plural but English's two forms, and no format of a date: Fluent brings them before uwui's 1.0.
- **An agent reads a number in its text alone.** `Meaning::number` stops at `uwui-accesskit`: in the interface's family, an element's value is the text that the locale writes, `1,234` for 1.234 in French, and nothing tells the locale.
  The number, or the locale, comes with the family's next version, whose format the owner decides. What an agent gives is safe: `1,234.5` is refused, and the tool's text says what a comma is.
- **The application's locale reaches neither its fonts nor its host.** The language of a text, which chooses between the Chinese and the Japanese shape of a character, is its style's alone (`TextStyle::locale`), and no host reads the person's language from the system: a program that knows it calls `Ui::set_locale`.
- **uwui's input follows one pointer at a time** ([ADR-0285](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0285-every-pointer-named-in-the-hosts-events-the-tree-following-each-with-touch.md)).
  Since M6d.7a2b1, `Input`'s pointer events name their `Pointer`, the mouse, a finger or a stylus; each target follows the first finger or stylus down, else the mouse, and a second finger on a screen does nothing (`crates/uwui/src/tree/interact.rs`).
  A touch that the compositor cancels, for a gesture of its own, leaves without lifting, and lets go of what it pressed without an action; touch is checked by unit tests alone, no compositor of the series injecting it.
  Hover, press and capture kept per pointer, gestures, scroll inertia and a stylus translated by the desktop host's layers come apart: what each pointer hovers, presses and holds at [1.14](plan/1.14-pointers.md), the rest [beside Pluto](ROADMAP.md#beside-pluto-what-stage-1-left) ([ADR-0302](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0302-m6d7a2b-cut-in-three-the-platform-layer-runs-the-loop-waylands-mouse-and-touch.md)).
- **An `expect` on what comes from outside is found by review alone** ([ADR-0291](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0291-a-panic-says-why-no-bare-unwrap-outside-tests.md)).
  `clippy::unwrap_used` refuses a bare `unwrap()` outside tests; an `expect("…")` names its invariant, and no lint tells an invariant from an input.
  The tests of damaged files catch what review misses ([ADR-0102](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0102-a-damaged-file-gives-an-error.md)).
- **No Mac checks uwui by hand** ([ADR-0233](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0233-uwuis-platforms-apples-chips-ios-and-the-tvs.md)).
  CI's hosted Macs are the only ones that run it: they tell neither its speed, nor how it feels, nor a real display's scale and rate.
  The checks that wait are the "By hand" of [M6d.7d](https://github.com/Slime-Corp/SlimeEngine/blob/21a3c678541b01d74cd614354d939970b984b0a2/docs/stage-6d.md#m6d7d--macos)'s parts; followed once a Mac with Apple's chips is at hand.
- **What uwui's windows on macOS lack** ([ADR-0342](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0342-m6d7d2-cut-in-two-uwuis-layer-on-appkit-a-size-drawn-within-its-change-macos-15-at-least.md), [ADR-0361](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0361-an-application-without-a-window-on-macos-alone-its-usual-menus-the-systems-full-screen.md)).
  Neither the trackpad's pinch nor its rotation is read: they come with touch and gestures, [beside Pluto](ROADMAP.md#beside-pluto-what-stage-1-left). The menu bar's texts are English, and an application adds nothing to it before uwui declares actions ([ADR-0293](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0293-actions-declared-once-in-uwuis-core-undo-and-the-journal-the-programs.md)).
  While the system takes a window to full screen or back, for half a second, it says that the window does not show: what moves in it stands still meanwhile.
  A key pressed is not read, nor sounds the system's alert. A timer armed before the Mac sleeps ends late by the length of the sleep, and the wake turns nothing by itself: the host learns of it at its next turn. Followed at [M6d.7d3](plan/m6d.7d3.md).
  A window covered then shown again within the second while something moves in it may hold the main thread up to a second, the application's other windows with it: images given to a hidden window wait for a display ([seen in wgpu](https://github.com/gfx-rs/wgpu/issues/11001), and so for any layer of Metal's), and the layer gives none before a second. Not seen; followed at [M6d.7d3](plan/m6d.7d3.md).
  macOS wakes a program at rest that opened a window, uwui or not: about once a second in the 30 s after its launch, once 30 s after a surface made again, and now and then for news that it sends to every program ([measured](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/measurements.md#what-wakes-a-program-at-rest-on-macos), on macOS 26; macOS 15 wakes it for as long). No way to refuse these was found. More ran in CI where an agent is attached, which the measures do not explain by the agent.
  Once in 276 launches on hosted Macs, on macOS 26, the wakes of the first 30 s went on for as long as the program was watched, 190 s: Core Animation never said what became of the last image given to it, which `FramePacing`, Apple's, counts as in flight. Why is not known. Such an application wakes once a second for some 0.15 ms, on worker threads of the system's; whether its next image ends it was not seen.
  The tests of rest therefore seek 16 s in a row without a thread that runs, from whichever wake they follow, for up to 108 s after a launch or a loss of the surface, 78 s elsewhere: a program kept awake for less is not told, nor one that wakes every 16 s or more. Past that time, they let such ticks alone be, on threads without a name, while `FramePacing` holds an image in flight. They may still fail by chance where such news come closer than that all along ([issue 65](https://github.com/Slime-Corp/SlimeEngine/issues/65), [issue 66](https://github.com/Slime-Corp/SlimeEngine/issues/66)); a failure names the threads that ran.
  After a stall while something moves without end, the images stay queued: each frame waits for one, some 16 ms at 60 Hz, holds the main thread meanwhile and shows a refresh or two late, for a second or more. Seen on hosted Macs, after a stall of 60 to 250 ms whose cause is not known. No frame is left out to empty the queue; followed at [M6d.7d3](plan/m6d.7d3.md), which reads when each image showed.
  macOS may slow a display of 120 Hz while a list scrolls at a steady speed, as it does for others whose frames are light: no hosted Mac has such a display. Checked by hand.
  On macOS 26, AppKit kept one closed window of forty, its images with it, for the 75 s watched after the last was closed: probably that last one, until the next event. Not seen on macOS 15.
  Its crash reports and tallies are in `~/.local/state`, as on Linux, not in `~/Library/Application Support`, where macOS's own applications keep theirs (`crates/uwui-desktop/src/crash.rs`): a decision for uwui's packaging for macOS.
- **The whole check needs Nix** ([ADR-0292](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0292-a-quick-check-without-nix-when-contributions-open.md)).
  It draws with the lavapipe that the Nix shell names in `SLIME_LAVAPIPE_ICD`; images of reference are strict for any adapter named llvmpipe (`crates/uwui-render/tests/common/on_vulkan.rs`), so another Mesa's lavapipe may fail them (not tried).
  A contributor without Nix runs cargo's commands by hand.
  A quick check with rustup alone, and images strict for the pinned lavapipe alone, come when contributions open.
- **Outside contributors have no files of their own** ([ADR-0289](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0289-a-private-channel-for-vulnerabilities-now-the-rest-when-contributions-open.md)).
  `SECURITY.md` and a template of pull requests exist; a code of conduct and templates of issues come when contributions open, at the [public launch](rules/public.md#at-the-public-launch).
  Source files carry no SPDX line.

A review of uwui's architecture of 2026-11-17, read-only too, added these:

- **A kept field given another text drops what the person typed.**
  A kept field that the program gives another text drops its composition and its undo (`crates/uwui/src/tree/field.rs`, `Field::give`).
  A list's rows are keyed by their number: a row that reorders moves the typing onto another item.
  A field removed, or made another kind, commits what the person typed, and the hierarchy of SlimeEngine's editor keeps a rename on its entity, since [M6d.9a3a1](https://github.com/Slime-Corp/SlimeEngine/blob/21a3c678541b01d74cd614354d939970b984b0a2/docs/stage-6d.md#m6d9a3a1--secrets-and-what-a-person-types) ([ADR-0319](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0319-m6d9a3a-cut-in-two-a-secret-field-drawn-masked-and-read-by-no-one-typing-kept-as-the-interface-changes.md)); items keyed by what they show, and a text that waits while a person types, are [ADR-0402](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0402-an-element-kept-by-the-key-of-what-it-shows-a-persons-text-never-lost.md)'s, for [1.16](plan/1.16-field-rules.md).
- **An agent can keep a guarded element waiting.**
  What covered it makes it wait for half a second once it goes, whoever covered it (`crates/uwui/src/tree/person.rs`, `guards_wait_under`): an agent that opens and closes a list of its own over it, again and again, leaves the person no time to answer.
  It never answers in their place, and the person can detach it. To be settled with a limit on what an agent covers, if one ever does it.
  Followed at [1.24](plan/1.24-palette-notices-prompt.md).
- **A focused field shorter than its line moves its text at every other frame.**
  The field scrolls to keep its caret in view (`crates/uwui/src/tree/field.rs`, `settle_field`), and a line taller than the field never fits: U1's review found it on fields drawn at random.
  Whether the look has a field so short was not checked. Followed at [1.16](plan/1.16-field-rules.md).
- **[Who caused a change](rules/causes.md) is told wrong in three rare cases,** found by the last review of 1.7, which was closed without them, no ordinary program meeting them.
  A press that waits in a channel is answered as the person's by `Receiver::each` though an agent started its loop, or let it go on, since: the dialog comes at the agent's moment, under the person's next key
  (`crates/uwui/src/signals/graph/cause.rs`, `handles`). It takes a receiver kept apart from the page whose loop reads it.
  What an agent shortens in a section during the 200 ms in which the person opens it shows the rows below in the program's name (`crates/uwui/src/tree/motion.rs`, `end_reveal`).
  A section that an agent opens in a list's row has the next rows that show there named as the agent's, once: the item below settles it.
- **A section that opens over a transition in a row of a list has its window draw every frame.** At rest too, until the root is laid out whole: `lay_out_list` never measures its height
  (`crates/uwui/src/layout.rs`, `measure_reveals`), and the transition does not end. Older than 1.7, which found it. Followed at [1.17](plan/1.17-one-list.md).
- **An agent that scrolls a list commits what a person is typing in one of its rows.**
  While a person types, an agent may still scroll (`crates/uwui/src/agents.rs`); the list then drops the row that left, whose field commits the half-typed text (`crates/uwui/src/tree.rs`, `free_subtree`).
  Read, not run, by E1a's reviews. The person's own scroll does the same.
  Followed at [1.18](plan/1.18-held-rows.md), which holds the row in which a person is busy ([ADR-0402](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0402-an-element-kept-by-the-key-of-what-it-shows-a-persons-text-never-lost.md)).
- **A secret field's text stays in memory** ([ADR-0319](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0319-m6d9a3a-cut-in-two-a-secret-field-drawn-masked-and-read-by-no-one-typing-kept-as-the-interface-changes.md)).
  `Element::secret_field` keeps its text in a `String`, as every field does: its copies are freed without being cleared, and may land in a core dump.
  uwui's desktop host tells the input method that the field is secret on Wayland, and gives it no such field on Windows; SlimeEngine's host, winit's, does not tell it, so that the method may compose, suggest or learn what is typed there: its debt holds that half.
  The program receives the text in its actions, which a `Debug` print would show.
  Screen readers cannot follow its caret nor tell each character typed: it gives them no runs, as ADR-0319 chose, where AccessKit's adapters read the runs of a text, here of its mask, for both.
  Followed at uwui's stages, [the third](ROADMAP.md#stage-3-slatty) at the latest ([`uwui-needs.md`](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/uwui-needs.md)): a type that holds a secret, wipes it and prints a mask ([ADR-0403](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0403-every-change-to-an-interface-carries-who-caused-it-what-an-agent-may-do.md), rule 8).
  Followed at [1.16](plan/1.16-field-rules.md), which holds that type.
- **An agent's levels have limits** ([ADR-0343](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0343-m6d9a3b-cut-in-three-an-agent-looks-or-acts-the-rest-the-starting-tools-passes-drawn-from-its-token.md), [ADR-0360](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0360-the-person-chooses-look-or-act-a-lowering-kept-with-the-grant-a-detach-for-the-run-the-played-game-follows.md)).
  A lowering and a detach hold by the names that an agent gives, as a refusal does: the token's holder comes back under another name at the token's level.
  Another run of the same program, already open, keeps the grants that it read: it learns of a lowering or of a grant forgotten as it next changes a grant itself, or starts again.
  An agent's key let go comes up even if the person holds the same key.
  *Look* reads everything, the paths of the code's files that `interface/style` gives included.
  The levels bind a program, not the tools of an MCP server's own, as `start_game`, `cook` and `run_tests` of SlimeEngine's `slime-mcp`, which the agent's client allows or not.
  Followed when a program shows agents what a person must be able to withhold, or when agents prove who they are.
  SlimeEngine's debt holds what a level says of the game that its editor plays.
  Followed [beside Pluto](ROADMAP.md#beside-pluto-what-stage-1-left).
- **What agents run by name has limits** ([ADR-0386](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0386-agents-list-and-run-the-declared-actions-by-a-family-of-their-own.md)).
  An action of a program's is answered `given`: whether it failed shows in the window alone. Followed when a program needs to tell uwui how an action ended.
  SlimeEngine's debt holds its editor's own actions.
- **A character that no font holds is told to nobody** (`crates/uwui/src/text/fonts.rs`). `Ui::problems` tells of a text whose style names no font that is there; one whose fonts are there but lack
  its characters, as `漢字` in Geist alone, draws empty boxes or nothing, and no test nor agent is told. The layout would have to say which glyphs it missed. A program with the system's fonts seldom
  meets it. Followed at [Stage 5](ROADMAP.md#stage-5-pluto-on-android-phones), with its fonts.
- **A button of the window's bar without its icon is told to nobody** (`crates/uwui/src/paint.rs`). Where no style names the icons' font, or that font is not there, the bar that uwui draws shows blank
  buttons, and neither `Ui::problems` nor the log says so. Followed at [1.23](plan/1.23-docks-and-the-bar.md), the window's bar.
- **An agent may act on an element whose path was cut** (`crates/uwui/src/agents.rs`). A path longer than a page's share is cut, and `cut` says so, but nothing refuses it as it comes back: cut at a key's
  end, it names what holds the element, or a sibling whose key begins the same. A tool reads `cut`; no path met so far is that long. To refuse: mark the text that is cut, which then names nothing. Found on 2026-12-30.
- **The threads of the channel for agents are not joined** (`crates/uwui-agent-channel/src/listener.rs`).
  The thread that accepts connections ends with its `Listener` since M6d.9a3a2b, but is not joined; nor are the threads that serve them, which write the answers.
  A guess, not checked: an answer given as a run ends may be lost so, which would explain why SlimeEngine's tests of its channel fail now and then under a heavy load.
  Followed [beside Pluto](ROADMAP.md#beside-pluto-what-stage-1-left).
- **uwui's crash reports hold no lines of the log.**
  uwui's desktop host keeps no log: it emits `tracing`'s events, which the application sends where it chooses (`crates/uwui-desktop/src/crash.rs`), so a report cannot say what came before the panic.
  The owner's choice ([ADR-0306](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0306-uwuis-crash-reports-a-marker-held-by-a-lock-hours-counted-a-panic-ends-with-101.md)); followed when uwui keeps a log ([`uwui-needs.md`](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/uwui-needs.md)).
  SlimeEngine's log goes to a home below both at its [M7.6](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/plan/m7.6.md), part 1: uwui's could be the same.
- **uwui drawn with Vulkan itself is tried on AMD's cards and on the processor alone.**
  Its tests run on lavapipe in CI (`crates/uwui-render/tests/canvas_vulkan.rs`, `drawing_vulkan.rs`, and `crates/uwui-desktop/src/gpu/vulkan/tests.rs` for the desktop host's device and swap chains), and by hand on RADV; none runs on Windows, a phone, or a card of NVIDIA's or Intel's, and no device was really lost, no GPU stayed silent and no driver forgot the end of a present: their answers are imitated.
  On the integrated GPU tried, a Ryzen 7 7800X3D's under RADV, a pixel or a few come out otherwise in about one image in thirty of hundreds of small shapes, in SlimeEngine's drawing through wgpu as in uwui's own, and never on an RX 9070 XT nor on lavapipe: the tests that compare such images to the byte fail there now and then. The cause was not looked for.
  The host's way on a driver older than `VK_EXT_swapchain_maintenance1` is tested by leaving the extension aside where the driver has it.
  Followed by [the plan](PLAN.md#beside-it), after [ADR-0400](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0400-the-gpu-reached-directly-uwui-then-the-engine-leave-wgpu.md).
- **A window on uwui's desktop host may stay still for up to 32 s after its lost GPU is back, and that wait was tried on no real loss** ([ADR-0409](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0409-a-lost-device-that-does-not-come-back-at-once-is-waited-for-in-uwuis-desktop-host.md)).
  The host asks for another device after waits that double (`crates/uwui-desktop/src/recovery.rs`), and nothing hastens an attempt: each system has an event of its own that tells a GPU arrived, and none covers every loss.
  The tests have attempts refused on purpose, on Linux and Windows (`crates/uwui-desktop/tests/rest.rs`, `windows.rs`); no test of the repository does so on a Mac, no driver was updated while an application ran, and no window went from a card to the GPU within the processor.
- **The canvas's shader cannot be replaced while a program runs, and few of uwui's objects have a name in a captured frame.**
  Each way of drawing compiles or loads the shader once, as its renderer is made (`crates/uwui-render/src/vulkan.rs`, `d3d12.rs`, `metal.rs`, `webgpu.rs`): who changes it builds the program again. On Linux, Windows and macOS the crate holds no compiler of its WGSL, which would weigh on every program.
  With Vulkan and Direct3D 12, a tool that captures a frame, as RenderDoc, shows the renderer's objects by their addresses: nothing names them.
  The names, in Metal alone today, are followed by [G](PLAN.md#beside-it); the shader, by whoever works on it for long enough to need it.
- **uwui drawn with the browser's WebGPU itself is tried in Chromium and on the processor alone.**
  Its tests run in CI on SwiftShader (`crates/uwui-render/tests/canvas_webgpu.rs`, `drawing_webgpu.rs`); none runs in Firefox, in Safari, on a phone or on a graphics card, and what a browser refuses is imitated, but for a pipeline that it really refuses.
  Its times on a graphics card are not measured, nor what a page of the atlas copied while frames are in flight costs there.
  Followed at [Stage 5b](ROADMAP.md#stage-5b-pluto-on-the-web).
- **Two crates join the session's bus, each by its own code** (`crates/uwui-system/src/linux`, `crates/uwui-system-preferences/src/linux`).
  Both try a busy bus again by the same steps, and both ask who holds the portal's name; a program that reads the preferences and chooses a file has two connections, and uwui's host watches two sockets. The
  preferences could be a conversation of `uwui-system`'s, which would change what SlimeEngine's host reads: to be settled as that host moves onto uwui's.
- **A portal that starts between two questions may never learn which program asks** (`crates/uwui-system/src/linux/bus.rs`).
  The first found none, and the bus's word of it is not read yet when the second leaves for the portal that has just started: that one is asked without the identity, and refuses it later. Read, not
  seen: the moment lasts one turn of the program's loop, and files are chosen all the same. Notifications do not go through the portal.
- **The system's windows that choose files are tried by a test on no desktop's real portal** (`crates/uwui-file-dialogs`).
  GTK's was tried by hand, in Yuna, on 2026-12-31, through xdg-desktop-portal 1.22.1; GNOME's and KDE's were not. macOS, Android and the web show none: the answer is `Unavailable`.
  Over the example's window, GTK's was tried by hand in sway, the same day; the tests hold that the portal is told which window, not that its own stands there.
- **A window of the system's that chooses files cannot be closed by the program, but with its own window** (`crates/uwui-file-dialogs`).
  Nothing needs it yet. xdg-desktop-portal, up to 1.22.2, forgets a request closed before its window shows, and leaves that one open: a window of the program's closed so early leaves the system's alone on the
  screen. Read in its source, not seen.
- **A program's own test can neither choose a file in the person's place nor start it again:** its system is absent, and the answer always `Unavailable` (`crates/uwui-desktop/src/testing.rs`). To be written with the first program
  that needs it, Pluto most likely, as an answer given beforehand.
- **The system's notifications were tried on one desktop's real server, mako** (`crates/uwui-notifications`).
  By hand, in a headless sway, on 2026-12-31, mako 1.11.0: the image and its transparency, a text with `<b>` and `&` shown as it is, a button pressed by `makoctl`, a server ended and started again, and not one wake-up in
  5 s with a notification shown. A press by a pointer, whose token a server alone gives, was not tried there; GNOME's and KDE's servers were not either.
- **Windows' notifications were tried on GitHub's machines alone,** Windows Server 2025 and, by a program of trial, Windows 11 on ARM (`crates/uwui-notifications/src/windows`).
  They run as an administrator: under an ordinary account's rights, the trial's banner showed, and its press was not tried. Windows 10 was not tried at all, nor how a notification looks to a person on a real screen.
- **On Windows, the test that presses a notification in the centre failed once at random** (`crates/uwui-desktop/tests/windows/notification.rs`), on 2027-01-01, in some forty runs on GitHub's machines:
  once "do not disturb" had changed, the open centre said "No new notifications" for thirty seconds. Whether Windows had lost the notification or its centre did not show it is not known: the failure now says how many Windows holds.
- **On Windows, a notification stays where its program is killed,** or ends in the two to four seconds that "do not disturb" takes to change, until a later start of the program's shows one (`crates/uwui-notifications/src/windows/board.rs`).
  Its press then does nothing. Left so until a press can start the program again, with Pluto.
- **On Windows, what showed before "do not disturb" changed may answer no press** (`crates/uwui-notifications/src/windows/class.rs`): where two starts of a program, or two `Notifications` of one, show at once, since Windows calls the class of one;
  and where an installer wrote the program's name, since nothing then names the class. What an installer writes is settled with the first that places a program on uwui.
  A process number that Windows gives again within a session may also have a killed start's toast answer for a new one of the same rank: not seen, and it would take a person who presses what they left before.
- **On Linux, a notification stays on the screen where its program panics, is killed, or ends before the desktop's server numbered it** (`crates/uwui-notifications/src/linux.rs`).
  Its number, by which it is withdrawn, is not known yet in the last case, which lasts the time of the server's answer. Its press then does nothing. To wait for the answer would hold the end of a program for a
  server that hangs. Left so until a press can start the program again, with Pluto.
- **`Notifications::show` never answers where the desktop's server hangs** (`crates/uwui-notifications/src/linux.rs`), as nothing says that it does. What is asked meanwhile is bounded.
- **In Flatpak's sandbox, a program has no icon in the tray nor notification** (`crates/uwui-tray/src/linux.rs`, `crates/uwui-notifications/src/linux.rs`), unless its package asks for the names on the bus that each speaks to.
  The icon takes a name `org.kde.StatusNotifierItem-…`, which the sandbox refuses by itself; notifications have a portal, which wants the image encoded. Read, not tried. To be settled with the first program that is packaged so.
- **The tray of Windows was tried on GitHub's machines alone,** Windows Server 2022 and 2025, whose taskbars are those of Windows 10 and 11 (`crates/uwui-tray/src/windows.rs`).
  How the icon and its menu look to a person at 125 % and more, and under an ordinary account's rights, is a check by hand. The menu is light whatever the person chose: Windows has no public way to darken it.
- **No test holds what the taskbar of Windows refuses** (`crates/uwui-tray/src/windows.rs`): the icon asked again eight times in a minute, and one that shows without a promise to tell its presses. The shell of a real session did neither
  while it was tried, and the calls have no stand-in.
- **The windowed tests take 280 of the 300 seconds that bound them in CI** (`scripts/check.sh`): a few more, and the bound ends them before they say what failed. To be cut in two, each in a compositor of its own, by who adds the next.
- **Of the real bars of Linux, only Waybar was tried with the icon** (0.16, in sway): its image, its tooltip, its menu, a press, and the bar ended and started again (`crates/uwui-tray/src/linux.rs`).
  KDE's list of icons took it, and no more, its tray wanting the whole desktop: what KDE's and the extension of GNOME's show is read from their sources. Each is a check by hand, or a compositor of the series given its bar.
- **The system's functions stop where Pluto's needs are not known yet.** None has an answer typed in a notification, sounds, groups, a menu within the tray's menu nor its images, a badge on the program's icon, the last folder kept, a program started by a press once
  it has ended, nor an adapter for tokio. What [Pluto asks](https://github.com/Slime-Corp/Pluto/blob/f6c393c7/docs/uwui-needs.md) is read again at [its trial](plan/1.20-trial-of-pluto.md).
- **A program's test cannot press its icon nor close its last window as with one** (`crates/uwui-desktop/src/testing.rs`), since its system is absent: as for files and other starts, above.
- **A program that runs once and loses the session's bus takes no more starts** (`crates/uwui-one-instance/src/linux.rs`). It is told so, `Starts::next` gives none, and the next start is a first beside it. A bus that
  restarts ends most of a desktop's session with it: nothing is written until a person meets it.
- **A start killed while it waits is taken all the same** (`crates/uwui-one-instance/src/linux.rs`, `windows.rs`), up to ten seconds later by a first that was busy: only a question to the system at each start would tell. The person sees the
  window that they had asked for.
- **A start is opened twice where the program's step that takes it then works for longer than the start still waits,** a second at least, or where the bus dies in that step (same file): it hears nothing, and runs too. Told at the
  taking, it would be lost by a program that ends in that step, which is worse.
- **A start is lost where the program that took it fails right after its answer, on a panic or on a device of the GPU that does not come back** (`crates/uwui-desktop/src/host.rs`): the answer goes before the device is made again and
  the frames drawn, which may last longer than the start waits. The person sees the program end, and starts it again.
- **A desktop's launcher cannot start an action of the desktop file, *New window*, in the program that runs** (`crates/uwui-one-instance/src/linux.rs`): `ActivateAction` is refused. Nor is a program started by the bus itself
  (`DBusActivatable`) tried. Both come with the first program that installs a desktop file.
- **On Windows, no test counts that the program rests while the system's window shows** (`crates/uwui-desktop/tests/windows/file_dialog.rs`).
  That window has a thread of its own, and nothing of it reaches the host's loop before the choice.
- **The system's preferences are not read on macOS, and on Linux from no desktop's real portal in a test** (`crates/uwui-system-preferences`).
  The tests answer in the portal's place, as the sources of GNOME's, KDE's and GTK's portals say that these do: none of the three was run.
  On macOS nothing is read, and a program shows what the person chose in it alone. What macOS, iOS, Android and the web give of each preference, read on 2026-11-09, is [in Git](https://github.com/Slime-Corp/uwui/blob/6b912a0f122f370edf2d955a98c3df08d888d647/docs/survey-writing-an-application.md#10-the-systems-preferences).
  On Windows, a program that turns the animations off by `SystemParametersInfo`, and not in Settings, is heard at the next change of another setting alone: Windows does not tell it to `UISettings`.
  Before Windows 10's version 2004, no change of the animations is told at all. Read in Microsoft's documentation, not tried: no hosted machine is so old. The way for both: `WM_SETTINGCHANGE`, which the window's layer would tell.
  Every size of text grows there by Windows' one factor, where Microsoft says that large text is generally enlarged less, by a curve that its documentation does not give.
  The time that reading the settings takes was measured on hosted machines alone, on no person's Windows; the memory that the Windows Runtime takes, nowhere.
  Nothing reads the system's saving of power, its accent, nor whether the middle button pastes, which [the clipboard's rules](rules/clipboard.md) ask for.
  A program that calls `Ui::set_preferences` itself under the desktop host loses what it gave at the next change: a line of the log says so, no type refuses it.
- **Two sandboxes of one application may write their files over each other** (`crates/uwui-desktop/src/crash.rs`, `crates/uwui-agent-channel/src/grants.rs`).
  The hours of use and the person's grants to agents are written beside their file, under a name that holds the program's number, then renamed; two programs of the same number, each in a sandbox of its own as Flatpak's, share that name, and one may put the other's half-written file in place. Read, not tried; the system's preferences add the time to theirs.
- **The clipboard's test between two programs may fail on a machine loaded far beyond its processors** (`a_text_is_copied_and_pasted_between_programs`).
  It waits half a second between two pastes, and wants the program's end within five: at a load of some 45 on the owner's machine, on 2026-12-30, 2 runs of 12 failed.
  In CI, it failed once under Mutter, by the fault told next.
- **A copy may be lost as its program ends, on a slow machine under Wayland** (`crates/uwui-windowing/src/transfer.rs`, `HANDED_OVER`).
  The program waits 200 ms from its copy for a clipboard manager to read it, whether or not the compositor has seen the copy. In CI on 2026-12-30, Mutter, held up, saw the copy, the window closed and the program gone at once, then gave an empty text, where the thirteen runs before on `main` had kept the copy (`a_text_is_copied_and_pasted_between_programs`).
  The way: count the 200 ms from the compositor's answer to a `wl_display.sync` sent after the copy, within the second that the end may take.
- **A test of the canvas on Metal fails now and then** (`each_call_refused_as_a_canvas_is_drawn_comes_out_as_an_error_and_the_next_draw_is_whole`).
  In CI on 2026-12-30, under Apple's validation, it found a library of shaders still held once its renderer was dropped, on a change that touched nothing of the renderer; the run before had passed. Whether the library leaks or is let go of late was not looked for.
- **uwui's client of D-Bus is tested in CI against `dbus-daemon` alone, and fuzzed by hand, as X11's connection is.**
  Some systems run another bus, `dbus-broker`, which refuses more: the tests of `crates/uwui-dbus/src/tests/bus.rs` were run against one, version 37, by hand, on 2026-12-30, all but the one that ends its bus.
  It starts through systemd's activation and asks a bus of systemd's for its own launcher, so that a test needs more than a program and a folder to have one.
  Of its two fuzz targets, `dbus_stream` tries only some tens of inputs a second, each a pair of sockets, where `dbus_message` tries thousands: it has seen little. Why it is that slow was not looked for.
  Followed [beside Pluto](ROADMAP.md#beside-pluto-what-stage-1-left), in the CI that fuzzes.
