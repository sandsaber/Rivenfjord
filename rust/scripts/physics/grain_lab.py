"""Dry columns on both sides of a block seam. Validate every tick before timing."""
import gallery
from rockfall import configure_scene
from rockfall_report import require

PACKAGE = "org.rivenfjord.grainlab"
MODES = ("sand", "gravel")
TICKS = 720
SIDE = 96
CASES = [(r, h) for r in (8, 16) for h in (r//2, r, 3*r)]


def install(demo):
    configure_scene(demo, "res://tools/grain_lab.tscn")


def initial(radius, height):
    return [height if (2*x+1-SIDE)**2+(2*z+1-SIDE)**2 <= 4*radius**2 else 0
            for z in range(SIDE) for x in range(SIDE)]


def validate(data):
    require(not data["failed"] and data["seed"] == 73191 and data["trial"] in MODES, "invalid grain replay")
    if data["film"]:
        frames = data["frames"]
        require(len(frames) == TICKS//3 and all(t == 3*i and 0 <= moved <= visits <= 38976
                and 0 <= blocks <= 144 and quiet >= 0
                for i, (t, moved, visits, blocks, quiet) in enumerate(frames)), "invalid capture")
        require(frames[159][1:4] == [0, 0, 0] and frames[159][4] >= 178
                and frames[160][1] == 256 and frames[160][3] > 0, "missing hatch wake")
        return [data["trial"], len(frames), frames[160]]
    require(len(data["cases"]) == len(CASES) and len(data["pairs"]) == 12, "missing grain case")
    for row, (r, h) in zip(data["cases"], CASES):
        n = sum(initial(r, h))
        counts = [n, 0] if data["trial"] == "sand" else [0, n]
        heights = row["profile"]
        require((row["radius"], row["height"]) == (r, h) and len(heights) == SIDE**2
                and all(0 <= v <= h for v in heights) and sum(heights) == n, "pile profile mismatch")
        require(all(heights[i] == 0 for i in range(len(heights))
                    if i%SIDE in (0, SIDE-1) or i//SIDE in (0, SIDE-1)), "pile clipped")
        require(all(row[k][:2] == counts for k in ("initial", "final", "after"))
                and row["initial"][2] == n*(25+h)//2
                and row["initial"][2]-row["final"][2] == row["moves"]
                and row["final"][2] == sum(v*(25+v)//2 for v in heights)
                and row["after"][2] < row["final"][2], "mass, height or void mismatch")
        require(row["wake"][0] == 16 and row["wake"][2] == 4
                and 60 < row["ticks"] <= 3600 and 60 < row["restored"] <= 3600
                and row["checks"] == n*row["ticks"] and 0 < row["visits"] < row["checks"], "bad wake or rest")
    for pair in data["pairs"]:
        require(len(pair) == 2 and all(len(arm) == 3 and min(arm) >= 0 and min(arm[:2]) > 0
                                      for arm in pair) and pair[0][2] > 0, "invalid paired timing")
    return [data["trial"], [row["ticks"] for row in data["cases"]]]


if __name__ == "__main__":
    gallery.suite(__doc__, MODES, 2*TICKS//3, install, PACKAGE, ["--grain-lab"],
                  "Ore chutes", validate, timeout=360, configurable_port=True, render_all=True,
                  quit_after=5000)
