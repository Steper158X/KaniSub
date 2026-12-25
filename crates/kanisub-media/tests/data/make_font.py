"""Makes box.ttf, a font of one name that no computer has, whose every letter
from a to z is a box: python make_font.py. Requires fontTools."""
import pathlib

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen

pen = TTGlyphPen(None)
pen.moveTo((0, 0))
for corner in [(0, 1000), (1000, 1000), (1000, 0)]:
    pen.lineTo(corner)
pen.closePath()
box = pen.glyph()
font = FontBuilder(1000, isTTF=True)
font.setupGlyphOrder([".notdef", "box"])
font.setupCharacterMap({letter: "box" for letter in range(ord("a"), ord("z") + 1)})
font.setupGlyf({".notdef": box, "box": box})
font.setupHorizontalMetrics({".notdef": (1000, 0), "box": (1000, 0)})
font.setupHorizontalHeader(ascent=1000, descent=0)
font.setupNameTable({"familyName": "KaniSub Box", "styleName": "Regular", "psName": "KaniSubBox"})
font.setupOS2(sTypoAscender=1000, usWinAscent=1000, usWinDescent=0)
font.setupPost()
font.save(pathlib.Path(__file__).parent / "box.ttf")
