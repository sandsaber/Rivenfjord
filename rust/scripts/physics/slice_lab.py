"""Compare oblique splitting, cut reduction and seeded graph Voronoi on Jolt."""
import gallery
from rockfall import configure_scene
from rockfall_report import require

PACKAGE = "org.rivenfjord.slicelab"
TRIALS = ("oblique", "compact", "voronoi")
CUTS = [("star", 0), ("slashes", 0), ("slashes", 1), ("beam", 0)]


def install(demo):
    configure_scene(demo, "res://tools/slice_lab.tscn")


def validate(data):
    require(not data["errors"] and data["trial"] in TRIALS, "bad slice run")
    require(data["solver"] == "JoltPhysicsDirectSpaceState3D", "wrong solver")
    require(len(data["runs"]) == (1 if data["film"] else 6), "wrong repetition count")
    for run in data["runs"]:
        require([(row["case"], row["stroke"]) for row in run] == CUTS, "incomplete cut sequence")
        for r in run:
            require(r["before"] == r["wall"] + sum(r["sizes"]) and 0 < r["wall"] < r["before"],
                    "lost or duplicated material")
            require(r["us"] > 0 and r["triangles"] > r["interior"] > 0 and
                    1 < r["pieces"] <= len(r["sizes"]) == len(r["fragments"]), "missing pieces")
    return [r["triangles"] for r in data["runs"][0]]


if __name__ == "__main__":
    gallery.suite(__doc__, TRIALS, 540, install, PACKAGE, ["--slice-lab"], "Slice Lab", validate,
                  timeout=240, configurable_port=True)
