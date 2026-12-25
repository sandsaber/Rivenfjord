"""Render the README timing charts from the recorded C6 samples."""
import csv
from pathlib import Path
from statistics import median

ROOT = Path(__file__).resolve().parents[3]
DATA = ROOT / "research/c6-rollout/measurements.csv"
OUTPUT = ROOT / "doc/source/images/performance/engine-defaults.svg"


def render(*, mobile=False):
    with DATA.open(newline="") as stream:
        samples = list(csv.DictReader(stream))
    width, height = (500, 989) if mobile else (1000, 526)
    parts = [f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" '
             f'viewBox="0 0 {width} {height}" role="img" aria-labelledby="title description">',
             '<title id="title">CPU time before and after C6</title>',
             '<desc id="description">Median milliseconds for 480 mine ticks and 17 tower edits. '
             'Each panel has its own scale. Shorter bars mean less time.</desc>',
             f'<rect width="{width}" height="{height}" rx="14" fill="#0b222a"/>',
             '<g font-family="system-ui, sans-serif" fill="#ecf7f6">']

    def label(x, y, text, size, colour="#ecf7f6", weight=500):
        parts.append(f'<text x="{x}" y="{y}" fill="{colour}" font-size="{size}" '
                     f'font-weight="{weight}">{text}</text>')

    muted, gold, mint = "#bed2d5", "#ffcb81", "#66e3c9"
    label(32, 45, "CPU time per sequence", 30, weight=700)
    if mobile:
        parts.append('<g transform="translate(-686 43)">')
    for x, name, colour in [(718, "Before", gold), (859, "After", mint)]:
        parts.append(f'<rect x="{x}" y="29" width="21" height="12" rx="3" fill="{colour}"/>')
        label(x+30, 43, name, 20, colour, 650)
    if mobile:
        parts.append('</g>')
    else:
        parts.append('<path d="M32 68H968M500 94V454" stroke="#37535b"/>')
    for col, (title, units, maximum) in enumerate([
        ("Mine simulation", "480 ticks", 125), ("Tower edits", "17 cuts and repairs with mesh rebuilds", 80)
    ]):
        x = 32 if mobile else 32 + col*500
        if mobile:
            parts.append(f'<g transform="translate(0 {43+col*403})">')
        label(x, 112, title, 26, weight=700)
        label(x, 141, units, 19, muted)
        for i, (device, name) in enumerate([("Mac", "Mac M5 Pro"), ("A16", "Galaxy A16"),
                                             ("S26", "Galaxy S26 Ultra")]):
            y = 188 + 103*i
            label(x, y, name, 20, weight=650)
            for k, (build, colour) in enumerate([("old", gold), ("new", mint)]):
                group = [r for r in samples if r["device"] == device and r["build"] == build]
                if len({(r["pass"], r["run"]) for r in group}) != 12 or len(group) != 12:
                    raise ValueError(f"Incomplete series for {device} {build}")
                ms = median(int(r["edit_rebuild_us"]) if col else
                            int(r["ordinary_ticks_us"])+int(r["brush_ticks_us"]) for r in group)/1000
                width = ms * 320/maximum
                if width > 320:
                    raise ValueError("Adjust the plot scale")
                top = y+13+26*k
                parts.append(f'<rect x="{x}" y="{top}" width="{width:.2f}" height="15" '
                             f'rx="3" fill="{colour}"/>')
                label(x+round(width)+9, top+14, f"{ms:.2f} ms", 18, colour, 650)
        if mobile:
            parts.append('</g>')
    if mobile:
        label(32, 937, "Median of 12 runs per build. Lower is faster.", 18, muted)
        label(32, 966, "Separate scales. Rendering excluded.", 18, muted)
    else:
        label(32, 497, "Median of 12 runs per build   /   Lower is faster   /   Separate scales   /   Rendering excluded", 19, muted)
    return "\n".join([*parts, "</g>", "</svg>", ""])


if __name__ == "__main__":
    OUTPUT.write_text(render(), encoding="utf-8")
    OUTPUT.with_name("engine-defaults-mobile.svg").write_text(render(mobile=True), encoding="utf-8")
