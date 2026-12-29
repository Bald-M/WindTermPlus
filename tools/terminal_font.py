#!/usr/bin/env python3
"""Extract the text of WindTerm's terminal font, Roboto Mono 3.000 from Nerd Fonts.

Usage: python3 -B tools/terminal_font.py path/to/RobotoMonoNerdFont-Regular.ttf \\
    assets/fonts/RobotoMono-Regular.ttf assets/fonts/RobotoMono-Terminal.ttf

Requires fontTools. It keeps the characters of the bundled Roboto Mono plus the
box-drawing and block elements and the brackets of common prompts, and leaves out
the icons. Core Text aligns small
sizes vertically by "X", "o" and U+FFFD, so the glyphs keep their names.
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
    # then moves some box-drawing characters by one unit.
    font = TTFont(source, recalcTimestamp=False, recalcBBoxes=False)
    worker = subset.Subsetter(options)
    worker.populate(
        unicodes=[
            *TTFont(bundled).getBestCmap(),
            0x2215,
            *range(0x2500, 0x25A0),
            0x2630,
            *range(0x276C, 0x2772),
        ]
    )
    worker.subset(font)
    font.save(target)


if __name__ == "__main__":
    main()
