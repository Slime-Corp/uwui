#!/usr/bin/env python3
"""Checks the contrasts of uwui's look: every pair of values that the parts lay one over the other, in the four themes.

A text needs 4.5 to 1, in the themes of more contrast 7 to 1; the edge or the mark that tells a part or its state, 3 to 1
(WCAG 2.2 AA, 1.4.3 and 1.4.11). What is off is exempt."""

import re
import sys
from pathlib import Path

GROUNDS = ["ground", "side", "float", "well"]
TEXT, MARK = "text", "mark"
# What is drawn, the kind of contrast it needs, and what it is drawn on: a wash is written over its ground.
PAIRS = [
    *[(TEXT, ink, [ground]) for ink in ("text", "muted", "faint", "wait-text", "bad") for ground in GROUNDS],
    *[(TEXT, ink, [wash, ground]) for ink in ("text", "muted", "faint") for wash in ("hover", "press") for ground in GROUNDS[:3]],
    *[(TEXT, ink, [wash, ground]) for ink in ("wait-text", "bad") for wash in ("hover", "press") for ground in GROUNDS[:3]],
    *[(TEXT, ink, [ground]) for ink in ("text", "muted", "faint", "bad") for ground in ("raise", "raise-2")],
    *[(TEXT, ink, ["raise-3"]) for ink in ("text", "bad")], (TEXT, "wait-text", ["raise"]), (TEXT, "text", ["picked", "well"]),
    *[(TEXT, "main-ink", [main]) for main in ("main", "main-2", "main-3")],
    *[(TEXT, "danger-ink", [danger]) for danger in ("danger", "danger-2", "danger-3")],
    (TEXT, "wait-ink", ["wait"]),
    *[(MARK, mark, [ground]) for mark in ("edge", "edge-2", "focus", "main", "work") for ground in GROUNDS],
    *[(MARK, "chosen-edge", ["press", ground]) for ground in GROUNDS[:3]],
    *[(MARK, mark, [ground]) for mark in ("focus", "edge-2", "chosen-edge", "main") for ground in ("raise", "raise-2")],
    *[(MARK, "main", ["press", ground]) for ground in GROUNDS[:3]],
    # A slider's knob tells its value, not the end of its filled part, which is not asked to stand out from the track.
    (MARK, "knob", ["filled"]), *[(MARK, "good", [ground]) for ground in GROUNDS],
    *[(MARK, thumb, [ground]) for thumb in ("thumb", "thumb-2") for ground in ("ground", "side", "float")],
]


def luminance(rgb):
    linear = [c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4 for c in rgb]
    return 0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2]


def parse(value):
    if re.fullmatch(r"#[0-9a-fA-F]{6}", value):
        return [int(value[i : i + 2], 16) / 255 for i in (1, 3, 5)], 1.0
    if not re.fullmatch(r"rgba\(\d+,\s*\d+,\s*\d+,\s*[\d.]+\)", value):
        sys.exit(f"contrast.py reads #rrggbb and rgba(r,g,b,a), not {value!r}")
    *rgb, alpha = [float(x) for x in re.findall(r"[\d.]+", value)]
    return [c / 255 for c in rgb], alpha


def over(value, ground):
    rgb, alpha = parse(value)
    return [c * alpha + g * (1 - alpha) for c, g in zip(rgb, ground)]


def themes():
    css = re.sub(r"/\*.*?\*/", "", (Path(__file__).parent / "values.css").read_text(), flags=re.S)
    read = {}
    for selector, body in re.findall(r"(\.t-[\w.-]+)\s*\{(.*?)\}", css, flags=re.S):
        base = dict(read.get(selector.removesuffix(".more-contrast"), {}))
        read[selector] = base | dict(re.findall(r"--([\w-]+):\s*([^;]+?)\s*;", body))
    if len(read) != 4:
        sys.exit(f"contrast.py found {len(read)} themes in values.css, not 4")
    return read


def main():
    failed = checked = 0
    for theme, values in themes().items():
        least = {TEXT: 7.0 if theme.endswith("more-contrast") else 4.5, MARK: 3.0}
        for kind, ink, layers in PAIRS:
            ground = parse(values[layers[-1]])[0]
            for wash in reversed(layers[:-1]):
                ground = over(values[wash], ground)
            light, dark = sorted((luminance(over(values[ink], ground)), luminance(ground)), reverse=True)
            ratio = (light + 0.05) / (dark + 0.05)
            checked += 1
            if ratio < least[kind]:
                failed += 1
                print(f"{theme}: {ink} on {' over '.join(layers)}: {ratio:.2f} to 1, {least[kind]:g} needed")
    print(f"{checked} pairs, {failed} below")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
