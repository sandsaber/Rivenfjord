"""Audit wet sediment and report the downstream response to a moving restriction."""
import argparse
import csv
from pathlib import Path
from statistics import mean

from mine_report import DEVICES
from sluice_lab import MODES, load, require, state

WINDOWS = ((41, 120), (181, 210), (301, 348), (391, 419), (481, 540))


def arrival(a, b, after):
    """First downstream difference of at least 5 mm for three consecutive ticks."""
    for i in range(after, len(a)-2):
        if all(abs(a[k][17]-b[k][17]) >= 5 for k in range(i, i+3)):
            return i+1
    raise ValueError("no downstream response")


def differences(a, b):
    # Keep numerical drift visible. Water conservation is checked independently
    # against each run's own two signed reservoir exchanges.
    result = []
    for left, right in zip(a, b):
        require(left[:16]+left[25:28] == right[:16]+right[25:28], "different solid or release state")
    for k in range(16, 23):
        changes = [(x[0], abs(x[k]-y[k])) for x, y in zip(a, b) if x[k] != y[k]]
        if changes:
            name = ("upstream_mm", "downstream_mm", "water_ml", "inlet_ml", "outlet_ml",
                    "flux_ml", "pore_flux_ml")[k-16]
            result.append([name, changes[0][0], len(changes), max(v for _, v in changes)])
    return result


def collect(root):
    tables = {
        "runs": [["device", "mode", "erosion_tick", "before_m3_s", "settling_m3_s",
                  "jam_m3_s", "before_dig_m3_s", "end_m3_s", "dense_us", "active_us",
                  "dense_visits", "active_visits", "sand_sump", "gravel_sump", "water_ml"]],
        "arrival": [["device", "lowering_response_tick", "lift_response_tick"]],
        "drift": [["device", "mode", "field_vs_mac", "first_tick", "ticks", "max_abs"]],
        "recovery": [["device", "mode", "tick", "field_bytes", "base64_sha256"]],
        "inventory": [["device", "mode", "tick", "sand", "gravel", "sand_removed", "gravel_removed",
                       "sand_exported", "gravel_exported", "upstream_mm", "downstream_mm",
                       "water_ml", "inlet_ml", "outlet_ml", "flux_ml", "pore_flux_ml"]],
    }
    reference = None
    phone = {}
    for device in DEVICES:
        runs = load(root, device)
        first = reference is None
        if first:
            reference = runs
        held = runs["held"]["live"]
        tables["arrival"].append([device, arrival(held, runs["open"]["live"], 122),
                                  arrival(held, runs["lift"]["live"], 350)])
        for mode, data in runs.items():
            r = data["live"]
            tables["drift"].extend([device, mode, *d] for d in differences(reference[mode]["live"], r))
            if device == "A16":
                phone[mode] = data
            if device == "S26":
                require(list(map(state, r)) == list(map(state, phone[mode]["live"])) and
                        data["checkpoints"] == phone[mode]["checkpoints"], "phone drift")
            rates = [round(mean(v[21] for v in r[a-1:b])*60/1e6, 6) for a, b in WINDOWS]
            tables["runs"].append([device, mode, r[-1][2], *rates,
                                   *[sum(v[k] for v in r)//1000 for k in (24, 28)],
                                   *[sum(v[k] for v in r) for k in (13, 27)], *r[-1][25:27], r[-1][18]])
            tables["recovery"].extend([device, mode, *row] for row in data["checkpoints"])
            for v in r:
                if v[0]%30 == 0 or v[0] in (1, 122, 191, 223, 348, 419, 421, 481):
                    tables["inventory"].append([device, mode, v[0], *v[6:10], *v[25:27], *v[16:23]])
    return tables


def movie(root, tables):
    from PIL import Image, ImageDraw
    from mine_movie import NAMES
    from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

    runs = load(root, "Mac")
    scenes = [(1, "Sand and gravel load the deck"), (122, "The timber fails and the deposit builds"),
              (191, "Water starts eroding the unbraced plug"), (350, "Lift the gates in the lower two runs"),
              (420, "A one-metre side drain opens in every run")]
    shown = [("held", "Gate down"), ("lift", "Gate lifts"), ("braced", "No erosion")]
    for i in range(180):
        t = i*3+1
        card = Image.new("RGB", (1920, 1080), BACKGROUND)
        pen = ImageDraw.Draw(card)
        label(pen, (32, 35), "RIVENFJORD     /     C3     +     SLUICE", 23, TEAL, True)
        label(pen, (30, 86), max(s for s in scenes if s[0] <= t)[1], 42, WHITE, True)
        label(pen, (1880, 85), f"MAC FLOW     /     TICK   {t:03} / 540", 25, GREY, True, "rm")
        for j, device in enumerate(DEVICES):
            x = 340+517*j
            label(pen, (x, 150), NAMES[device], 27, WHITE, True)
            for k, (mode, _) in enumerate(shown):
                with Image.open(root/device/mode/f"{i:04d}.jpg") as frame:
                    require(frame.size == (1280, 720), "wrong capture dimensions")
                    card.paste(frame.resize((504, 284), Image.Resampling.LANCZOS), (x, 180+296*k))
        for k, (mode, name) in enumerate(shown):
            y = 265+296*k
            r = runs[mode]["live"][t-1]
            label(pen, (32, y), name, 34, WHITE, True)
            label(pen, (32, y+52), f"{r[21]*60/1e6:.2f} m³/s", 30, TEAL, True)
            label(pen, (32, y+100), f"{sum(r[25:27]):,} in sump", 25, GOLD)
        yield card, 2 if 118 <= t < 184 or 350 <= t <= 440 else 1
    card = Image.new("RGB", (1920, 1080), BACKGROUND)
    pen = ImageDraw.Draw(card)
    label(pen, (70, 75), "RIVENFJORD    /    C3     +     RESULTS", 27, TEAL, True)
    label(pen, (70, 158), "The gate changes flow after excavation", 51, WHITE, True)
    drift = max((r[-1] for r in tables["drift"][1:] if r[2] == "water_ml"), default=0)
    label(pen, (70, 242), f"Grain inventories matched for 540 ticks. Water storage differed by up to {drift} ml.", 32, GREY)
    for x, name in [(70, "Run"), (650, "Before dig"), (1110, "Final second"), (1530, "Sump")]:
        label(pen, (x, 345), name, 31, TEAL, True)
    for i, (row, name) in enumerate(zip(tables["runs"][1:5], ["No gate", "Gate down", "Gate lifts", "No erosion"])):
        y = 445+100*i
        for x, value in [(70, name), (650, f"{row[6]:.3f} m³/s"), (1110, f"{row[7]:.3f} m³/s"),
                         (1530, f"{row[12]+row[13]} cells")]:
            label(pen, (x, y), value, 36, WHITE, True)
    label(pen, (70, 920), "Mac discharge across the deposit. The final second includes the release surge.", 30, GREY)
    yield card, 90


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--save", type=Path, required=True)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    tables = collect(args.root)
    args.save.mkdir(exist_ok=True, parents=True)
    for name, records in tables.items():
        with (args.save/(name+".csv")).open("w", newline="") as stream:
            csv.writer(stream, lineterminator="\n").writerows(records)
    if args.movie:
        from nav_movie import encode
        args.movie.parent.mkdir(exist_ok=True, parents=True)
        encode(args.movie, movie(args.root, tables))


if __name__ == "__main__":
    main()
