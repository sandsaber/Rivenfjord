"""Compare cached dense and compact voxel templates in the same five towers."""
import gallery
from rockfall import configure_scene
from rockfall_report import require

PACKAGE = "org.rivenfjord.probe95"
TRIALS = ("dense", "shared")
FRAMES = 264
TOWERS = ("Raven", "Beacon", "Crown", "Salt", "Watch")


def install(demo):
    configure_scene(demo, "res://tools/tower_storage.tscn")


def size(stats):
    return sum(stats[name+"_bytes"] for name in ("dense", "index", "block", "table", "edit"))


def validate(data):
    shared = data["trial"] == "shared"
    parts = data["parts"]
    require(data["trial"] in TRIALS and not data["errors"] and len(parts) == 55 and
            all(t in parts and t+"Base" in parts and t+"Stairs" in parts for t in TOWERS), "missing tower")
    sources = {}
    for name, (payload, solids, digest) in parts.items():
        require(name.startswith(TOWERS) and payload > 2*solids > 0 and len(digest) == 64, "invalid field")
        require(sources.setdefault(digest, payload) == payload, "inconsistent template")
    require(len(sources) == 22 and len(sources)+data["hits"] == len(parts), "incorrect cache count")
    require([(r["name"], r["tick"]) for r in data["stages"]] ==
            [("intact", 0), ("first", 48), ("second", 138), ("reload", 212)], "incomplete timeline")
    original, first, second, reload = data["stages"]
    base = original["live"]
    logical = sum(sources.values())
    require(size(base) < logical*.5 if shared else size(base) == logical, "unexpected template bytes")
    for row in data["stages"]:
        live, held = row["live"], row["held"]
        for stats in (live, held):
            require(stats["templates"] == len(sources) and stats["logical_bytes"] == logical and
                    all(isinstance(value, int) and value >= 0 for value in stats.values()) and
                    all(stats[key] == base[key] for key in ("dense_bytes", "index_bytes", "block_bytes")),
                    "source storage changed")
            require((stats["index_bytes"] > 0) == shared and (stats["block_bytes"] > 0) == shared
                    and stats["block_bytes"] % 16 == 0 and stats["index_bytes"] % 2 == 0, "missing dictionary")
        require(not row["changed_sources"] and row["total"] == parts["Raven"][1], "ownership changed")
        require(size(held) >= size(live), "invalid snapshot accounting")
    require(original["wall"] == original["total"] and not original["fragments"] and base["pages"] == 0
            and first["live"] == first["held"] and first["live"]["pages"] > 0
            and size(second["held"]) > size(second["live"]), "wrong page sharing")
    require(original["wall"] > first["wall"] > second["wall"] > 0
            and len(second["fragments"]) > len(first["fragments"]) > 0 and
            second["fragments"][:len(first["fragments"])] == first["fragments"], "missing second cut")
    require(all(row["previous"] == first["delta"] for row in (first, second, reload)) and
            all(first[key] == reload[key] for key in ("wall", "delta", "fragments")), "snapshot mismatch")
    require(len(data["impacts"]) == 2 and data["impacts"][0]["distance"] > 1.32*24
            and data["impacts"][1]["distance"] < 1.48*24, "incorrect viewing distance")
    if not data["film"]:
        require(len(data["costs"]) == 32, "missing edit benchmark")
    return [size(row["held"]) for row in data["stages"]]


def compare(dense, shared):
    require(dense["trial"] == "dense" and shared["trial"] == "shared" and
            dense["revision"] == shared["revision"] and dense["parts"] == shared["parts"], "different inputs")
    before, after = validate(dense), validate(shared)
    for a, b in zip(dense["stages"], shared["stages"]):
        require(all(a[key] == b[key] for key in ("previous", "wall", "delta", "fragments")), "different edits")
        for group in ("live", "held"):
            require(all(a[group][k] == b[group][k] for k in ("pages", "table_bytes", "edit_bytes")),
                    "different override pages")
    require(all(x-y == before[0]-after[0] for x, y in zip(before, after)), "savings lost after edit")
    return before, after


if __name__ == "__main__":
    gallery.suite(__doc__, TRIALS, FRAMES, install, PACKAGE, ["--storage-audit"], "Rivenfjord 9.5", validate)
