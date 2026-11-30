#!/usr/bin/env python3
"""Builds the fonts 333 Standard carries, from the same OFL sources as the 333 site.

Atkinson Hyperlegible Next (regular and semibold) is the text face: letters that
cannot be mistaken for one another, which matters in addresses and identities.
Fraunces, cut to the digits at weight 560, draws the 333 mark as the site does.
Noto Sans KR is the Korean face (regular keeps every Hangul syllable, semibold the
common 2,350), cut from the variable Noto Sans CJK.

    python3 make-fonts.py SITE_FONTS_DIR NOTO-CJK.ttc
"""
import sys
from fontTools.subset import Options, Subsetter
from fontTools.ttLib import TTCollection, TTFont
from fontTools.varLib import instancer


def plain_options():
    options = Options()
    options.layout_features = ["ccmp", "locl", "kern"]
    options.hinting = False
    options.notdef_outline = True
    options.name_IDs = [1, 2, 4, 6, 13, 14]
    options.drop_tables += ["DSIG", "MVAR", "STAT", "meta"]
    return options


def atkinson(site):
    for weight in ("400", "600"):
        font = TTFont(f"{site}/atkinson-{weight}.woff2")
        font.flavor = None
        font.save(f"Atkinson-{weight}.ttf")


def fraunces(site):
    font = TTFont(f"{site}/fraunces.woff2")
    instance = instancer.instantiateVariableFont(font, {"wght": 560, "opsz": 24, "SOFT": 0, "WONK": 0})
    subsetter = Subsetter(plain_options())
    subsetter.populate(text="0123456789")
    subsetter.subset(instance)
    instance.flavor = None
    instance.save("Fraunces-Mark.ttf")


def ks_x_1001():
    syllables = set()
    for lead in range(0xB0, 0xC9):
        for trail in range(0xA1, 0xFF):
            try:
                syllables.add(ord(bytes([lead, trail]).decode("euc-kr")))
            except UnicodeDecodeError:
                pass
    return syllables


def noto(source):
    punctuation = set(range(0x3000, 0x3040)) | set(range(0x3131, 0x3190)) | {0x2026, 0x00B7, 0x203B}
    for name, weight in {"Regular": 400, "SemiBold": 600}.items():
        font = TTCollection(source).fonts[1]
        instance = instancer.instantiateVariableFont(font, {"wght": weight})
        wanted = set(range(0xAC00, 0xD7A4)) if name == "Regular" else ks_x_1001()
        subsetter = Subsetter(plain_options())
        subsetter.populate(unicodes=sorted(wanted | punctuation))
        subsetter.subset(instance)
        instance.save(f"NotoSansKR-{name}.otf")


if __name__ == "__main__":
    atkinson(sys.argv[1])
    fraunces(sys.argv[1])
    if len(sys.argv) > 2:
        noto(sys.argv[2])
