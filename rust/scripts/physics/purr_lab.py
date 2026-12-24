"""Replay PurrHash and exact page sharing on edited harbour panels."""
import gallery
from rockfall import configure_scene
from rockfall_report import require

PACKAGE = "org.rivenfjord.purrlab"
MODES = ("private", "adaptive")
METHODS = ("private", "direct", "standard", "murmur", "xxh3", "scalar", "purr", "adaptive")
CASES = ("small", "twins", "mixed", "varied", "burst", "eager")
TICKS = (0, 39, 81, 120, 165, 216, 267, 318, 372, 414)
STEPS = 456


def install(demo):
    configure_scene(demo, "res://tools/purr_lab.tscn")


def validate_states(data):
    states = data["states"]
    require(not data["groups"] and [s[0] for s in states] == list(TICKS), "missing capture")
    private = data["trial"] == "private"
    for i, (_, counts, n, unique, raw, shared, keys, merged) in enumerate(states):
        require(len(counts) == 5 and 0 <= unique <= n and 0 <= shared <= raw and min(keys, merged) >= 0,
                "invalid page totals")
        if private:
            require((n, raw, 0, 0) == (unique, shared, keys, merged), "control unexpectedly shared")
        if i in (0, 9):
            require(counts == [4096]*5 and n == 0 and raw == 0, "failed reset")
        if 3 <= i <= 8:
            require(counts[:2]+counts[3:] == [2568]*4, "peer changed")
            if i in (3, 6, 8):
                require(counts[2] == 2568 and n == 15 and raw == 61440, "invalid crest")
                if not private:
                    require(unique == 3 and shared == 12288 and 0 < keys < raw-shared,
                            "equivalent edits did not converge")
            else:
                require(counts[2] == (2464 if i == 5 else 2144), "lost private cut or paint")
                if not private:
                    require(3 < unique < n and shared < raw, "failed copy on write")


def validate_groups(data):
    require(not data["states"] and len(data["groups"]) == 6, "missing benchmark")
    for group in data["groups"]:
        require(len(group) == len(CASES), "missing case")
        for name, runs in zip(CASES, group):
            require(len(runs) == len(METHODS), "missing strategy")
            for k, rows in enumerate(runs):
                require(len(rows) == 3 and all(len(r) == 10 and min(r[:9]) >= 0 and r[0] >= r[1]
                                              for r in rows), "invalid query")
                if k:
                    require([r[2:4] for r in rows] == [r[2:4] for r in runs[1]], "sharing mismatch")
                if name in ("twins", "mixed") and k:
                    require(rows[1][3] < runs[0][1][3], "no sharing on repeated content")
                if METHODS[k] in ("purr", "scalar"):
                    require(0 < rows[0][4] and rows[2][4] == 0 and rows[2][7] > 0, "cold or idle key error")
                if METHODS[k] == "adaptive":
                    require(all(r[9] == (name == "small") for r in rows), "unexpected adaptive path")
                require(rows[1][2:4] == rows[2][2:4], "idle lookup changed storage")


def validate(data):
    require(not data["failed"] and data["trial"] in MODES, "page audit failed")
    if data["film"]:
        validate_states(data)
    else:
        validate_groups(data)
    return [data["trial"], len(data["groups"]), [s[3] for s in data["states"]]]


if __name__ == "__main__":
    gallery.suite(__doc__, MODES, 2*STEPS//3, install, PACKAGE, ["--purr-lab"],
                  "PurrHash", validate, timeout=240, configurable_port=True, render_all=True,
                  quit_after=60000)
