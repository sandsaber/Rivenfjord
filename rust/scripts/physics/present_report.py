"""Join presentation timestamps, engine counters and Android GPU waits by clock domain."""
import argparse
import csv
import json
from pathlib import Path
from statistics import mean, median
import subprocess

from grouping_report import p95
from mine_report import DEVICES
from present_lab import MODES, PACKAGE, require, validate


def surface_times(data):
    """Android FrameTracker publishes desired, actual and ready times in ns."""
    offset = data["origin"]-data["monotonic"]
    stamps = {}
    previous = set()
    periods = []
    for period, rows in data["surface"]:
        current = set()
        for _, presented, ready in rows:
            if 0 < presented < 2**63-1:
                current.add(presented)
                stamps[presented] = ready
        # Launch can replace the splash layer before the first idle marker.
        if current and max(current)/1000+offset >= data["marks"][0]:
            require(not previous or previous & current, "lost a SurfaceFlinger ring interval")
            previous = current
            periods.append(period)
    require(stamps and min(periods) > 0, "missing game surface")
    return sorted((t/1000+offset, (t-r)/1000 if 0 < r <= t else None) for t, r in stamps.items()), median(periods)/1000


def metal_times(path, data):
    with path.open() as stream:
        clock, wall = map(float, next(stream).split())
        origin = clock + (data["wall"]-wall)
        samples = [tuple(map(float, s.split())) for s in stream]
    # A drawable without a presentation timestamp never reached the screen.
    shown = {t: (b-a)*1e6 for a,b,t in samples if t > 0}
    return sorted(((t-origin)*1e6+data["anchor"], delay) for t, delay in shown.items()), 1e6/data["refresh"]


def window(data, phase):
    idle, start, end = data["marks"]
    # Leave enough margin for the last asynchronous compositor sample.
    return (idle+250000, start-250000) if phase=="idle" else (start+600000, end-600000)


def statistics(data, samples, period, phase):
    start, end = window(data, phase)
    events = [(t,d) for t,d in samples if start <= t < end]
    require(len(events) > 20 and events[0][0]-start < 100000 and end-events[-1][0] < 100000,
            "presentation window not covered")
    intervals = [b[0]-a[0] for a,b in zip(events, events[1:])]
    require(min(intervals)>0, "non-monotonic frame times")
    frames = [r for r in data["frames"] if start <= r[1] < end]
    gpu = [r[5] for r in frames if r[5]>0]
    delays = [d for t,d in events if d is not None]
    require(len(gpu) > .9*len(frames) and delays, "missing GPU measurements")
    stats = [round(1e6/period,2), len(events), round(1e6/mean(intervals),2),
             round(median(intervals)), round(p95(intervals)), round(max(intervals)),
             *[sum(max(1, round(d/period)) == k for d in intervals) for k in (1,2)],
             sum(round(d/period)>=3 for d in intervals), len(frames), round(median(gpu)), p95(gpu),
             round(median([r[4] for r in frames])), p95([r[2] for r in frames])]
    return stats, intervals, round(median(delays))


