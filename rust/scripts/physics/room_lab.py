"""Exercise four support solvers on two instances of one baked harbour room."""
import gallery
from rockfall import configure_scene
from rockfall_report import require

PACKAGE = "org.rivenfjord.roomlab"
MODES = ("full", "tree")
SOLVERS = (*MODES, "repair", "blocks")
STEPS = 444
STATES = [[20448, 0], [18528, 0], [17088, 0], [15168, 0], [0, 13728], [0, 20448], [20436, 0], [20448, 0]]


def install(demo):
    configure_scene(demo, "res://tools/room_lab.tscn")


def validate(data):
    require(not data["failed"] and data["trial"] in MODES and data["solver"] == "JoltPhysicsDirectSpaceState3D",
            "room audit failed")
    require(data["samples"] == STATES[0][0] and data["bytes"] > data["instance_bytes"] > 0
            and min(data["bake_us"], data["load_us"]) > 0, "missing room template")
    groups, drop = data["groups"], data["drop"]
    if data["film"]:
        require(not groups and data["states"] == STATES[:5] and len(drop) == STEPS//3
                and all(abs(y) <= 1 for y in drop[:96]) and 0 < drop[100] < 1000
                and all(abs(y-2500) < 40 for y in drop[-20:]), "incorrect release")
    else:
        require(not drop and data["states"] == STATES and len(groups) == 6, "incomplete run")
        for group in groups:
            require(len(group) == len(SOLVERS), "missing solver")
            for rows in group:
                require([row[5:] for row in rows] == STATES and
                        all(min(r[:2]) > 0 and min(r[2:5]) >= 0 for r in rows), "wrong ownership or timing")
            tree = group[1]
            require(tree[0][4] > 0 and tree[5][2] == tree[0][2]
                    and tree[6][2] == tree[7][2] == 16*16*14
                    and all(0 < row[2] < tree[0][2] for row in tree[1:5]), "missing tile invalidation")
    return [data["trial"], len(groups), data["states"], drop[-1:] or None]


if __name__ == "__main__":
    gallery.suite(__doc__, MODES, 2*STEPS//3, install, PACKAGE, ["--room-lab"],
                  "Harbour room", validate, timeout=240, configurable_port=True, render_all=True,
                  quit_after=5000)
