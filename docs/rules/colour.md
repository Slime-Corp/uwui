# uwui's colour, blending and HDR

Concerns: `crates/uwui`, `crates/uwui-render`, `crates/uwui-types/src/color.rs`, `crates/uwui-types/src/color`

How uwui names a colour, how colours mix on the screen, and what is decided for displays and images that show more than sRGB,
the usual range: *wide gamuts*, colours more saturated, and *HDR*, light brighter than white. The crates are `uwui` and
`uwui-render`.

A colour's numbers have two meanings: *encoded* by sRGB's curve, as design tools and the web write them (`#4C8DFF`), or
*linear*, in proportion to light. Half grey is 0.5 in one, 0.21 in the other.

- **uwui has one colour, `Color`, its fields private.** It is made from and read as numbers that each function names, encoded or
  linear, in 8 bits or in floats; nothing converts without being asked. Its opacity is straight, not multiplied into the rest.
  It is also the kind of a [theme's token](themes.md) of colour, and holds OKLCH, the space in which themes compute. The
  crate `uwui-types` has it, and `uwui` gives it again in `uwui::color`.
  ([ADR-0392](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0392-uwuis-own-colour-closed-each-number-named-as-the-screens-or-lights.md),
  [ADR-0407](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0407-uwuis-crates-that-leave-and-their-names-one-crate-of-types-below-the-core.md))
- **Its numbers have no bounds,** and mean sRGB's primaries and white. 1.0 is *SDR white*, the white of an ordinary interface;
  above it is brighter; a number below 0 or above 1 may lie outside sRGB's gamut, where the encoding goes on, mirrored below
  0, as CSS defines it.
  ([ADR-0392](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0392-uwuis-own-colour-closed-each-number-named-as-the-screens-or-lights.md))
- **What it promises for good:** linear numbers given are read back the same to the bit, and so are encoded numbers of 8 bits,
  which the tests of `crates/uwui-types/src/color.rs` hold. What it stores is no promise: its documentation gives neither its
  layout nor its size, so that a later version stores more, for a wide gamut, without breaking a program.
  ([ADR-0392](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0392-uwuis-own-colour-closed-each-number-named-as-the-screens-or-lights.md))
- **There is one way to blend: encoded colours, on every target,** as design tools and browsers do: text has the same weight on
  a light and on a dark background, an opacity looks as it does in the designer's tool, and a theme looks the same on SDR and
  HDR outputs. The canvas, which draws the interface, encodes a colour, then multiplies it by its opacity, before it mixes. A
  target of 8 bits a channel shows a number beyond 0 to 1 as the nearest; one of floats, which tests alone use today, keeps it,
  along the curve. An image's infinite number shows as the brightest; a negative one, as the brightest or the darkest, as
  the sampler makes it.
  Refused: to blend light on floats, closer to physics, but one theme with two looks. Checked by the tests of
  `crates/uwui-render/tests/canvas/mod.rs`.
  ([ADR-0137](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0137-the-canvas.md),
  [ADR-0234](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0234-uwuis-colour-model-before-its-api-is-stable.md))
- **Every image and surface has a `ColorDescription`,** sRGB's unless told otherwise: its primaries, its transfer function, its
  luminances with the reference white, the display that the content was mastered on, on the model of Wayland's protocol. Its
  fields are private, so that it says more later, an ICC profile among them, without breaking a program. What changes at each
  frame (HDR10+, Dolby Vision) will stay with the [plane](outside.md) that carries it.
  ([ADR-0234](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0234-uwuis-colour-model-before-its-api-is-stable.md),
  [ADR-0354](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0354-uwuis-stages-to-its-1-0-each-ended-by-a-program-the-core-alone-frozen.md))
- **An image that is not sRGB's is drawn as if it were, and never in silence:** `UiStats::images_taken_for_srgb` counts it, and a
  warning says so once. It shows right with wide gamuts and HDR images, below.
- **Transitions mix encoded colours too** (owner), multiplied by their opacity: half way from black to white shows the grey at half
  of 255, the one that white of half an opacity gives over black, and that CSS gives. Refused: linear numbers, which showed 188,
  the one exception to the blending above. Checked by `crates/uwui/tests/motion.rs` and the tests of
  `crates/uwui/src/tree/motion.rs`.
- **The colour well's fields of red, green and blue are linear:** 0.5 typed for a light is kept as 0.5. Its hue, its
  saturation, its value and its hexadecimal code are those of the encoded colour, as in every picker.
  ([ADR-0152](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0152-the-dev-overlay-on-the-engines-interface.md),
  [ADR-0392](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0392-uwuis-own-colour-closed-each-number-named-as-the-screens-or-lights.md))

## Not built yet

### At uwui's Stage 1

- **What the colour well's fields show to an application** is decided as the colour picker comes back, [before the engine's
  editor](../ROADMAP.md#beside-pluto-what-stage-1-left).
  ([ADR-0392](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0392-uwuis-own-colour-closed-each-number-named-as-the-screens-or-lights.md))

### With HDR images, after uwui's 1.0

- **The display's headroom,** how far above SDR white it can go, is read live and applied once, at the end of the frame, so
  that when it changes, nothing already drawn and kept is drawn again.
  ([ADR-0234](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0234-uwuis-colour-model-before-its-api-is-stable.md),
  [ADR-0354](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0354-uwuis-stages-to-its-1-0-each-ended-by-a-program-the-core-alone-frozen.md))
- **The host gives the output's description and headroom,** and their changes. On Wayland, uwui's own surface never gets a
  second object of the colour-management protocol: the driver's swapchain holds one already, and two are an error.
  ([ADR-0234](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0234-uwuis-colour-model-before-its-api-is-stable.md))
- **Floats only while the content asks.** A window composes in 16-bit floats, twice the memory and the bandwidth, only while it
  shows content beyond the output's SDR range or gamut, on every tier; in 8 bits otherwise. Images kept for groups of elements
  hold values above 1 uncut. On Windows, a wide gamut goes through scRGB.
  ([ADR-0234](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0234-uwuis-colour-model-before-its-api-is-stable.md),
  [ADR-0354](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0354-uwuis-stages-to-its-1-0-each-ended-by-a-program-the-core-alone-frozen.md))
- **Wide gamuts.** A theme's colour may lie outside sRGB, written as a function; an image tagged Display P3, or with an ICC
  profile, shows right; CI's check of contrast is defined for such colours.
  ([ADR-0234](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0234-uwuis-colour-model-before-its-api-is-stable.md),
  [ADR-0241](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0241-every-document-of-uwui-in-kdl-read-by-its-own-reader.md),
  [ADR-0354](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0354-uwuis-stages-to-its-1-0-each-ended-by-a-program-the-core-alone-frozen.md))
- **[Glass](motion.md) over HDR content:** by default, what lies behind is brought down to SDR white before it is blurred, so that glass
  keeps its look beside highlights. ([ADR-0234](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0234-uwuis-colour-model-before-its-api-is-stable.md))
- **HDR images** come after the 1.0. A gain map, which tells how much brighter each part may show, is kept apart from its base
  image and applied at the live headroom.
  ([ADR-0234](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0234-uwuis-colour-model-before-its-api-is-stable.md),
  [ADR-0353](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0353-uwuis-1-0-for-the-owners-projects-linux-windows-and-android-phones-what-waits-what-is-withdrawn.md))

## See also

- [The engine's colours](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/rules/engine/colour.md), and where they become uwui's
- [Themes, tokens and looks](themes.md): colours in documents
- [The canvas and its display list](canvas.md)
- [Content from outside the tree](outside.md): videos