def trace_waits(tool, path, data):
    lo, hi = window(data, "walk")
    start, end = [int((data["boot"] + t - data["origin"])*1000) for t in (lo, hi)]
    query = f"""
    WITH events AS (
        SELECT s.id, s.ts, s.dur, s.parent_id, t.utid, s.name
        FROM slice s JOIN thread_track tr ON tr.id=s.track_id
        JOIN thread t USING(utid) JOIN process p USING(upid)
        WHERE p.name='{PACKAGE}' AND s.ts >= {start} AND s.ts+s.dur <= {end} AND s.dur>0
    ), waits AS (
        SELECT parent_id, SUM(dur) AS elapsed FROM events
        WHERE name LIKE '%SwappyCommon::waitUntil(%' GROUP BY parent_id
    )
    SELECT e.utid, CASE
      WHEN e.name LIKE 'waiting for GPU completion %' THEN 'gpu_completion'
      WHEN e.name LIKE '%SwappyVk_queuePresent(%' THEN 'swappy_present'
      ELSE e.name END AS kind, e.dur/1000 AS us, COALESCE(w.elapsed,0)/1000 AS wait_us
    FROM events e LEFT JOIN waits w ON w.parent_id=e.id
    WHERE e.name LIKE 'waiting for GPU completion %' OR e.name LIKE '%SwappyVk_queuePresent(%'
       OR e.name IN ('AcquireNextImageKHR','QueuePresentKHR','Swappy: GPU frame time','Swappy: CPU frame time')
    """
    raw = subprocess.check_output([tool, "-Q", query, str(path)], text=True, stderr=subprocess.PIPE)
    groups = {}
    threads = {}
    for row in csv.DictReader(raw.splitlines()):
        kind = row["kind"]
        groups.setdefault(kind, []).append(int(row["us"]))
        threads.setdefault(kind, set()).add(row["utid"])
        if kind == "swappy_present":
            groups.setdefault("wait_until_per_present", []).append(int(row["wait_us"]))
    require(len(groups.get("AcquireNextImageKHR", [])) > 100, "missing game trace")
    if "swappy_present" in groups:
        require("gpu_completion" in threads and threads["gpu_completion"].isdisjoint(threads["swappy_present"]),
                "GPU wait attribution changed")
    return [[kind, len(values), round(median(values)), p95(values), max(values)] for kind,values in groups.items()]


def read(path, mode, device, film=False):
    data = json.loads((path/mode/"trace.json").read_text())
    validate(data)
    require(data["trial"]==mode and data["film"]==film and data["platform"]==("macOS" if device=="Mac" else "Android")
            and data["scale"]==(.5 if mode=="half" else 1.), "wrong workload")
    return data


def collect(root, tool):
    tables = {"pacing": [["device","mode","phase","vsync_readback","refresh_hz","presentations","fps",
                          "interval_median_us","interval_p95_us","interval_max_us","one_refresh","two_refresh",
                          "three_or_more","draw_callbacks","gpu_median_us","gpu_p95_us","render_cpu_median_us",
                          "controller_p95_us","ready_to_present_median_us","metal_acquire_median_us"]],
              "waits": [["mode","event","count","median_us","p95_us","max_us"]],
              "route": [["device","mode","batch","samples","controller_median_us","controller_p95_us","max_us"]]}
    chart = {}
    reference = None
    for device in (*DEVICES,"A16Raw","A16Clean"):
        raw = device == "A16Raw"
        clean = device == "A16Clean"
        path = root/(device if raw or clean else device+"Timing")
        modes = ("native", "half") if clean else MODES[:2] if raw else MODES
        for mode in modes:
            data = read(path, mode, device)
            state = (data["digest"], [r[:5]+[r[6]] for r in data["motion"]])
            if reference is None:
                reference = state
            require(state==reference, "player or world diverged")
            mac = device=="Mac"
            samples,period = metal_times(path/mode/"metal.txt",data) if mac else surface_times(data)
            for phase in ("idle", "walk"):
                stats, intervals, delay = statistics(data,samples,period,phase)
                tables["pacing"].append([device,mode,phase,data["vsync"],*stats,
                                         "" if mac else delay,delay if mac else ""])
                if phase=="walk":
                    chart[device,mode] = stats,intervals
            for flag in (True,False):
                work = [r[5] for r in data["motion"][180:] if bool(r[4])==flag]
                tables["route"].append([device,mode,"load" if flag else "other",len(work),
                                        round(median(work)),p95(work),max(work)])
            if device in ("A16", "A16Raw"):
                waits = trace_waits(tool,path/mode/"frames.trace",data)
                require(any(r[0]=="swappy_present" for r in waits) != raw, "wrong Swappy build")
                for row in waits:
                    tables["waits"].append([("raw_" if raw else "")+mode,*row])
        if not (raw or clean):
            for mode in ("native","half"):
                film = read(root/device, mode, device, True)
                require((film["digest"], [r[:5]+[r[6]] for r in film["motion"]])==reference, "film drift")
    return tables, chart


