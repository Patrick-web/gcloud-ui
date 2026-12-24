#!/usr/bin/env python3
"""Cuts the weights the app uses out of the official variable Google Sans Flex file.

  scripts/fonts.py "GoogleSansFlex[ROND,opsz,slnt,wdth,wght].ttf"     needs the fonttools package

The file comes from https://github.com/google/fonts/tree/main/ofl/googlesansflex (SIL Open Font License).
"""
import sys
from pathlib import Path
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

OUT = Path(__file__).resolve().parent.parent / "crates/app/assets/fonts"
FAMILY = "Google Sans Flex"
for weight, style in [(400, "Regular"), (500, "Medium"), (600, "SemiBold"), (700, "Bold")]:
    # 16 is the optical size of the app's normal text.
    font = instantiateVariableFont(TTFont(sys.argv[1]), {"wght": weight, "opsz": 16, "wdth": 100, "ROND": 0, "slnt": 0})
    name = font["name"]
    linked = style in ("Regular", "Bold")
    for i in (16, 17, 21, 22, 25):
        name.removeNames(nameID=i)
    texts = {1: FAMILY if linked else f"{FAMILY} {style}", 2: style if linked else "Regular",
             3: f"GoogleSansFlex-{style}", 4: f"{FAMILY} {style}", 6: f"GoogleSansFlex-{style}", 16: FAMILY, 17: style}
    for i, text in texts.items():
        name.setName(text, i, 3, 1, 0x409)
    font["OS/2"].usWeightClass = weight
    bold = style == "Bold"
    font["OS/2"].fsSelection = (font["OS/2"].fsSelection & ~0x61) | (0x20 if bold else 0x40)
    font["head"].macStyle = 1 if bold else 0
    if "STAT" in font:
        del font["STAT"]
    path = OUT / f"GoogleSansFlex-{style}.ttf"
    font.save(path)
    advance = {font["hmtx"][font.getBestCmap()[ord(c)]][0] for c in "0123456789"}
    print(path.name, path.stat().st_size // 1024, "KB", "digit widths", sorted(advance))
