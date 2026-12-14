#!/usr/bin/env python3
"""Check an eight-route software Vulkan run and summarize object queue pressure."""
import argparse
import csv
from html import escape
import json
from pathlib import Path

from coast_workers import worker_columns

ROUTES = ("explore", "stream", "voxelize", "edit", "collapse", "debris", "save", "endurance")
MIB = 1024**2


def summarize(directory):
    rows = []
    identities = set()
    for route in ROUTES:
        path = directory / f"coast-software-{route}.json"
        data = json.loads(path.read_text(encoding="utf-8"))
        if data.get("software_renderer") is not True or not data["success"] or data["scenario"] != route:
            raise ValueError(f"{path} requires a successful software rendering check")
        identities.add(tuple(data[k] for k in ("adapter", "godot", "physics_backend", "viewport", "mode")))
        if not worker_columns(data) or not data["samples"]:
            raise ValueError(f"{path} lacks worker measurements")
        window = data["destruction"]
        end, delta = window["end"], window["delta"]
        if any(end[k] for k in ("queued", "running", "pending_mesh_bytes", "input_bytes")):
            raise ValueError(f"{path} stopped with outstanding work")
        sampled = max(s["destruction"]["pending_mesh_bytes"] for s in data["samples"])
        if sampled > end["peak_pending_mesh_bytes"]:
            raise ValueError(f"{path} reports an inconsistent lifetime peak")
        rows.append(dict(scenario=route, requested_s=data["requested_seconds"], elapsed_s=data["wall_seconds"],
                         completed=delta["completed"], peak_queued=end["peak_queued"], peak_running=end["peak_running"],
                         peak_input_bytes=end["peak_input_bytes"], taken_bytes=delta["taken_mesh_bytes"],
                         discarded_bytes=delta["discarded_mesh_bytes"], sampled_peak_bytes=sampled,
                         exact_peak_bytes=end["peak_pending_mesh_bytes"]))
    if len(identities) != 1:
        raise ValueError("Keep adapter, engine, physics, viewport and mesh mode fixed")
    return rows


def chart(rows):
    active = sorted((r for r in rows if r["exact_peak_bytes"]), key=lambda r: -r["exact_peak_bytes"])
    if not active:
        raise ValueError("No geometry was produced")
    height = 166 + len(active) * 58
    out = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 960 {height}" role="img" aria-labelledby="title summary">',
           '<title id="title">Peak mesh payload waiting for Godot</title>',
           '<desc id="summary">For each route with geometry, compare periodic observations with the peak tracked at publication.</desc>',
           '<style>text{font-family:system-ui,sans-serif;fill:#143445;font-size:16px}.bold{font-weight:650}</style>',
           '<rect width="100%" height="100%" rx="15" fill="#f3f8fa"/>',
           '<text x="30" y="39" class="bold" style="font-size:24px">Peak mesh payload waiting for Godot</text>',
           '<text x="30" y="69">Software Vulkan · MiB of vertices and secondary UVs · one run per route</text>',
           '<rect x="30" y="88" width="14" height="14" fill="#147865"/><text x="52" y="101">Publication peak</text>',
           '<rect x="240" y="88" width="14" height="14" fill="#768ca8"/><text x="262" y="101">Periodic samples</text>']
    scale = 672 / active[0]["exact_peak_bytes"]
    for i, row in enumerate(active):
        y = 131 + 58 * i
        out.append(f'<text x="30" y="{y+17}" class="bold">{escape(row["scenario"].capitalize())}</text>')
        for field, offset, color in [("exact_peak_bytes", 0, "#147865"), ("sampled_peak_bytes", 19, "#768ca8")]:
            value = row[field]
            width = scale * value
            out.append(f'<rect x="161" y="{y+offset}" width="{width:.2f}" height="13" rx="3" fill="{color}"/>')
            out.append(f'<text x="{170+width:.2f}" y="{y+offset+12}">{value/MIB:.2f}</text>')
    return "\n".join([*out, "</svg>", ""])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reports", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    rows = summarize(args.reports)
    plot = chart(rows)
    args.output.mkdir(parents=True, exist_ok=True)
    with (args.output / "worker-queues.csv").open("w", encoding="utf-8", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)
    (args.output / "worker-queues.svg").write_text(plot, encoding="utf-8")


if __name__ == "__main__":
    main()
