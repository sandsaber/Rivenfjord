"""Audit the real MultiMesh prefix, then compare full and partial publication."""
import sys

import gallery
from grouping_lab import validate_trace
from rockfall import configure_scene
from rockfall_report import require

PACKAGE = "org.rivenfjord.faces"
MODES = ("full", "partial", "adaptive")
ARMS = "FPH"


def install(demo):
    configure_scene(demo, "res://tools/face_lab.tscn")


def check_run(run, scene, policy, audit=False):
    total, frames, setup, initial, size, calls, upload = run
    require(total >= sum(f[3] for f in frames) and setup > 0 and min(size, calls, upload) >= 0,
            "invalid replay times")
    validate_trace([f[0] for f in frames], scene)
    previous = initial
    require(initial[0] > 0 and initial[7] == initial[0]*64, "cold publication missing")
    result = []
    volume = writes = 0
    for i, (state, m, elapsed, interval, core_ns) in enumerate(frames):
        require(interval >= elapsed > 0 and 0 <= core_ns <= 1000*(elapsed+1) and bool(m) == (state[1] > 0 or i == 6), "wrong publication")
        if m:
            require(len(m) == 16 and min(m[:15]) >= 0, "missing metrics")
            count, cap, generated, moved, dirty, runs, spans, sent, grow, rebuilt, fallback, cache = m[:12]
            require(cap >= count and grow == (count > previous[1]) and dirty*64 <= sent <= count*64
                    and spans <= max(1, runs) and sent % 64 == 0, "invalid span")
            if policy == 0:
                require(count == generated and not moved and not cache and not fallback, "wrong full path")
            else:
                require(cache and rebuilt == (i == 6) and (policy == 2 or not fallback), "cache drift")
            if grow or rebuilt or fallback:
                require(sent == count*64 and spans == 1, "incomplete full write")
            volume += sent
            writes += spans
            previous = m
        result.append((state, previous[0]))
    require((size, calls) == ((0, 0) if audit else (volume, writes)), "unaccounted writes")
    return result


def check_policies(draws):
    full, partial, adaptive = draws
    for f, p, h in zip(full[1], partial[1], adaptive[1]):
        if not f[1]:
            continue
        a, b = p[1], h[1]
        require(a[:6] == b[:6] and a[8:10] == b[8:10], "different cache work")
        fallback = not (a[8] or a[9]) and (a[5] > 12 or a[7]*5 >= a[0]*64*3)
        require(bool(b[10]) == fallback, "wrong fallback decision")
        require(b[7] == (f[1][7] if fallback else a[7]), "wrong fallback payload")


def validate(data):
    require(not data["failed"] and data["trial"] in MODES, "face buffer audit failed")
    if data["film"]:
        require(not data["groups"] and len(data["frames"]) == 2, "invalid recording")
        for i, run in enumerate(data["frames"]):
            check_run(run, i, MODES.index(data["trial"]))
        return [len(r[1]) for r in data["frames"]]
    require(data["probes"] == 3 and len(data["audit"]) == 2 and
            sorted(g[0] for g in data["groups"]) == list(range(6)), "unbalanced orders")
    for i, audits in enumerate(data["audit"]):
        require(len(audits) == 3, "missing audit")
        reference = check_run(audits[0], i, 0, True)
        for j, run in enumerate(audits[1:], 1):
            require(check_run(run, i, j, True) == reference, "audit drift")
        check_policies(audits)
        for _, draws in data["groups"]:
            require(len(draws) == 2 and len(draws[i]) == 3, "missing scene")
            for j, run in enumerate(draws[i]):
                require(check_run(run, i, j) == reference, "timed drift")
            check_policies(draws[i])
    return [len(data["groups"]), [[r[4] for r in arms] for arms in data["groups"][0][1]]]


if __name__ == "__main__":
    trials = MODES if "--film" in sys.argv else MODES[:2]
    gallery.suite(__doc__, trials, 288, install, PACKAGE, ["--face-lab"],
                  "Face publication", validate, timeout=600, configurable_port=True, render_all=True,
                  quit_after=60000)
