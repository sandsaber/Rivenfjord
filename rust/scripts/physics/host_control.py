"""Record the Godot/Jolt control for the independent Rust host."""
import gallery
from rockfall import configure_scene
from rockfall_report import require

PACKAGE = "org.rivenfjord.hostcontrol"


def install(demo):
    (demo/"tools/host_control.tscn").write_text(
        '[gd_scene load_steps=2 format=3]\n'
        '[ext_resource type="Script" path="res://tools/host_control.gd" id="1"]\n'
        '[node name="HostControl" type="Node3D"]\nscript = ExtResource("1")\n')
    configure_scene(demo, "res://tools/host_control.tscn")


def validate(data):
    require(not data["failed"] and data["solver"] == "JoltPhysicsDirectSpaceState3D", "invalid control")
    rows = data["states"]
    require([r["count"] for r in rows] == [384, 384, 348, 328, 328, 329, 329], "wall occupancy")
    require([i for i, r in enumerate(rows) if r["clear"]] == [3, 4], "cart clearance")
    require(rows[5] == rows[6] and rows[3] == rows[4], "unexpected reload or no-op")
    return [len(r["mesh"]) // 18 for r in rows]


if __name__ == "__main__":
    gallery.suite(__doc__, ("control",), 400, install, PACKAGE, ["--host-control"],
                  "Host control", validate, timeout=180, configurable_port=True, render_all=True,
                  quit_after=3000)
