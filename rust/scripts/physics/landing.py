"""Drop an assembled span onto two static bearings in fresh Godot processes."""
import math

import gallery
from rockfall import configure_scene
from rockfall_report import require

PACKAGE = "org.rivenfjord.probe93"
TRIALS = ("legacy", "soft", "hard", "timber", "brick", "mortar", "weak")
FRAMES = 210


def install(demo):
    configure_scene(demo, "res://tools/landing.tscn")


def validate(data):
    mode = data["trial"]
    brick = mode in ("brick", "mortar")
    gap = .03 if mode in ("soft", "mortar") else 2.25 if mode in ("hard", "legacy") else .35
    mass = 28000 if brick else 10400
    require(mode in TRIALS and not data["errors"] and data["solver"] == "JoltPhysicsDirectSpaceState3D",
            "invalid fixture")
    require(data["material"] == (3 if brick else 2) and math.isclose(data["gap"], gap), "wrong drop")
    require(data["samples"] == data["restored_samples"] == 8192
            and data["restored_mass"] == data["initial_mass"] == mass, "ownership mismatch")
    heights = data["heights"]
    require(len(heights) == FRAMES and all(len(row) == 4 and all(math.isfinite(h) for h in row)
                                          for row in heights), "incomplete capture")
    require(all(abs(h-5.5-gap) < .001 for h in heights[0]), "wrong initial height")
    require(len(data["events"]) == 1, "expected exactly one landing")
    hit = data["events"][0]
    a, b = hit["beds"]
    require(0 < hit["tick"] < FRAMES and hit["mass"] == mass and len(hit["points"]) == 2
            and min(hit["points"]) > 0 and abs(a+3) < .4 and abs(b-3) < .4, "missing bearing")
    require(hit["before"] > .5 and hit["after"] < hit["before"], "no braking")
    work = .5*mass*(hit["before"]**2 - max(hit["after"], 0)**2)
    require(math.isclose(work, hit["work_j"], rel_tol=1e-5), "contact work mismatch")
    left, right = hit["reactions_n"]
    require(min(left, right) > 0 and math.isclose(left+right, work/.125, rel_tol=1e-5)
            and abs(left*a+right*b) < 1., "unbalanced reactions")
    ratios = []
    for i, x in enumerate((-2, 0, 2)):
        moment = left*max(x-a, 0) + right*max(x-b, 0) - (left+right)*(x+4)**2/16
        cap = (190000 if brick else 700000)/3 * (.15 if mode == "weak" and i == 0 else 1.)
        require(abs(hit["moments_nm"][i]-moment) < 1.
                and abs(hit["capacities_nm"][i]-cap) < .1, "joint calculation mismatch")
        ratios.append(abs(moment)/cap)
    peak = max(range(3), key=ratios.__getitem__)
    require(hit["peak"] == peak and hit["failed"] == (peak if ratios[peak] > 1 else -1), "wrong joint")
    changes = data["changes"]
    require(changes[0] == [0, [0, 1, 2]] and changes[-1][1] == data["restored"], "reload changed topology")
    for (t, old), (u, new) in zip(changes, changes[1:]):
        require(t < u < FRAMES and set(new) < set(old), "invalid split sequence")
    if mode in ("timber", "soft", "mortar"):
        require(len(changes) == 1 and hit["failed"] == -1 and min(heights[-1]) > 5.4, "unexpected fracture")
    else:
        expected = [1] if mode == "legacy" else [1, 2] if mode == "weak" else [0, 2]
        require(len(changes) >= 2 and changes[1][1] == expected
                and 0 <= changes[1][0]-hit["tick"] <= 1, "wrong first separation")
        require(min(heights[-1]) < 4., "no visible fall")
    return dict(tick=hit["tick"], work_j=round(work, 1), ratios=[round(r, 4) for r in ratios],
                first=changes[1][1] if len(changes) > 1 else None)


if __name__ == "__main__":
    gallery.suite(__doc__, TRIALS, FRAMES, install, PACKAGE, ["--landing-audit"], "Rivenfjord 9.3", validate)
