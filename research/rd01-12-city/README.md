# R&D 1.12 · A city collapse, flooding and a cold restart

**Keep the last glass surface until the breach mask changes.** That
took four builds per client in a 126-house district. Rebuilding every
frame took 678 to 1,428 builds. Fewer submissions did not consistently
improve frame times. The three clients agreed on the restored world.
Individual debris positions diverged after the restart.

## Scenario

One native Jolt server hosted a 60 Hz session on Mac. Three Godot
clients received packed12 snapshots at 20 Hz on loopback or USB port
forwarding. Each of four timing runs used a fresh world and completed
780 simulation ticks. The clients acknowledged all 261 states per run
with matching checksums. The town checksum matched at every broadcast
across the four runs. The two early glass strikes arrived at slightly
different ticks across runs, so the water volume and full world hash
can differ between runs.

| Tick | Event |
| ---: | --- |
| 102 | The scripted gallery cut releases the tower. |
| Around 255 and 320 | Mac and A16 request upper and middle breaches. |
| 346–401 | The falling structure hits lots 110, 109 and 113. |
| 438 | The scripted wall cut opens the lower breach on the next step. |
| 450 | A wall from 109 strikes 108. A16 removes the first bearing at 117. |
| 504, 564, 582 | S26 Ultra and Mac remove the remaining bearings at 117. |
| 600 | The server saves while the upper floor is falling. |
| 780 | The server commits the final state. |

The experiment moves the last cut from tick 630 in the
[room trial](../../rust/docs/ROOM_COLLAPSE.md) to 582. The camera visits
the cellar at ticks 411–497 and from 681 to the end. Five houses broke.
At peak seven lots were hot and five were active. The server committed
22 saves in each timing run. The [server table](servers.csv) shows
physics p99 between 1.33 and 1.67 ms. That timer excludes save and
network work.

## Surface timing

The [opt-in pane](../../rust/demo/tools/city_pane.gd) maps the 68 × 56
server mask onto a single layer in a 68³ field. The CPU and GPU paths
draw the front faces of surviving cells with the same glass shader.
The three stress modes rebuild it on every active draw, including when
the camera faces the city. They use forecast policy 3 with a 16,667 µs
budget and the observed render queue delay. They do not measure a GPU
viewport time or use thermal pacing. Cached mode checks the mask first.
It needs only the initial pane and three changes. All four builds used
the CPU during scheduler warm-up. Both publishers remained allocated.
This experiment covers the pane. Other city geometry, water physics
and the Jolt authority keep their existing paths.

| Device | Periodic | No forced probes | Adaptive | On change | On-change FPS |
| --- | ---: | ---: | ---: | ---: | ---: |
| Mac M5 Pro | 16.98 | 16.92 | 18.77 | 17.07 | 60.0 |
| Galaxy A16 | 30.24 | 28.85 | 28.74 | 29.57 | 51.2 |
| Galaxy S26 Ultra | 15.59 | 15.60 | 16.14 | 16.41 | 105.8 |

The four middle columns show p95 draw intervals in milliseconds.
[Client samples](clients.csv) include frame counts, long frames,
publisher counts and host submission time in microseconds. The Mac
ran at 1280 × 720 with a 60 FPS cap. A16 used the low profile at
1560 × 720 with 0.75 scale. S26 Ultra used high at 2340 × 1080.
These are different display budgets. One short run per mode cannot
rank hardware or establish a sustained speedup. The low profile
culls exterior geometry in the cellar. Rocks, spray and shadows
can appear different between profiles. A separate adaptive recording
without a restart exercised both publishers on all three devices.
We checked the glass and water at the first and second cellar visits.
The town checksums matched the timing runs. This was a visual check,
not a pixel comparison.

## Recovery

In a separate recorded run, the harness killed the test process after
Mac acknowledged tick 609. The three clients rolled back nine ticks
(150 ms of simulation). The supervisor deliberately waited 850 ms.
The new server reported a 389 ms load and began listening about
1.26 seconds after the kill. The process and session epoch changed.
All three clients resumed at tick 600. The saved world, ownership,
terrain, pose and damage checks passed. The restored packed world
checksum was `47107d89` and the final one was `dcc963aa`.

