"""Measure mass moments and film two successive cuts on a rotating loft."""
import math
import gallery
from rockfall import configure_scene
from rockfall_report import require

PACKAGE = "org.rivenfjord.inertialab"
MODES = ("diagonal", "tensor")
STEPS = 444
CASES = ("cold", "repeat", "notch", "refill", "left", "right", "reload", "back", "front")


def install(demo):
    configure_scene(demo, "res://tools/inertia_lab.tscn")


def box_reference(case):
    # Independent integration of uniform panels in metres. Clip them
    # to the same half-spaces as the two cuts. The notch removes metal.
    panels = [
        ((-3, 2.5, -2.5), (3, 2.75, 2.5), 650),
        ((-3, 5, -2.5), (3, 5.25, 2.5), 650),
        ((-3, 2.75, -2.5), (3, 5, -2.25), 650),
        ((-3, 2.75, -2.25), (-2.75, 5, 2.25), 650),
        ((2.75, 2.75, -2.25), (3, 5, 2.25), 650),
        ((1, 2.75, .75), (2.5, 4.25, 2), 5500),
    ]
    if case == "notch":
        panels.append(((1.625, 4, 1.25), (1.875, 4.25, 1.5), -5500))
    boxes = []
    for low, high, rho in panels:
        lo, hi = list(low), list(high)
        if case == "left":
            hi[0] = min(0, hi[0])
        if case in ("right", "reload", "back", "front"):
            lo[0] = max(0, lo[0])
        if case == "back":
            hi[2] = min(0, hi[2])
        if case == "front":
            lo[2] = max(0, lo[2])
        sides = [b-a for a, b in zip(lo, hi)]
        if min(sides) > 0:
            boxes.append((math.prod(sides)*rho, [(a+b)/2 for a, b in zip(lo, hi)], sides))
    mass = sum(m for m, _, _ in boxes)
    center = [sum(m*p[i] for m, p, _ in boxes)/mass for i in range(3)]
    inertia = [0.]*9
    for m, point, size in boxes:
        r = [a-b for a, b in zip(point, center)]
        for i in range(3):
            for j in range(3):
                value = (-r[i]*r[j] if i != j else
                         sum(r[k]**2+size[k]**2/12 for k in range(3) if k != i))
                inertia[3*i+j] += m*value
    return [mass, *center, *inertia]


def check_frame(name, row):
    expected = box_reference(name)
    require(all(math.isclose(a, b, rel_tol=2e-6, abs_tol=.001) for a, b in zip(expected, row[1:14])),
            "box integral mismatch on "+name)
    tensor, values, axes = row[5:14], row[14:17], row[17:]
    require(min(values) > 0, "nonpositive principal moment")
    for i in range(3):
        for j in range(3):
            entry = sum(axes[3*k+i]*values[k]*axes[3*k+j] for k in range(3))
            require(abs(entry-tensor[3*i+j]) < max(values)*1e-5, "invalid principal frame")


def validate(data):
    require(not data["failed"] and data["trial"] in MODES and data["solver"] == "JoltPhysicsDirectSpaceState3D",
            "inertia audit failed")
    audit = data["audit"]
    require(len(audit) == len(CASES) and all(len(row) == 26 and all(map(math.isfinite, row)) for row in audit),
            "missing moments")
    for name, row in zip(CASES, audit):
        check_frame(name, row)
    require([r[0] for r in audit] == [13440, 13440, 13432, 13440, 6000, 7440, 7440, 3432, 4008],
            "incorrect fragment sample counts")
    require(audit[0] == audit[1] == audit[3] and audit[5] == audit[6], "repeat or reload changed mass frame")
    for parent, first, second in [(0, 4, 5), (6, 7, 8)]:
        for i in [0, 1]:
            require(abs(audit[parent][i]-audit[first][i]-audit[second][i]) < .01, "lost mass or samples")
    if data["film"]:
        require(not data["groups"] and len(data["frames"]) == STEPS//3
                and len(data["errors"]) == 6 and len(data["splits"]) == 2, "missing flight data")
        for index, parts in enumerate(data["frames"]):
            require(len(parts) == 1 + (index >= 44) + (index >= 59)
                    and all(len(p) == 3 and all(map(math.isfinite, p)) for p in parts)
                    and abs(sum(p[2] for p in parts)-audit[0][1]) < .01, "wrong flying mass")
        for (m, a, b, *errors), target in zip(data["splits"], [(0, 4, 5), (6, 7, 8)]):
            require([m, a, b] == [audit[i][1] for i in target] and len(errors) == 4
                    and all(0 <= e < 1e-4 for e in errors), "invalid split handoff")
        require(all(math.isfinite(x) and x >= 0 for x in data["errors"]), "bad inertia readback")
        if data["trial"] == "tensor":
            require(max(data["errors"]) < 1e-5, "Jolt tensor mismatch")
    else:
        require(not data["frames"] and len(data["groups"]) == 6, "missing timings")
        for pair in data["groups"]:
            require(len(pair) == 2, "missing pair")
            for elapsed, rows in pair:
                require(elapsed > 0 and len(rows) == len(CASES)
                        and all(len(r) == 3 and min(r) >= 0 for r in rows), "invalid timings")
            direct, cached = [rows for _, rows in pair]
            require(all(x[1] > 0 and x[2] == 0 for x in direct)
                    and all(x[2] > 0 for x in cached) and cached[1][1] == 0
                    and all(0 < cached[i][1] < direct[i][1] for i in (2, 3, 4, 7))
                    and all(cached[i][1] == direct[i][1] for i in (0, 5, 6, 8)), "wrong cache lifecycle")
    return [data["trial"], len(data["groups"]), [r[0] for r in audit], data["errors"]]


if __name__ == "__main__":
    gallery.suite(__doc__, MODES, 2*STEPS//3, install, PACKAGE, ["--inertia-lab"],
                  "Rotating loft", validate, timeout=240, configurable_port=True, render_all=True,
                  quit_after=5000)
