# What uwui writes itself, and what proves it

Concerns: `Cargo.toml`, `deny.toml`, `docs/dependencies.md`, `crates/uwui-xml`, `crates/uwui-dbus`, `crates/uwui-x11`, `references/x11`

Which parts of an interface uwui writes, which it takes from others for good, and what a part of its own must prove before it takes a library's place. The owner's choice of 2026-12-28:
independence, with the highest bar. The order and the sizes are in [the roadmap](../ROADMAP.md#uwuis-own-parts). SlimeEngine and Yuna may take these rules up; each decides for itself.

A *part* is what one library does today: text's layout, the bridge to a system's screen readers, the reading of PNG.

- **A library stays until uwui's part has proved itself, whatever the date.** Nothing below forbids a library in use today, nor its new versions. A new one that does what uwui is to write is
  put to the owner as any dependency is, and stays behind an interface of uwui's. Pluto is not delayed for a replacement (owner).
- **One reader of XML, `uwui-xml`, for all that uwui and Yuna read in it (owner).** It knows no format. Refused: one that also knows Wayland's protocols, no use for X11, Vulkan or SVG.
- **A generator writes X11's messages from xcb-proto's descriptions,** kept in the repository, never as a crate is built.
- **Yuna's window manager moves from x11rb onto `uwui-x11`, in Yuna's M2.17 (owner),** once its tests of X11 pass on the crate: it gains a connection that never waits by itself, more than
  [time](../measurements.md#a-message-of-x11s-beside-x11rbs-2026-12-30). uwui's windows stay on x11rb meanwhile.
- **One client of D-Bus, `uwui-dbus`, from Yuna's, for both (owner).** The system's preferences need it first, then notifications, the tray, the choice of files and the bridge to screen
  readers. zbus 6, without its default features, only encodes its messages, behind the crate's interface, until uwui writes that with its other parts; AccessKit keeps zbus 5 until its bridge
  is replaced. Refused: all of zbus behind an interface, more dependencies for a work done again later; and the encoding written now, some 1,000 lines more that nothing needs yet.
  [Its rules](dbus.md).
- **A part that others can use is a crate alone (owner):** in this repository, under MIT OR Apache-2.0, without a dependency on uwui's core, which `scripts/check.sh` holds. Code that comes
  from a project under another licence has its history read file by file for other authors first, and is compared with the libraries that do the same.

## Not built yet

### The boundary

- **uwui writes what enters a program, almost to the end (owner):**
  - *text*: its layout, Unicode's algorithms, shaping, the reading of fonts, finding them, drawing glyphs and placing them in the atlas;
  - *boxes*: flexbox and grid;
  - *screen readers*: the tree and its bridge to each system, with a client of D-Bus on Linux;
  - *images*: PNG, JPEG, WebP, GIF and SVG;
  - *the names of the systems' functions*, their types and constants;
  - *small parts*: JSON, the log, errors, signals, base64, BLAKE3, the call that asks the system for randomness.
- **It keeps for good (owner):**
  - *the systems' own libraries*: those of the window, the GPU's driver, the keyboard, D-Bus's daemon; and their search for a fallback font, which nothing of ours does as well on macOS and
    Android;
  - *the data of standards*, such as Unicode's tables and dictionaries, taken as files; the code that reads them is uwui's;
  - *three small crates*: `libc`, `raw-window-handle`, by which libraries of different authors share a window, and `wasm-bindgen` on the web;
  - *what enters no shipped program*: tools of compilation (`syn`, `quote`, `proc-macro2`, naga), references of tests, and what `uwui-mcp` alone uses, rmcp and tokio.
- **One rule for every system (owner).** Text, boxes, images and JSON are written once. Each system has its bridge to screen readers, its names and its way to find fonts. iOS and televisions
  follow when they come.
- **No type of a library to be replaced crosses an interface of uwui's,** so that a replacement breaks no program. It holds for the core, and for
  AccessKit, which [`uwui-accesskit` keeps to itself](accessibility.md).
- **The names of functions come from a generator of uwui's,** which reads the official descriptions of Vulkan, Wayland, X11 and Windows; Apple's are written by hand. Tests compare each size and
  offset with those of the crates used until then. Refused: copying them all by hand, where one wrong offset corrupts memory.
- **Images are read in safe Rust alone,** within bounds of size, memory and time, and fuzzed: they come from the Internet.

Refused by the owner: only text and boxes; stopping at what lays out, draws or speaks the interface, chosen first, then widened the same day; no change at all; a repository apart for the shared
crates, one more to keep up; and each project writing its own, the same work up to three times.

### The proof

A part takes the library's place when it meets all five conditions (owner):

1. **The official tests.** Unicode's pass whole, a failure of the library's excusing none. For writing systems, fonts, boxes and images, it passes at least all that the library's *latest*
   version passes.
2. **The comparison.** It gives what the library gives on real texts and files, among them Hindi, Thai, Burmese and Hebrew, which the official tests cover badly. A difference stands only where
   the standard or a third reference says that uwui is right, and becomes a test. After thousands of random edits, a layout equals the same one made afresh.
3. **The figures.** Time, memory, size and start are at least as good, on the high tier, the modest laptop and the phone, and, for what belongs to one system, on that system. The laptop and
   the phone are measured first, with the library.
4. **Hostile input** neither crashes it, nor hangs it, nor exhausts memory: bounds, and fuzzing guided by coverage.
5. **Screen readers.** No official suite was found for native applications. One scenario is checked by a program on each system, then listened to, with the library and with uwui's part: Orca,
   NVDA, Narrator, TalkBack, VoiceOver. On Android, the reference is Pluto's Kotlin application. Before the public launch, a person who uses a screen reader every day tries it.

- **Never two ways in the product (owner).** The library leaves in the milestone that brings uwui's part. It stays as a reference of tests, in a workspace apart with its own `Cargo.lock`, so
  that no program holds it.
- **Each part opens with a trial of two milestones (owner),** which gives its true cost. Past twice that cost with one condition still missed, the work stops, the library stays, and the
  owner decides.
- **What only a Mac can prove waits for one:** the bridge to VoiceOver and Apple's names keep their libraries until then. Hosted machines give neither figures to trust nor an ear.
- **Upkeep:** once a year, a milestone takes the new Unicode and the references' new tests.
- **The riskiest come last.** HarfBuzz took ten years to its 1.0; of the eighteen projects read, Rune alone wrote the whole shaping of text.

Refused by the owner: official tests, and figures on one machine alone, mended in use. Faults would then reach people in writing systems that nobody here reads.
