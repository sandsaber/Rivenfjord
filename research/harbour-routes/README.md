# Navigation through a collapsing harbour passage

The [harbour walk](../harbour-walk/README.md) measured joint animation
on fixed lanes. This experiment adds shared route planning, local
right of way and a change to the walkable area. The destination is
the market line on the far side of the square.

## Last arrival

| Walkers | Open | After collapse | Redirected | Peak waiting after collapse |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 6.5 s | 10.0 s | 1 | 0 |
| 10 | 7.5 s | 10.0 s | 4 | 0 |
| 50 | 12.0 s | 18.5 s | 21 | 26 |
| 100 | 17.0 s | 29.0 s | 39 | 56 |

A redirected walker used the central passage in the open run and
went around it in the collapse run. Among 100 residents the median
arrival moved from 8.5 to 12.75 seconds. The last arrival moved by
12 seconds. The crowd queued at the edges of the blocked area.
The shortest route can lead several walkers to the same corner even
when another lane is free. Test congestion costs before increasing
the update rate.

## Workload

The [capture tool](../../rust/scripts/physics/nav_collapse.py) runs the
native Jolt room server with two subscribers and checks that every
snapshot agrees. It removes the two end walls of house 117 before
the trial and records both side walls and the upper storey from tick
579 through 780. The bearings release at 582. The upper floor drops
2.55 m. The [scene](../../rust/demo/tools/nav_lab.gd) places this
structure on a new crossing with water beneath the falling walls.

All devices use the same poses. Each client computes its own routes
while playing the fall. The open control holds the first pose. In the
collapse run the release closes the central cells after the first
half-second step, before anyone has entered them. The obstacle mask
comes from the known footprint and release event. It does not derive
arbitrary obstacles from the moving triangles.

The [Rust planner](../../rust/voxel-core/src/terrain/crowd_grid.rs)
builds one distance field from all exits by breadth-first search.
It rebuilds the field on closure. Each half-second step processes
walkers nearest the exits first, breaking ties by input order. They
move along one axis to a free cell closer to an exit or wait. A walker
can follow a departing neighbour straight ahead but cannot cut across
a turning neighbour. The grid has 21 × 18 cells at 1.1 m per cell.
This models shared exits on a level surface. It excludes pushing,
independent destinations, injuries and escape from under falling debris.

The [audit](../../rust/scripts/physics/nav_lab.py) checks every origin,
step, reservation, blocked cell and arrival independently of the Rust
planner. Unit grid edges can approach within a cell only by sharing an
endpoint. The audit rejects duplicate destinations and requires the
same direction at a shared endpoint. The check covers centre paths. Animated
limb contacts fall outside this model. An actor leaves the scene after reaching
the exit row.

## Timing

All 24 runs completed. The three devices produced identical sequences
of cells, including waits. The audit found no shared destinations,
crossing conflicts or entries into blocked cells. No terrain mesh
rebuilds or uploads were recorded. These checks cover one controlled
collapse on a flat quay.

Each cell shows average FPS with the passage open and after closure.

| Walkers | Mac M5 Pro | Galaxy A16 | Galaxy S26 Ultra |
| --- | ---: | ---: | ---: |
| 1 | 120.0 / 120.0 | 54.8 / 55.6 | 119.5 / 120.0 |
| 10 | 120.0 / 120.0 | 53.7 / 53.6 | 120.0 / 120.0 |
| 50 | 120.0 / 120.0 | 49.9 / 50.1 | 120.0 / 120.0 |
| 100 | 120.0 / 120.0 | 46.3 / 46.5 | 120.0 / 120.0 |

With 100 residents the closure and first movement decision took
34 µs on Mac, 242 µs on A16 and 189 µs on S26 Ultra. These are single
samples. A16 spent 1,775 µs on the very first setup with one resident.
Mac and S26 Ultra ran near the observed 120 FPS ceiling. Both used
high detail. A16 used low detail with 75% linear 3D resolution.
The output viewport was 1280 × 720 throughout.

The [measurements](results.csv) include one complete trip per count,
mode and device. The trial alternates which mode runs first. FPS
covers the entire trip, including the thinning crowd as people exit.
The initial and replan timings include the field build and the first
batch of movement decisions in microseconds. The regular p95 excludes
the first two decisions. The camera, joint animation and rendering
contribute to frame time but fall outside the planning timer.
The Mac was also compiling the Android extension during its run.

The video replays recorded decisions after all timings. The first
two seconds of each pair share a clock. Then each view accelerates to
its own finish. The overhead comparison uses a common clock throughout,
with waiting walkers in amber.

## Reproduce

From `rust/`, follow the [harbour setup](../harbour-walk/README.md#reproduce)
and build the current desktop and Android extensions. Keep the fixture,
pose file, device traces and video outside Git. Only the two device
runner variables and the Android editor path need local values.

```bash
set -e
out=$(mktemp -d)
mkdir "$out/fixture"
tar -xf docs/benchmarks/live-castle/castle.tar.xz -C "$out/fixture"
cargo build --locked --release --manifest-path voxel-jolt/Cargo.toml --bin castle_server
cargo test --locked -p voxel-core --lib terrain::crowd_grid
python3 -m unittest discover -s scripts/tests -p test_nav_lab.py
export RIVEN_NAV_TRACE="$out/room.json"
python3 scripts/physics/nav_collapse.py "$out/fixture" "$RIVEN_NAV_TRACE"
lab=scripts/physics/nav_lab.py
caffeinate -di python3 "$lab" "$out/Mac" --film
python3 "$lab" "$out/routes.apk" --export --godot "$GODOT_ANDROID"
run_routes() (
    set -e
    local device="$2" pkg=org.rivenfjord.routes
    test -z "$(adb -s "$device" shell pm path "$pkg")"
    adb -s "$device" install --no-streaming "$out/routes.apk"
    trap 'adb -s "$device" uninstall "$pkg"' EXIT
    adb -s "$device" reverse --no-rebind tcp:42910 tcp:42910
    trap 'adb -s "$device" reverse --remove tcp:42910
          adb -s "$device" uninstall "$pkg"' EXIT
    python3 "$lab" "$out/$1" --device "$device" --film
)
run_routes A16 "$A16_DEVICE"
run_routes S26 "$S26_DEVICE"
python3 scripts/physics/nav_report.py "$out" --save "$out/results.csv" --movie "$out/comparison.mp4"
```
