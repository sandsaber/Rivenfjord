"""Run one rail crossing with cumulative scene changes and a gate control."""
import argparse
import os
from pathlib import Path

import gallery
from rockfall import configure_scene, export
from rockfall_report import require

PACKAGE = "org.rivenfjord.haul"
OPTIONS = ["--haul-lab"]
MODES = ("empty", "pose", "walk", "cart", "ghost", "gate", "lamp", "collapse", "shadow")
FILMS = ("pose", "walk", "lamp", "collapse")


def install(demo):
    configure_scene(demo, "res://tools/haul_lab.tscn")


def validate(data):
    rows = data["rows"]
    require(not data["failed"] and data["solver"] == "JoltPhysicsDirectSpaceState3D", "invalid run")
    require([r[0] for r in rows] == list(range(1, 601)), "missing tick")
    mode = data["trial"]
    require(mode in MODES, "unknown trial")
    gated = mode in ("gate", "lamp", "collapse", "shadow")
    wagon = mode not in ("empty", "pose", "walk")
    collapsed = mode == "collapse"
    require(all(r[3] for r in rows), "lost footing")
    require(all(r[4] in (0, 4, 8) for r in rows), "unexpected collider")
    for t, foot, cart, _, contact, mask, loads, evictions, *timing in rows:
        band = sum(t >= crossing for crossing in (83, 340, 500))
        require((mask, loads, evictions) == (252 << (2*band), 6+2*band, 2*band), "wrong pages")
        require((foot > 0) == (mode != "empty") and (cart > 0) == wagon, "missing actor")
        if wagon:
            require(abs(cart-foot-1850) <= 2, "miner separated from cart")
        if contact:
            require(abs(cart-(22250 if contact == 8 else 30000)) <= 2, "penetration")
        require((timing[3] > 0) == (collapsed and t in (350, 388)), "wrong cuts")
        require(timing[5] > 0 and min(timing) >= 0, "bad timing")
    for prev, cur in zip(rows, rows[1:]):
        require(all(-1 <= cur[i]-prev[i] <= 41 for i in (1, 2)), "discontinuous motion")
    gate = [r[0] for r in rows if r[4] == 8]
    roof = [r[0] for r in rows if r[4] == 4]
    require(gate == (list(range(159, 251)) if gated else []), "gate contact or release")
    require(roof == (list(range(444, 601)) if collapsed else []), "roof contact")
    if wagon:
        before, after = data["clearance"]
        require(before == [342, 1] and after[0] == 470, "missing clear approach")
        require(abs(after[1]-(1/3 if collapsed else 1)) < .001, "wrong clearance")
        require(abs(rows[-1][2]-(30000 if collapsed else 33900)) <= 2, "wrong destination")
    elif mode != "empty":
        require(abs(rows[-1][1]-32050) <= 2, "miner did not finish")
    return rows[-1][:8], data["clearance"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--godot", default=os.environ.get("GODOT", "godot"))
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--device")
    group.add_argument("--export", action="store_true")
    parser.add_argument("--listen-port", type=int, default=42910)
    parser.add_argument("--trial", choices=MODES)
    parser.add_argument("--film", action="store_true")
    args = parser.parse_args()
    if args.export:
        require(not args.output.exists(), "choose a fresh APK path")
        export(args.godot, args.output, install, PACKAGE, "Haul Road", OPTIONS)
        return
    for mode in [args.trial] if args.trial else (FILMS if args.film else MODES):
        gallery.run(args, mode, MODES, 400, install, PACKAGE, OPTIONS, validate,
                    rendered=True, timeout=300, quit_after=9000)


if __name__ == "__main__":
    main()
