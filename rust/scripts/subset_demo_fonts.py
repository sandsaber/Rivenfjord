"""Rebuild the demo's Japanese and Simplified Chinese fallback fonts."""
import argparse
from pathlib import Path
import re

from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

ROOT = Path(__file__).resolve().parents[1] / "demo" / "i18n"


def build(source, locale, family):
    # The language picker is visible in every locale. Include its native label.
    text = (ROOT / f"{locale}.gd").read_text(encoding="utf-8")
    text += "日本語" if locale == "ja" else "简体中文"
    glyphs = set(map(ord, re.findall(r"[\u3000-\u9fff\uff00-\uffef]", text)))
    font = TTFont(source, recalcTimestamp=False)
    subsetter = subset.Subsetter()
    subsetter.populate(unicodes=glyphs)
    subsetter.subset(font)
    instantiateVariableFont(font, {"wght": 500}, inplace=True)
    missing = glyphs.difference(font.getBestCmap())
    if missing:
        raise ValueError(f"{locale} missing characters: {sorted(map(chr, missing))}")
    for name in font["name"].names:
        if name.nameID in (1, 3, 4, 6, 16):
            name.string = family.replace(" ", "") if name.nameID == 6 else family
        elif name.nameID in (2, 17):
            name.string = "Regular"
    font.save(ROOT / f"{locale}.ttf")
    print(locale, len(glyphs), "characters")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("jp", type=Path)
    parser.add_argument("sc", type=Path)
    args = parser.parse_args()
    build(args.jp, "ja", "Rivenfjord JP")
    build(args.sc, "zh_CN", "Rivenfjord SC")
