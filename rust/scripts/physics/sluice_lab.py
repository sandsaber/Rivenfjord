"""Compare sediment schedules, baffle motion and drain reopening."""
import json

import gallery
from rockfall import configure_scene
from rockfall_report import require

MODES = ("open", "held", "lift", "braced")
PACKAGE = "org.rivenfjord.sluicetrial"


def install(demo):
    configure_scene(demo, "res://tools/sluice_lab.tscn")


def validate(data):
    rows = data["live"]
    require(not data["failed"] and len(rows) == 540, "failed run")
    braced = data["trial"] == "braced"
    expected = [] if braced else [348, 419, 420]
    require([c[0] for c in data["checkpoints"]] == expected and
            all(n > 0 and len(h) == 64 for _, n, h in data["checkpoints"]), "missing resume")
    water = rows[0][18]-sum(rows[0][19:21])
    first = swept = removed = collected = 0
    for t, r in enumerate(rows, 1):
        require(len(r) == 29 and r[0] == t and r[1] == (122 if t >= 122 else 0), "wrong timber failure")
        water += r[19]+r[20]
        require(water == r[18] and water > 0 and abs(r[22]) <= abs(r[21]), "water imbalance")
        for i in range(2):
            require(r[6+i]+r[8+i]+r[25+i] == 1344 and 0 <= r[10+i] <= r[6+i]
                    and min(r[8+i], r[25+i]) >= 0, "missing or duplicated grain")
        if r[2] and not first:
            first = t
            require(not braced and 122 < first < 350 and r[16]-r[17] >= 179
                    and r[10]+r[11] > 1344, "early release")
        require(r[2] == first and r[14] >= 0 and (first or not r[14]), "erosion drift")
        swept += r[14]
        require(swept == r[15] and sum(r[25:27]) >= collected, "transport counter")
        collected = sum(r[25:27])
        if t == 420:
            removed = sum(r[8:10])
            require(removed > 0, "excavation missed the deposit")
        require(removed == sum(r[8:10]) and r[24] >= r[23] >= 0 and r[28] > 0, "bad step")
    require((braced and first == collected == 0) or (not braced and first and collected), "bad control")
    return rows[-1][2], rows[-1][25:27], rows[-1][8:10]


def state(r):
    return r[:23]+r[25:28]


def load(root, device):
    runs = {}
    for mode in MODES:
        passes = []
        for film in (False, True):
            folder = root/(device if film else device+"Timing")
            data = json.loads((folder/mode/"trace.json").read_text())
            require(data["trial"] == mode and data["film"] == film, "wrong pass")
            require(data["platform"] == ("macOS" if device == "Mac" else "Android"), "wrong platform")
            validate(data)
            passes.append(data)
        require(passes[0]["checkpoints"] == passes[1]["checkpoints"] and
                list(map(state, passes[0]["live"])) == list(map(state, passes[1]["live"])), "capture drift")
        runs[mode] = passes[0]
    for a, b, stop in [("open", "held", 122), ("lift", "held", 350), ("braced", "lift", 190)]:
        require(list(map(state, runs[a]["live"][:stop])) == list(map(state, runs[b]["live"][:stop])),
                "premature divergence")
    return runs


if __name__ == "__main__":
    gallery.suite(__doc__, MODES, 360, install, PACKAGE, ["--sluice-trial"], "Sluice", validate,
                  timeout=200, configurable_port=True, render_all=True, quit_after=3000)
