"""Pair the two device recordings by simulation tick, including the checkpoint rollback."""
import argparse
import json
from pathlib import Path
import subprocess

from PIL import Image, ImageDraw

from deferred import FRAMES, TRIALS, compare
from landing_movie import DEVICES, RED
from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label
from rockfall_report import require

TITLES = {"ordered": "Two impacts on moving blocks", "reverse": "Second cut ready first",
          "interrupt": "Interrupted save", "resume": "Restart from tick 60"}


def frame(folder, records, mode, tick, hold=False):
    image = Image.new("RGB", (1920, 1080), BACKGROUND)
    draw = ImageDraw.Draw(image)
    label(draw, (42, 42), "RIVENFJORD    /    09.4     +     DEFERRED FRACTURE", 23, TEAL, True)
    label(draw, (42, 102), TITLES[mode], 48, WHITE, True)
    rate = "Hold" if hold else "0.5×" if mode in ("interrupt", "resume") else "1×"
    label(draw, (1878, 44), f"Jolt    /    60 Hz    /    {rate}", 25, GREY, anchor="rm")
    label(draw, (1878, 103), f"TICK    {tick:03}", 36, WHITE, True, "rm")
    for i, (device, title) in enumerate(DEVICES.items()):
        x = 40 + i*932
        data = records[device][mode]
        label(draw, (x, 178), title, 30, WHITE, True)
        ready = [("A", "B")[job-1] for when, job in data["ready"] if when <= tick]
        status = "Ready    /    " + "   then   ".join(ready) if ready else "In flight"
        if hold and mode == "interrupt":
            status = data["stop"]
        label(draw, (x+908, 178), status, 26, RED if status in ("SIGKILL", "force-stop") else GOLD, True, "rm")
        index = (tick - (60 if mode == "resume" else 0))//2
        with Image.open(folder/device/mode/f"{index:04d}.jpg") as view:
            require(view.size == (1280, 720), "wrong capture resolution")
            image.paste(view.resize((908, 511), Image.Resampling.LANCZOS), (x, 212))
    draw.line((84, 791, 1836, 791), fill="#27424c", width=5)
    for i, (at, title) in enumerate([(6, "Hits queued"), (48, "Cut A"), (60, "Saved"), (82, "Cut B")]):
        x = 150+i*534
        live = tick >= at
        colour = TEAL if live else GREY
        if live and i:
            draw.line((x-534, 791, x, 791), fill=TEAL, width=5)
        draw.ellipse((x-10,781,x+10,801), fill=colour)
        label(draw, (x, 839), title, 26, colour, True, "mm")
    if mode == "ordered":
        text = "Copper rings follow the hit points as both blocks move and rotate."
        note = "The cuts open at ticks 48 and 82. Each fragment inherits the motion of its parent."
    elif mode == "reverse":
        text = "B finishes first. A still breaks first."
        note = "The same nine pieces retain all 7,680 voxels across both devices."
    elif mode == "interrupt":
        text = "Process stopped at tick 72" if hold else "One cut applied. One still queued."
        note = ("The next file is on disk. The process stops before the rename." if hold
                else "The checkpoint at tick 60 stores the fragments of A and the pending hit on B.")
    else:
        text = "The first cut survives. Only B needs rebuilding." if tick < 82 else "B breaks at the original tick."
        note = "The restart rolls back 12 ticks. All nine fragment records match the uninterrupted run."
    label(draw, (44, 937), text, 39, WHITE, True)
    label(draw, (44, 1008), note, 29, GREY)
    return image


def compose(folder, output):
    records = {}
    reference = None
    for device in DEVICES:
        runs = {mode: json.loads((folder/device/mode/"trace.json").read_text()) for mode in TRIALS}
        require(all(r["film"] and r["platform"] == ("macOS" if device == "Mac" else "Android")
                    for r in runs.values()), "incorrect device")
        result = compare(runs)
        require(not reference or reference == result, "different device fragments")
        reference = result
        records[device] = runs
    cmd = ["ffmpeg", "-v", "error", "-n", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", "1920x1080",
           "-framerate", "30", "-i", "-", "-c:v", "libx264", "-crf", "17", "-pix_fmt", "yuv420p",
           "-movflags", "+faststart", str(output)]
    with subprocess.Popen(cmd, stdin=subprocess.PIPE) as encoder:
        for mode, frames in FRAMES.items():
            first = 60 if mode == "resume" else 0
            for tick in range(first, first+frames, 2):
                raw = frame(folder, records, mode, tick).tobytes()
                encoder.stdin.write(raw)
                if mode in ("interrupt", "resume"):
                    encoder.stdin.write(raw)
                if (mode, tick) in (("ordered", 18), ("reverse", 52), ("resume", 60), ("resume", 86)):
                    still = frame(folder, records, mode, tick, True).tobytes()
                    for _ in range(27):
                        encoder.stdin.write(still)
            still = frame(folder, records, mode, tick, True).tobytes()
            for _ in range(57 if mode == "interrupt" else 21):
                encoder.stdin.write(still)
        encoder.stdin.close()
        require(encoder.wait() == 0, "movie encoding failed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    compose(args.folder, args.output)
