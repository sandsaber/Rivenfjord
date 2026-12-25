"""Run matched tile builds and a two-shaft Underflow replay."""
import gallery
from levels_lab import validate as validate_cascade
from rockfall import configure_scene
from rockfall_report import require

PACKAGE = "org.rivenfjord.consolidation"
MODES = ("reference", "default")
GATE_FRAMES = 132


def install(demo):
    configure_scene(demo, "res://tools/consolidation_lab.tscn")


def validate(data):
    require(not data["failed"] and data["trial"] in MODES, "failed gate comparison")
    faces = data["faces"]
    require(len(faces) == 12 and len(set(faces)) >= 8 and faces[0] == faces[-1]
            and all(len(v) == 64 for v in faces), "invalid gate or collider")
    cascade = dict(data["cascade"], trial="cascade", failed=False, solver=data["solver"])
    validate_cascade(cascade)
    groups = data["groups"]
    require(len(groups) == (0 if data["film"] else 6), "wrong sample count")
    for group, pair in enumerate(groups):
        first = (group + MODES.index(data["trial"])) % 2 == 0
        require([row[0] for row in pair] == [first, not first], "wrong run order")
        for _, frames, (water_us, final) in pair:
            require(len(frames) == 12 and all(0 < build <= interval for build, interval in frames),
                    "invalid gate timing")
            require(water_us > 0 and final == cascade["rows"][-1], "timed cascade mismatch")
    return [len(groups), len(set(faces)), cascade["markers"]["600"]]


if __name__ == "__main__":
    gallery.suite(__doc__, MODES, 2*(GATE_FRAMES+200), install, PACKAGE, ["--consolidation"],
                  "Rivenfjord Stage A", validate, timeout=300, configurable_port=True,
                  render_all=True, quit_after=30000)
