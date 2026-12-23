"""Measure seven city views in both orders, then record five matched camera passes."""
import gallery
from rockfall import configure_scene
from rockfall_report import require

PACKAGE = "org.rivenfjord.walk"
PLAN = ("fixed","camera","1","10","50","100","rigid")
FILM = ("camera","1","10","50","100")
SHOTS = 80


def install(demo):
    configure_scene(demo,"res://tools/walk_lab.tscn")


def validate(data):
    require(not data["errors"] and data["trial"]=="walk" and data["houses"]==126,"wrong town")
    require(data["pose_pixels"]>=100+data["still_pixels"],"missing joint motion")
    require(data["visible_roots"]==data["moving_roots"]==100,"incomplete wide view or stationary actors")
    require(tuple(row["mode"] for row in data["runs"])==PLAN+PLAN[::-1],"incomplete route")
    for row in data["runs"]:
        mode = row["mode"]
        expected = 100 if mode=="rigid" else (int(mode) if mode.isdecimal() else 0)
        require(row["count"]==expected and row["animated"]==(mode!="rigid"),"incorrect crowd")
        require(row["uploads"]==row["meshes"]==0,"terrain changed during animation")
        frames = row["frames"]
        require(len(frames)==len(row["host"]) and min(frames)>0 and min(row["host"])>=0
                and sum(frames[:-1])<4_000_000<=sum(frames),"incomplete interval")
    return [len(row["frames"]) for row in data["runs"]]


if __name__ == "__main__":
    gallery.suite(__doc__, ("walk",), len(FILM)*SHOTS*2, install, PACKAGE, ["--walk-lab"],
                  "Harbour walkers", validate, timeout=360, configurable_port=True, render_all=True,
                  quit_after=None)