The [recovery timeline](recovery.csv) follows the committed history
through tick 600 and the restored process thereafter. The reservoir
and cellar held 81,600,000 ml in total at every sample. The cellar
rose from 18.60 m³ at the checkpoint to 28.49 m³ at the end. The
report checks that wood floated and stone settled. The movie uses
actual viewport arrivals on a shared host clock, including the
discarded ticks and the rollback. At playback cadence the gap between
the most and least advanced views was six ticks at the median and
twelve at most. That includes capture and transfer. It is not a
network latency estimate.

A single memory sample per process after restored tick 690 gave 736,848 KiB RSS
for the Mac client and 212,464 KiB RSS for the server. Android reported
839,715 KiB PSS on A16 and 1,036,159 KiB PSS on S26 Ultra. These are
different accounting methods. Capture and memory sampling were
excluded from the four timing runs.

### Replay limit

Town checksums at tick 600 agreed. At 603 the original process
reported `5af167cc` and the restored process reported `2a1f034a`
for the same tick. The difference appears even within this one
session, before comparing separate runs. At tick 780 we compared
the [positions of 53 building pieces](offsets.csv) against the
uninterrupted cached run by lot and piece index. The median distance
was 1.35 cm. Nine pieces differed by more than 10 cm. Piece 10 at
lot 108 differed by 4.15 m. The upper floor at 117 ended at the
same position. This measures positions only. It does not show whether
a later collision or a walkable path would change. Continue to send
authoritative poses after recovery.

## Reproduce

From `rust/`, follow the [castle setup](../../rust/docs/LIVE_CASTLE.md#reproduce-from-rust)
and the [Android and shader setup](../rd01-11-endurance/README.md#reproduce).
Use a fresh extracted fixture, a recent demo library for Mac and a
matching Android release library. Set `GODOT_ANDROID`, `A16_DEVICE` and
`S26_DEVICE` locally. Keep both displays awake. Use fresh installs and
free reverse ports. The restart test terminates only its own server
process. Save the raw run directory locally.

```bash
set -e
out=$(mktemp -d)
fixture="$out/fixture"
mkdir "$fixture"
tar -xf docs/benchmarks/live-castle/castle.tar.xz -C "$fixture"
cargo build --locked --release --manifest-path voxel-jolt/Cargo.toml --bin castle_server
cargo test --locked --release --manifest-path voxel-jolt/Cargo.toml
python3 scripts/physics/check_rooms.py "$fixture"
python3 scripts/physics/check_district.py "$fixture"
godot --headless --path demo --script res://tools/town_check.gd
godot --headless --path demo --script res://tools/castle_replica_check.gd
python3 -m unittest discover -s scripts/tests -p test_city_report.py

run_city() (
    set -e
    local run="$1" mode="$2" pkg=org.rivenfjord.castle.study112
    local -a film=() restart=() installed=() forwarded=()
    if [[ "$run" == record ]]; then film=(--record); restart=(--restart); fi
    cleanup_city() {
        for entry in "${forwarded[@]}"; do
            adb -s "${entry%/*}" reverse --remove "tcp:${entry##*/}" || true
        done
        for device in "${installed[@]}"; do adb -s "$device" uninstall "$pkg"; done
    }
    trap cleanup_city EXIT
    for peer in A16 S26; do
        device="$A16_DEVICE"; port=42822
        if [[ "$peer" == S26 ]]; then device="$S26_DEVICE"; port=42824; fi
        apk="$out/$run-$peer.apk"
        python3 scripts/physics/android_client.py "$fixture/restart.visual.json" "$apk" \
            --godot "$GODOT_ANDROID" --town rooms --auto-cut --trio --peer "$peer" \
            --city-mode "$mode" "${film[@]}"
        test -z "$(adb -s "$device" shell pm path "$pkg")"
        adb -s "$device" install "$apk"
        installed+=("$device")
        ports=(42821)
        if [[ "$run" == record ]]; then ports+=("$port"); fi
        for p in "${ports[@]}"; do
            adb -s "$device" reverse --no-rebind "tcp:$p" "tcp:$p"
            forwarded+=("$device/$p")
        done
    done
    caffeinate -di python3 scripts/physics/measure_frames.py "$fixture" "$out/$run" \
        --device "$A16_DEVICE" --ultra "$S26_DEVICE" --town rooms --variant drift \
        --city-mode "$mode" "${film[@]}" "${restart[@]}"
)
run_city cached cached
run_city record cached
for mode in periodic disabled adaptive; do run_city "$mode" "$mode"; done
python3 scripts/physics/city_report.py "$out" --save "$out/tables" --movie "$out/comparison.mp4"
```
