"""Compare D1 with Godot and an independent enumeration of exposed unit faces."""
import argparse
from collections import Counter
import csv
from itertools import product
import json
from pathlib import Path
from statistics import median

from host_control import validate
from rockfall_report import require

DEVICES = ("Mac", "A16", "S26")
FRAMES = (0, 20, 48, 70, 115, 160, 180)
STAGES = ("Load the saved wall", "Change one stone", "Cut only the front layer",
          "Open a passage through both layers", "Repeat the cut and roll through",
          "Repair one cell to block the path", "Reopen the saved wall in a new Rust process")


def exposed(cells):
    require(len(cells) == 18*14*4, "wrong cell buffer")
    solids = {(i//14 % 18 - 1, i % 14 - 1, i//252 - 1)
              for i, value in enumerate(cells) if value}
    faces = Counter()
    for point in solids:
        for axis in range(3):
            for direction in (-1, 1):
                neighbor = list(point)
                neighbor[axis] += direction
                if tuple(neighbor) not in solids:
                    faces[axis, point[axis]+int(direction > 0),
                          point[(axis+1) % 3], point[(axis+2) % 3]] += 1
    return faces


def expand(data):
    require(data and len(data) % 18 == 0, "missing triangle pair")
    faces = Counter()
    for offset in range(0, len(data), 18):
        points = [tuple(data[i:i+3]) for i in range(offset, offset+18, 3)]
        bounds = [(min(a), max(a)) for a in zip(*points)]
        flat = [i for i, (low, high) in enumerate(bounds) if low == high]
        require(len(flat) == 1 and set(points) == set(product(*bounds)), "invalid rectangle")
        axis = flat[0]
        u, v = (axis+1) % 3, (axis+2) % 3
        diagonal = set(points[:3]) & set(points[3:])
        require(len(diagonal) == 2 and all(len({p[a] for p in diagonal}) == 2 for a in (u, v)),
                "triangles do not share the diagonal")
        for a, b in product(range(*bounds[u]), range(*bounds[v])):
            faces[axis, bounds[axis][0], a, b] += 1
    return faces


def collect(root):
    states = [["device", "frame", "solids", "triangles", "unit_faces", "passage"]]
    timing = [["device", "backend", "sample", "redraw_us"]]
    cache = {}
    for device in DEVICES:
        path = root/device
        control = json.loads((path/"control/trace.json").read_text())
        validate(control)
        require(control["film"] and control["platform"] == ("macOS" if device == "Mac" else "Android"),
                "wrong control")
        record = path/"record"
        expected = "Metal" if device == "Mac" else "Vulkan"
        backend = (record/"done").read_text()
        require(backend in (expected, expected+"-offscreen"), "unexpected backend")
        for marker in (record/"saved", record/"done", path/"time/done"):
            require(marker.read_text() == backend, "wrong renderer or interrupted run")
        require((record/"wall.rv").read_bytes() == (path/"time/wall.rv").read_bytes(),
                "capture and timing saves differ")
        for frame, row in zip(FRAMES, control["states"]):
            cells = (record/f"{frame}.cells").read_bytes()
            tri = (record/f"{frame}.tri").read_bytes()
            passage = (record/f"{frame}.clear").read_text()
            require(cells == bytes.fromhex(row["cells"]), "different palette cells")
            require(tri == bytes.fromhex(row["mesh"]) == bytes.fromhex(row["collision"]),
                    "triangle mismatch")
            require(passage == ("open" if row["clear"] else "blocked"), "sweep mismatch")
            require(cache.setdefault(frame, (cells, tri, passage)) == (cells, tri, passage),
                    "cross-device mismatch")
            faces = exposed(cells)
            require(expand(tri) == faces, "triangles do not match occupied cells")
            solids = sum(c != 0 for c in cells)
            require(solids == row["count"], "incorrect solid count")
            states.append([device, frame, solids, len(tri)//9, sum(faces.values()), passage])
        intervals = list(map(int, (path/"time/intervals.us").read_text().split()))
        require(len(intervals) == 190 and min(intervals) > 0, "incomplete redraw sample")
        timing.extend([device, backend, i, us] for i, us in enumerate(intervals, 10))
        print(device, backend, "redraw median / p95 (us)", median(intervals), sorted(intervals)[180])
    return states, timing


def movie(root, states):
    from PIL import Image, ImageDraw
    from mine_movie import NAMES
    from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

    for i in range(200):
        step = max(j for j, frame in enumerate(FRAMES) if i >= frame)
        _, _, solids, triangles, faces, passage = states[step+1]
        card = Image.new("RGB", (1920, 1080), BACKGROUND)
        pen = ImageDraw.Draw(card)
        label(pen, (40, 35), "RIVENFJORD    /    D1     +     HAULAGE 04", 22, TEAL, True)
        label(pen, (38, 89), STAGES[step], 42, WHITE, True)
        label(pen, (1880, 84), f"PASSAGE     {passage.upper()}", 27,
              TEAL if passage == "open" else GOLD, True, "rm")
        pen.line((40, 130, 1880, 130), fill="#27424c", width=4)
        pen.line((40, 130, 40+1840*(i+1)/200, 130), fill=TEAL, width=4)
        for col, device in enumerate(DEVICES):
            x = 40+620*col
            label(pen, (x, 165), NAMES[device], 30, WHITE, True)
            backend = (root/device/"record/done").read_text().upper().replace("-OFFSCREEN"," OFFSCREEN")
            for y, folder, caption, ink in [(195, "control", "GODOT   /   JOLT", GOLD),
                                            (550, "record", "RUST   /   "+backend, TEAL)]:
                with Image.open(root/device/folder/f"{i:04d}.jpg") as frame:
                    require(frame.size == (1280, 720), "wrong viewport")
                    card.paste(frame.resize((600, 338), Image.Resampling.LANCZOS), (x, y))
                pen.rectangle((x, y, x+282 if "OFFSCREEN" in caption else x+194, y+34), fill=BACKGROUND)
                label(pen, (x+10, y+17), caption, 18, ink, True)
        for j, (name, value) in enumerate([("Solid cells", solids), ("Triangles", triangles),
                                           ("Exposed unit faces", faces), ("Checks matched", f"{step+1} / 7")]):
            x = 40+j*465
            label(pen, (x, 930), name.upper(), 20, GREY, True)
            label(pen, (x, 997), str(value), 42, WHITE, True)
        yield card, 2 if 65 <= i <= 76 or 119 <= i <= 138 or i >= 178 else 1
    label(pen, (40, 1050), "Same voxel data and clearance. Independent lighting and scenery. Fixed-step playback.", 21, GREY)
    yield card, 45


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--save", type=Path, required=True)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    states, times = collect(args.root)
    args.save.mkdir(parents=True, exist_ok=True)
    for name, rows in (("states", states), ("timing", times)):
        with (args.save/(name+".csv")).open("w", newline="") as stream:
            csv.writer(stream, lineterminator="\n").writerows(rows)
    if args.movie:
        from nav_movie import encode
        args.movie.parent.mkdir(parents=True, exist_ok=True)
        encode(args.movie, movie(args.root, states), fps=15)


if __name__ == "__main__":
    main()
