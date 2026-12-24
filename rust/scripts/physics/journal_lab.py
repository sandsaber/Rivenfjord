"""Run the spatial revision fixture with a delayed publication and normal timing."""
import gallery
from rockfall import configure_scene
from rockfall_report import require

PACKAGE = "org.rivenfjord.journal"
MODES = ("baseline", "journal")
STEPS = 600
ORDERS = ("ABC", "BCA", "CAB", "CBA", "ACB", "BAC")


def install(demo):
    configure_scene(demo, "res://tools/journal_lab.tscn")


def validate(data, orders=None):
    require(data["trial"] in MODES, "unexpected journal mode")
    require(data["solver"] == "JoltPhysicsDirectSpaceState3D" and not data["failed"]
            and data["seed"] == 73191 and data["saved_bytes"] == 18*14*4, "fixture failed")
    require(data["checks"] == [[t, (384, 384, 348, 328, 328, 329)[t], t in (3, 4)]
                               for t in (0, 1, 2, 3, 3, 4, 5, 5)], "cart or occupancy changed")
    require(not any(data[k] for k in ("late", "reload", "repair")), "obsolete pair published")
    require(data["events"] == [[t, n, v] for t, (n, v) in enumerate(
        ((384, 1), (1, 2), (36, 3), (20, 4), (0, 4), (1, 5)))], "double credit or revision")
    if data["trial"] == "journal":
        require(data["changed"] == 442 and len(data["regions"]) == 12*16, "incomplete journal")
    if orders is None:
        orders = ORDERS if data["trial"] == "baseline" else ORDERS[::-1]
    require(len(data["groups"]) == (0 if data["film"] else 6), "wrong timing count")
    for group, order in zip(data["groups"], orders):
        require("".join(row[0] for row in group) == order, "wrong order")
        for _, write, build, busy, cart, total, frames in group:
            require(0 < write+build <= busy <= total and 0 < cart <= total
                    and len(frames) == 5 and min(frames) > 0, "invalid timers")
    return [data["trial"], len(data["groups"]), len(data["checks"])]


if __name__ == "__main__":
    gallery.suite(__doc__, MODES, 2*STEPS//3, install, PACKAGE, ["--journal-lab"],
                  "Edit journal", validate, timeout=180, configurable_port=True, render_all=True,
                  quit_after=3000)
