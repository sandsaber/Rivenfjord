"""Measure the two reactions of the middle castle span during a crossing."""
from math import hypot, isclose

import gallery
import rockfall
from rockfall_report import require

TRIALS = ("intact", "notched", "reload", "light")
PACKAGE = "org.rivenfjord.bridge"
LIMIT = 1_600_000
CARGO = 10_000


def install(demo):
    scene = demo/"tools/portability.tscn"
    scene.write_text(scene.read_text().replace("portability.gd", "bridge_load.gd"))
    rockfall.configure_scene(demo, "res://tools/portability.tscn")


def validate(data):
    intact = data["trial"] == "intact"
    stable = intact or data["trial"] == "light"
    cargo = CARGO//2 if data["trial"] == "light" else CARGO
    require(data["cargo_kg"] == cargo and data["pieces"] == 18, "wrong carriage or arch")
    require(not data["errors"] and len(data["drop"]) == 300, "incomplete crossing")
    require(data["restored"] == (data["trial"] == "reload"), "wrong restore")
    (x, z, left), (u, v, right) = data["seats"]
    require(left > 4 and (right > 4 if intact else 0 < right < 1), "wrong seat geometry")
    length = hypot(u-x, v-z)
    require(8 < length < 10, "wrong bearing spacing")
    dead = data["loads"]
    require(len(dead) == 2 and 176700 < sum(p[2] for p in dead) < 176750, "missing span or rails")
    failure = data["released"]
    require(failure == -1 if stable else 110 < failure < 204, "wrong release")
    require(len(data["steps"]) == (300 if stable else failure+1), "missing reactions")
    max_force = max_moment = 0
    for i, (tick, cart, a, b, pa, pb, tipping) in enumerate(data["steps"]):
        expected = -89.25+8.5*max(0, min(180, i-24))/180
        require(i == tick and abs(cart-expected) < .00001, "wrong cargo position")
        loads = [*dead, (cart, -60, cargo)]
        force = sum(kg*9.81 for _, _, kg in loads)
        moment = sum(kg*9.81*((px-x)*(u-x)+(pz-z)*(v-z))/length for px, pz, kg in loads)
        require(min(a,b) >= 0 and abs(a+b-force) < .1 and abs(b*length-moment) < 10,
                f"unbalanced span at {tick}")
        require(isclose(pa, a/left, abs_tol=.1) and isclose(pb, b/right, abs_tol=.1), "pressure mismatch")
        require(pa < LIMIT and (pb > LIMIT) == (tick == failure), "wrong failure pressure")
        require(abs(tipping-(moment if tick == failure else 0)) < 1, "wrong residual moment")
        max_force = max(max_force, abs(a+b-force))
        max_moment = max(max_moment, abs(b*length-moment))
    require(not any(data["drop"][:len(data["steps"])]), "early fall")
    require(stable or max(data["drop"]) > 3000, "span did not fall")
    return failure, max_force, max_moment


if __name__ == "__main__":
    gallery.suite(__doc__, TRIALS, 300, install, PACKAGE, ["--bridge-load"],
                  "Rivenfjord E4", validate, timeout=180, configurable_port=True,
                  render_all=True, quit_after=5000)
