"""Run the flooded deck experiment and record its local Jolt replay."""
import gallery
from rockfall import configure_scene
from rockfall_report import require

PACKAGE = "org.rivenfjord.wetdeck"
MODES = ("pinned", "pine", "oak")
STEPS = 540


def install(demo):
    configure_scene(demo, "res://tools/wet_deck_lab.tscn")


def validate_live(rows, mode):
    require(len(rows) == STEPS, "incomplete run")
    oak = mode == "oak"
    failure = 143 if oak else 122
    water = rows[0][0][18]-sum(rows[0][0][19:21])
    require(water > 0, "missing initial water")
    first = swept = removed = collected = 0
    for t, (r, x, y, fx, fy, host, dt) in enumerate(rows, 1):
        require(len(r) == 27 and r[0] == t and r[1] == (failure if t >= failure else 0)
                and r[4:6] == ([9357, 216000] if oak else [5153, 144000]), "wrong beam")
        require(r[3] == min(max(0, t-96), failure-96)*200, "wrong ramp")
        water += r[19]+r[20]
        require(water == r[18] and water >= 0 and abs(r[22]) <= abs(r[21]), "water ledger")
        for i in range(2):
            require(r[6+i]+r[8+i]+r[25+i] == 1344 and 0 <= r[10+i] <= r[6+i],
                    "lost or duplicated grain")
        if t < failure:
            require((x, y, fx, fy) == (3500, 1875, 0, 0) and sum(r[10:13]) == 0, "early collapse")
        if r[2] and not first:
            first = t
            require(mode != "pinned" and failure < t < 420 and r[16]-r[17] >= 179
                    and sum(r[10:12]) > 1344, "unjustified release")
        require(r[2] == first and r[14] >= 0 and (first or not r[14]), "unreported erosion")
        swept += r[14]
        require(swept == r[15] and sum(r[25:]) >= collected, "transport counter")
        collected = sum(r[25:])
        if t == 420:
            removed = sum(r[8:10])
            require(removed > 0, "no bypass excavation")
        require(removed == sum(r[8:10]) and r[24] >= r[23] >= 0 and host > 0 and dt > 0,
                "unexpected excavation or missing timer")
    require((mode == "pinned" and not first and not collected)
            or (mode != "pinned" and first and sum(rows[418][0][25:]) > 0), "failed control")
    require(max(abs(r[3]) for r in rows) > 0 and max(r[4] for r in rows) > 0
            and min(r[2] for r in rows) < 1000, "no rigid interaction")


def validate(data):
    require(not data["failed"] and data["trial"] in MODES and
            data["solver"] == "JoltPhysicsDirectSpaceState3D", "invalid wet deck")
    validate_live(data["live"], data["trial"])
    if data["film"]:
        require(not data["groups"] and not data["controls"], "capture affected timing")
    else:
        require(data["replay"] and len(data["controls"]) == 12 and len(data["groups"]) == 4,
                "missing controls or checkpoint")
        for i, (oak, wet, support, failure, force, capacity, mass, bed) in enumerate(data["controls"]):
            require((oak, wet, support) == (i >= 6, i % 6 >= 3, i % 3), "control order")
            expected = (133, 122, 157, 143)[i//3]
            require(capacity == (7224, 5153, 12138, 9357)[i//3] and mass ==
                    (120000, 144000, 180000, 216000)[i//3], "changed timber profile")
            require((not support and expected == failure and force-200 < capacity <= force and bed > 2600)
                    or (support and failure == force == bed == 0), "support control failed")
        for order, runs in data["groups"]:
            require(sorted(order) == [0, 1, 2] and len(runs) == 3 and
                    all(len(r) == 10 and min(r[:4]) > 0 for r in runs), "missing timing")
            require(runs[1][4:] == runs[2][4:] and not runs[0][5] and runs[2][5] > 0,
                    "schedules changed the answer")
    return [data["trial"], len(data["groups"]), data["live"][-1][0][1:3]]


if __name__ == "__main__":
    gallery.suite(__doc__, MODES, 2*STEPS//3, install, PACKAGE, ["--wet-deck"],
                  "The flooded deck", validate, timeout=360, configurable_port=True, render_all=True,
                  quit_after=30000)
