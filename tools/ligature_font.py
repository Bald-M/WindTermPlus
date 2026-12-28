#!/usr/bin/env python3
"""Extract the glyphs of WindTerm's Roboto Mono that the bundled release lacks or draws differently.

Usage: python3 -B tools/ligature_font.py path/to/RobotoMono.ttf assets/fonts/RobotoMono-Ligatures.ttf

Requires fontTools. The last 37 glyphs are lig.1 to lig.37. The layout tables are
dropped because app/ui/core_text.rs applies the substitutions. Core Text aligns
small sizes vertically by a few reference glyphs, found by comparing its output
with the full font: "X", "o" and U+FFFD have to stay, with their names.
"""
import sys

from fontTools import subset
from fontTools.ttLib import TTFont


# These have other outlines in the bundled release.
REVISED = "¼½¾–—―⅛⅜⅝⅞≤≥"


def main() -> None:
    source, target = sys.argv[1:]
    ligatures = [f"lig.{i}" for i in range(1, 38)]
    options = subset.Options(
        layout_features=[],
        hinting=False,
        glyph_names=True,
        name_IDs=[0, 1, 2, 5, 13, 14],
    )
    options.drop_tables += ["FFTM", "GDEF", "GPOS", "GSUB", "gasp"]
    font = TTFont(source, recalcTimestamp=False)
    worker = subset.Subsetter(options)
    worker.populate(glyphs=["X", "o", "uniFFFD", *ligatures], text=REVISED)
    worker.subset(font)
    if font.getGlyphOrder()[-37:] != ligatures:
        raise SystemExit("The glyph order changed.")
    font.save(target)


if __name__ == "__main__":
    main()
