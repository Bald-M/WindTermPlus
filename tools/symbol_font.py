#!/usr/bin/env python3
"""Extract the characters that Roboto Mono lacks from WindTerm's Fira Code.

Usage: python3 -B tools/symbol_font.py path/to/FiraCode-Retina.ttf \\
    assets/fonts/RobotoMono-Regular.ttf assets/fonts/FiraCode-Symbols.ttf

Requires fontTools. WindTerm's themes name Fira Code after Roboto Mono, so it
supplies arrows, math and other symbols. Core Text aligns small sizes vertically
by "X" and "o", so those glyphs stay.
"""
import sys

from fontTools import subset
from fontTools.ttLib import TTFont


def main() -> None:
    source, bundled, target = sys.argv[1:]
    options = subset.Options(
        layout_features=[],
        hinting=False,
        glyph_names=True,
        name_IDs=[0, 1, 2, 5, 13, 14],
    )
    options.drop_tables += ["FFTM", "GDEF", "GPOS", "GSUB", "gasp"]
    # Recalculating the bounds clears a flag of the side bearings, and Core Text
    # then moves some outlines by one unit.
    font = TTFont(source, recalcTimestamp=False, recalcBBoxes=False)
    known = TTFont(bundled).getBestCmap()
    symbols = [c for c in font.getBestCmap() if c not in known and not 0xE000 <= c < 0xF900]
    worker = subset.Subsetter(options)
    worker.populate(unicodes=symbols, glyphs=[font.getBestCmap()[ord(c)] for c in "Xo"])
    worker.subset(font)
    font.save(target)


if __name__ == "__main__":
    main()
