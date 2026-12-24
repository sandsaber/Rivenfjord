"""Paired wet castle and mine replay with a separate collection-only control."""
import gallery
from rockfall import configure_scene
from rockfall_report import require

PACKAGE = "org.rivenfjord.grouping"
MODES = ("independent", "coordinated")
ARMS = ("R", "G", "P", "F", "W", "A", "B", "C")
SCENES = ("castle", "mine", "1x1", "8x1", "64x1", "64x8", "64x64")


def install(demo):
    configure_scene(demo, "res://tools/grouping_lab.tscn")


def validate_trace(rows, scene):
    require(len(rows) == (24 if scene < 2 else 8), "missing tick")
    previous, loose = 1_000_000, 0
    for i, row in enumerate(rows, 1):
        t, edits, moved, free, contacts, clear, holes, flux, water = row
        require(i == t and previous+flux == water and 0 <= water <= 33_000_000, "water ledger")
        require(0 <= contacts <= moved == loose and free >= 0, "fall or contact mismatch")
        require(0 <= holes <= 96 and clear in (0, 1) and (holes > 0) == (flux > 0), "false opening")
        if scene >= 2:
            require(edits == (64 if i <= 6 else 0), "wrong scale control")
        previous, loose = water, free
    if scene < 2:
        require(rows[4][3] > 0 and rows[6][3] > 0 and rows[14][4] > 0 and rows[-1][3] == 0,
                "missing drop, mid-fall reload or landing")
        if scene == 0:
            require(rows[8][6] == 0 and rows[9][5:7] == [1, 42] and rows[18][3] > 0
                    and rows[-1][5:7] == [0, 36], "overlap, second hit or cover failed")
        else:
            require(rows[0][5:7] == [1, 24] and rows[2][6] == rows[9][6] == 0
                    and rows[10][5:7] == [0, 15] and rows[18][5:7] == [1, 57], "bypass failed")


def validate_transient(arms):
    for a, c, t in zip(*(rows for _, rows in arms)):
        require(a[1] <= 65536, "retained path fell back")
        require(a[9] == c[9] == t[9] and a[10] == t[10], "work or retained capacity differs")
        require(not a[12] and not t[12] and (not a[1] or c[10] > t[10]), "history mismatch")


def validate(data, *, modes=MODES, transient=False):
    require(not data["failed"] and data["trial"] in modes, "failed grouping audit")
    if transient:
        require(data.get("arms") == [5, 7, 8], "wrong transient policies")
    if data["film"]:
        require(len(data["frames"]) == 2 and not data["groups"], "incomplete capture")
        for i, (_, frames) in enumerate(data["frames"]):
            validate_trace([f[0] for f in frames], i)
        return [len(f[1]) for f in data["frames"]]
    require(sorted(g[0] for g in data["groups"]) == list(range(6)), "unbalanced orders")
    require(len(data["audit"]) == len(data["cold"]) == 7, "missing reference")
    for i, expected in enumerate(data["audit"]):
        validate_trace(expected, i)
        require(len(data["cold"][i]) == (4 if transient else 8) and min(data["cold"][i]) >= 0, "cold start")
    for _, cpu, draw in data["groups"]:
        require(len(cpu) == 7 and len(draw) == 2, "missing workload")
        for i, arms in enumerate(cpu):
            require(len(arms) == (3 if transient else 8), "missing isolation")
            expected = data["audit"][i]
            for arm, (total, rows) in enumerate(arms):
                require(total > 0 and [r[:9] for r in rows] == expected, "simulation drift")
                require(all(len(r) == 19 and min(r[9:]) >= 0 and r[12] <= r[13] <= r[18]
                            and (r[11] > 0) == (i < 2 and r[0] == 7) for r in rows), "invalid accounting")
                logged = arm == 1 if transient else arm >= 6
                require((sum(r[12] for r in rows) > 0) == logged, "unexpected journal activity")
            if transient:
                validate_transient(arms)
            else:
                for arm in (6, 7):
                    require([r[9] for r in arms[arm][1]] == [r[9] for r in arms[5][1]], "different work")
            if i < 2:
                require(len(draw[i]) == 3, "missing render arm")
                sizes = [f[1] for f in draw[i][0][1]]
                for total, frames in draw[i]:
                    if transient:
                        require(all(len(r) == 5 and 0 <= r[4] <= 1000*(r[2]+1) for r in frames),
                                "tracking outside rendered step")
                    require([f[0] for f in frames] == expected and [f[1] for f in frames] == sizes
                            and all(r[3] >= r[2] > 0 for r in frames)
                            and total >= sum(r[3] for r in frames), "render drift")
    return [len(data["groups"]), [r[-1][8] for r in data["audit"]]]


if __name__ == "__main__":
    gallery.suite(__doc__, MODES, 288, install, PACKAGE, ["--grouping-lab"],
                  "Common ground", validate, timeout=600, configurable_port=True, render_all=True,
                  quit_after=60000)
