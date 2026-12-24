"""Compare independent wall updates with one journal for mesh, collision and support."""
import random

import gallery
from journal_lab import MODES, ORDERS
from journal_report import audit
from rockfall import configure_scene
from rockfall_report import require

PACKAGE = "org.rivenfjord.patchlab"
STEPS = 780


def install(demo):
    configure_scene(demo, "res://tools/patch_lab.tscn")


def validate(data):
    shared = data["trial"] == "journal"
    rng = random.Random(73191)
    orders = list(ORDERS)
    for _ in range(1+int(shared)):
        rng.shuffle(orders)
    audit(data, orders, 15)
    a = 0 if shared else 1
    counts = [[0, 0, 0], [1, a, 0], [2, 1+a, 1], [3, 2+a, 2],
              [3, 2+a, 2], [3, 2+a, 2], [4+a, 3+2*a, 3], [4+2*a, 3+3*a, 3+a]]
    require(data["support"] == [[t, [384 if t < 3 else 328, int(t == 5), int(t == 5)], count]
                                for (t, _, _), count in zip(data["checks"], counts)],
            "support mismatch or unexpected work")
    require(data["footing"] == [[[0, 307, 2], False], [[307, 1, 1], False]],
            "losing or replacing the last footing did not propagate")
    arms = "" if data["film"] else "ABC"+"".join(orders)
    require(data["work"] == [[arm, [4, 3 if arm == "C" else 4, 3], [328, 1, 1]] for arm in arms],
            "unexpected number of mesh, collider or support builds")
    return [data["trial"], len(data["groups"]), data["footing"]]


if __name__ == "__main__":
    gallery.suite(__doc__, MODES, 2*STEPS//3, install, PACKAGE, ["--patch-lab"],
                  "Shared wall updates", validate, timeout=180, configurable_port=True,
                  render_all=True, quit_after=3000)
