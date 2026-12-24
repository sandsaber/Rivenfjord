"""Audit wet cell resolution around a sill, three falls and a mined opening."""
import base64
import struct

import gallery
from rockfall import configure_scene
from rockfall_report import require

PACKAGE = "org.rivenfjord.gridlab"
MODES = ("uniform", "adaptive")
STEPS = 1800
WIDTH, HEIGHT = 32, 48
CELLS = WIDTH*HEIGHT
PHASES = {"falls": (0, 360), "settling": (360, 1200), "breach": (1200, STEPS)}


def install(demo):
    configure_scene(demo, "res://tools/grid_lab.tscn")


def decode(row):
    return struct.unpack(f"<{CELLS}i", base64.b64decode(row[3], validate=True)), base64.b64decode(row[4], validate=True)


def validate(data):
    require(data["trial"] in MODES and not data["failed"] and not data["errors"]
            and data["steps"] == STEPS, "invalid scene or clock")
    for key in ("times", "grid_us", "water_us"):
        require(len(data[key]) == STEPS and min(data[key]) > 0, "missing timings")
    cuts = [(51, 0), (105, 21), (150, 21), (195, 39), (240, 39), (285, 57), (320, 57), (370, 71)]
    require(data["events"] == [[1170+30*i, "wall", n, holes] for i, (n, holes) in enumerate(cuts)],
            "different breach")
    require(data["peak_error"] == 0 and len(data["spill"]) == 3 and min(data["spill"]) > 0
            and 0 < data["arrival"] < STEPS, "invalid volume or dry downstream gauge")
    require([r[0] for r in data["rows"]] == [*range(0, STEPS, 6), STEPS-1], "missing samples")
    walls = base64.b64decode(data["walls"], validate=True)
    require(len(walls) == CELLS and data["blocked"] == list(range(770, 777)), "unexpected channel")
    peak = 0
    for row in data["rows"]:
        t = row[0]
        water, detail = decode(row)
        require(min(water) >= 0 and len(detail) == CELLS and max(detail) <= 2, "invalid grid")
        require(sum(water[25*WIDTH:]) == row[2], "unreported flow through the sill section")
        if data["trial"] == "adaptive":
            if t < 360:
                require(all(detail[z*WIDTH+12:z*WIDTH+30] == bytes([1])*18 for z in range(12, 20)),
                        "unprotected waterfall")
            if t >= 1200:
                require(all(detail[z*WIDTH+2:z*WIDTH+12] == bytes([1])*10 for z in range(12)),
                        "unprotected breach")
        count = detail.count(2)
        require(count % 4 == 0 and (data["trial"] == "adaptive" or not any(detail)),
                "unexpected layout")
        for i, value in enumerate(detail):
            if value != 2:
                continue
            x, z = i % WIDTH, i // WIDTH
            corner = (z & ~1)*WIDTH + (x & ~1)
            require(all(detail[corner+j] == 2 for j in (0, 1, WIDTH, WIDTH+1)), "incomplete block")
            require(water[i] > 0 and 0 < x < WIDTH-1 and 0 < z < HEIGHT-1
                    and all(not walls[j] and j not in data["blocked"]
                            for j in (i, i-1, i+1, i-WIDTH, i+WIDTH)), "merged at obstacle")
        peak = max(peak, count//4)
    if data["trial"] == "adaptive":
        require(peak > 0, "no calm water merged")
    return [data["trial"], peak, data["arrival"], data["peak_error"], data["rejected"]]


if __name__ == "__main__":
    gallery.suite(__doc__, MODES, 2*STEPS//3, install, PACKAGE, ["--grid-lab"],
                  "Water grid", validate, timeout=420, configurable_port=True, render_all=True,
                  quit_after=None)
