#!/usr/bin/env python3
"""Makes site/amigo.woff2 out of the console's 8x8 font, for the page's headings.

Only needed if the font changes. Needs fonttools and brotli:
    python3 web/font.py path/to/font8x8/src/legacy.rs web/site/amigo.woff2
The glyphs are the public-domain ones in the font8x8 crate.
"""
import re
import sys

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen

PX = 128  # font units to a pixel, 8 pixels to the em
source, out = sys.argv[1:]
table = open(source).read().split("BASIC_LEGACY: [[u8; 8]; 128] = [")[1].split("];")[0]
rows = re.findall(r"^\s*(NOTHING_TO_DISPLAY|\[.*?\]),", table, re.M)
font = [[int(b, 16) for b in re.findall(r"0x[0-9A-Fa-f]{2}", r)] or [0] * 8 for r in rows]
assert len(font) == 128 and font[ord("!")][0] == 0x18, "not the table this expects"

glyphs, cmap = {".notdef": TTGlyphPen(None).glyph()}, {}
for code in range(32, 127):
    pen = TTGlyphPen(None)
    for y, bits in enumerate(font[code]):
        x = 0
        while x < 8:
            end = x
            while end < 8 and bits >> end & 1:
                end += 1
            if end > x:
                # One box for each run of pixels; the baseline is under row 6.
                box = [(x, 7 - y), (end, 7 - y), (end, 6 - y), (x, 6 - y)]
                pen.moveTo(tuple(v * PX for v in box[0]))
                for p in box[1:]:
                    pen.lineTo(tuple(v * PX for v in p))
                pen.closePath()
            x = end + 1
    name = f"c{code}"
    glyphs[name], cmap[code] = pen.glyph(), name

fb = FontBuilder(8 * PX, isTTF=True)
fb.setupGlyphOrder(list(glyphs))
fb.setupCharacterMap(cmap)
fb.setupGlyf(glyphs)
fb.setupHorizontalMetrics({g: (8 * PX, getattr(glyphs[g], "xMin", 0)) for g in glyphs})
fb.setupHorizontalHeader(ascent=7 * PX, descent=-PX)
fb.setupNameTable({"familyName": "Amigo 8x8", "styleName": "Regular"})
fb.setupOS2(sTypoAscender=7 * PX, sTypoDescender=-PX, usWinAscent=7 * PX, usWinDescent=PX)
fb.setupPost()
fb.font.flavor = "woff2"
fb.save(out)