def movie(root, chart, waits):
    from PIL import Image, ImageDraw
    from mine_movie import NAMES
    from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

    for index in range(160):
        image = Image.new("RGB",(1920,1080),BACKGROUND)
        pen = ImageDraw.Draw(image)
        label(pen, (40,36), "RIVENFJORD    /    DEEP SHIFT     +     FRAME PACING",22,TEAL,True)
        label(pen, (38,88), "A walk through the lower gallery",44,WHITE,True)
        label(pen, (1880,40), "Matched physics ticks    /    0.5× playback",24,GREY,anchor="rm")
        label(pen, (1880,88), f"{(index+1)/20:.2f}  /  8.00 s",30,WHITE,True,"rm")
        pen.line((40,130,1880,130),fill="#27424c",width=4)
        pen.line((40,130,40+1840*(index+1)/160,130),fill=TEAL,width=4)
        for col,device in enumerate(DEVICES):
            x = 40+620*col
            hz = chart[device,"native"][0][0]
            label(pen,(x,171),NAMES[device],30,WHITE,True)
            label(pen,(x+598,171),f"{hz:.0f} Hz",25,GREY,anchor="rm")
            for y,mode,tint,scale in [(207,"native",GOLD,"100%"), (607,"half",TEAL,"50%")]:
                stats,_ = chart[device,mode]
                with Image.open(root/device/mode/f"{index:04d}.jpg") as frame:
                    require(frame.size==(1280,720), "wrong capture resolution")
                    image.paste(frame.resize((600,338),Image.Resampling.LANCZOS),(x,y))
                pen.rectangle((x,y,x+127,y+37),fill=BACKGROUND)
                label(pen,(x+10,y+19),scale+"   3D",21,tint,True)
                label(pen,(x,y+364),f"{stats[2]:.1f} fps",27,tint,True)
                label(pen,(x+597,y+364),f"GPU    {stats[10]/1000:.2f} ms",23,WHITE,anchor="rm")
        label(pen,(40,1038),"Presented frames per second   /   Median viewport GPU time   /   Separate uncaptured measurements",24,GREY)
        yield image,2

    card = Image.new("RGB",(1920,1080),BACKGROUND)
    pen = ImageDraw.Draw(card)
    label(pen,(74,74),"GALAXY A16    /    90 Hz",27,TEAL,True)
    label(pen,(72,157),"How many refreshes did each frame stay on screen?",53,WHITE,True)
    for x,name in zip((80,556,976,1410),("3D scale","1 refresh","2 refreshes","3 or more")):
        label(pen,(x,300),name,35,GREY,True)
    for y,mode,tint,title in ((417,"native",GOLD,"100%"),(548,"half",TEAL,"50%")):
        stats,intervals = chart["A16",mode]
        label(pen,(80,y),title,46,tint,True)
        for x,count in zip((556,976,1410),stats[6:9]):
            label(pen,(x,y),f"{100*count/len(intervals):.1f}%",41,WHITE,True)
            pen.rectangle((x,y+44,x+350,y+51),fill="#23414b")
            if count:
                pen.rectangle((x,y+44,x+350*count/len(intervals),y+51),fill=tint)
    label(pen,(80,735),"A single refresh takes 11.11 ms. The longest gaps at full scale span three refreshes.",30,WHITE)
    values = {row[0]:row[3]/1000 for row in waits if row[1]=="gpu_completion"}
    label(pen,(80,819),f"GPU completion wait on its own thread     {values['native']:.2f} → {values['half']:.2f} ms median",32,TEAL,True)
    label(pen,(80,899),"VSync stayed enabled on Android. Reducing the 3D scale cuts pixel count by 75%.",28,GREY)
    yield card,125


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--tool", default="trace_processor_shell")
    parser.add_argument("--save", type=Path, required=True)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    tables, chart = collect(args.root, args.tool)
    args.save.mkdir(exist_ok=True, parents=True)
    for name,rows in tables.items():
        with (args.save/(name+".csv")).open("w", newline="") as stream:
            csv.writer(stream,lineterminator="\n").writerows(rows)
    if args.movie:
        from nav_movie import encode
        args.movie.parent.mkdir(exist_ok=True,parents=True)
        encode(args.movie,movie(args.root,chart,tables["waits"][1:]))


if __name__=="__main__":
    main()
