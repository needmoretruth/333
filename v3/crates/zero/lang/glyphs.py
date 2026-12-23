#!/usr/bin/env python3
"""Writes src/hangul.rs: the Galmuri glyphs of every letter lang/ko.txt uses.

    python3 lang/glyphs.py path/to/Galmuri11.bdf

The fonts: https://github.com/quiple/galmuri (SIL OFL 1.1, fonts/Galmuri-OFL.txt).
The pack test fails on a letter without a glyph; then run this again.
"""
import pathlib
import re
import sys

ROWS = 13
# Blank rows the font leaves above its letters.
LEAD = {"Galmuri9": 0, "Galmuri11": 3}
root = pathlib.Path(__file__).resolve().parent.parent
font = pathlib.Path(sys.argv[1])
words = [l for l in (root / "lang/ko.txt").read_text(encoding="utf-8").splitlines() if not l.startswith("#")]
wanted = set(re.findall(r"[^\x00-\x7f]", "\n".join(words)))
text = font.read_text(encoding="latin-1")
ascent = int(re.search(r"FONT_ASCENT (\d+)", text).group(1))
glyphs = []
for block in re.findall(r"STARTCHAR.*?ENDCHAR", text, re.S):
    code = int(re.search(r"ENCODING (-?\d+)", block).group(1))
    if code < 0 or chr(code) not in wanted:
        continue
    advance = int(re.search(r"DWIDTH (\d+)", block).group(1))
    _, height, left, bottom = map(int, re.search(r"BBX (-?\d+) (-?\d+) (-?\d+) (-?\d+)", block).groups())
    rows = [0] * ROWS
    top = max(ascent - height - bottom - LEAD[font.stem], 0)
    for index, line in enumerate(block.split("BITMAP")[1].split("ENDCHAR")[0].split()):
        rows[top + index] = int(line, 16) << (16 - len(line) * 4) >> left & 0xFFFF
    glyphs.append((chr(code), advance, rows))
missing = wanted - {g[0] for g in glyphs}
if missing:
    sys.exit(f"not in the font: {sorted(missing)}")
lines = [
    "//! Korean letters for the screen's Korean pack ([`crate::lang`]), used on the",
    f"//! computer only: the {font.stem} glyphs (SIL Open Font License 1.1, Lee Minseo; the",
    "//! licence is in `fonts/Galmuri-OFL.txt`) of the letters `lang/ko.txt` uses.",
    "//! Written by `lang/glyphs.py`; the pack test fails on a letter without one.",
    "//! Only the pack carries them to a board.",
    "",
    "use crate::lang::Glyph;",
    "",
    "/// The glyphs, sorted by letter.",
    "#[rustfmt::skip]",
    "pub const SMALL: &[Glyph] = &[",
]
lines += [f"    ('{c}', {a}, [{', '.join(f'0x{r:04x}' for r in rows)}])," for c, a, rows in sorted(glyphs)]
lines.append("];")
(root / "src/hangul.rs").write_text("\n".join(lines) + "\n", encoding="utf-8")
