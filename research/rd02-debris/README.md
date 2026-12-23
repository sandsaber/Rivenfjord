# R&D 2 · GPU debris on the harbour quay

**Decision.** Keep this experiment opt-in. The Mac and Galaxy S26 Ultra
finished a 1,048,576-fragment burst. The Galaxy A16 lost its Vulkan
device during that workload. For the same 16 pillars, the finest tested
pitches under a 33.3 ms p95 budget were 16 mm on Mac, 32 mm on S26 Ultra
and 64 mm on A16.

## Measurements

Each entry gives **draws per second / p95 frame interval in ms** from
one uncaptured 180-step run. One draw advances the simulation by exactly
1/120 s. At 10 draws per second, 1.5 s of simulated motion takes about
18 s to display. The camera follows simulation time. The film shows
separate device captures aligned by step at quarter simulation speed.
It uses the 131,072-fragment A16 recording in the failed million-fragment
slot and labels the substitution.

| Pillars | Pitch | Fragments | Mac M5 Pro | Galaxy A16 | Galaxy S26 Ultra |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 4 | 64 mm | 4,096 | 120.0 / 9.0 | 64.0 / 22.9 | 119.7 / 8.9 |
| 4 | 32 mm | 32,768 | 120.0 / 9.0 | 34.6 / 33.7 | 120.0 / 8.7 |
| 4 | 16 mm | 262,144 | 119.9 / 9.0 | 7.0 / 168.0 | 76.7 / 17.0 |
| 16 | 64 mm | 16,384 | 120.0 / 9.0 | 45.4 / 23.1 | 120.0 / 8.9 |
| 16 | 32 mm | 131,072 | 120.1 / 9.1 | 12.2 / 98.0 | 119.1 / 8.8 |
| 16 | 16 mm | 1,048,576 | 99.0 / 13.2 | Device lost | 10.4 / 171.9 |

The [26 samples](results.csv) include a ballistic control. At 32,768
fragments and 32 mm, disabling pair contacts raised A16 throughput from
34.6 to 37.7 draws/s. Both faster devices stayed near the display
ceiling. The 8 mm and 4 mm trials keep the count at 32,768 by shrinking
the pillars. They cannot establish the cost of the same volume at those
pitches. Short runs include ramp-up and settling. They do not measure
sustained equilibrium or isolated GPU kernel time.

## Simulation

The [scene](../../rust/demo/tools/debris_lab.gd) launches four or sixteen
pillars simultaneously on a paved quay. Each main pillar measures
0.512 × 1.024 × 0.512 m. Four symmetric Voronoi sites per square split
a layer into triangular prisms. A shared eight-triangle mesh rotates
into each quadrant. The [shader](../../rust/scripts/physics/debris.comp)
initializes the fragments from their indices. These regular cells model
a burst of small debris. They do not reproduce the fracture surface of
an arbitrary building.

The [render thread](../../rust/demo/tools/debris_gpu.gd) clears a head
buffer, inserts each fragment into a spatial grid and resolves contacts
from an immutable input buffer into the next state. Each invocation
writes one transform to the renderer's MultiMesh. The grid wraps on all
axes. Distant objects sharing a bin still undergo a world-space distance
test. Bin width is twice the pitch. The collision diameter is 0.92 times
the pitch, so eight bins cover every possible overlap at a given step.
A traversal stops at 64 links. Any truncation invalidates the run.

Equal-mass spheres exchange normal impulses with restitution 0.3.
Each side corrects 32% of penetration. Contacts count overlapping pairs
once per step, including persistent overlaps. Closing pairs receive
impulses. The quay and perimeter use simple planes. Spin is visual.
Discrete steps can miss fast crossings, especially at 4 mm. Simultaneous
impulses can inject energy into dense piles. The 8 m/s limiter fired
4,896 times on Mac and 5,009 times on S26 Ultra in the million-fragment
timing runs. Those are fragment-step counts. Peak overlaps reached
2,833,512 and 2,833,834 pairs per step respectively.

Two 32-byte states, a 4-byte link and a 64-byte draw record cost
132 bytes per fragment. The grid adds 16 layers of 128², 256² or
512² four-byte heads. Metrics use 32 bytes per step. The largest run
therefore needs about 148 MiB of explicit buffers. This excludes the
scene, mesh, driver and temporary allocations. No particle state enters
Jolt, network updates or saves. The separate room recovery check still
passes. Combining this effect with a live multiplayer collapse remains
an integration test for a later stage.

## Validation and failures

- A preflight places 32 pairs across grid boundaries. Half approach and
  half separate. The [runner](../../rust/scripts/physics/debris_lab.py)
  checks positions, velocities, counts and instance translations against
  the analytical step. A16 reported incorrect traversal counts in an
  earlier version. Shifting signed coordinates by a whole number of grid
  periods before conversion fixed the test on that device.
- A cubic grid concentrated too many settled fragments in the same bins.
  Allocating more bins across the floor removed traversal truncations.
  The published runs had no truncated queries or non-finite states.
- The indirect draw experiment reported triangles even with no visible
  shards. We discarded those results. The final path uses direct
  instancing and checks 8,192 viewport samples before and after hiding
  the batch. The timed interval excludes readback and recording.
- Use the same offline `glslc -O0` output for Metal and Vulkan. Optimized
  shader builds failed during Android bring-up. The final A16 surge
  passed preflight and then reported Vulkan device loss. The precise
  driver failure is unknown. A missing measurement must be declared
  explicitly in the report command.

## Detail selection

The [reporter](../../rust/scripts/physics/debris_report.py) replays an
offline choice among successful 16-pillar measurements. It selects the
finest candidate within the buffer allowance and p95 limit, excluding
pitches below one projected pixel or one step of lateral camera travel.
The near preset assumes 6 m, a 43° vertical field of view, 720 lines and
160 MiB available. The other presets test 40 m, 6 m/s, 8 MiB or a hot
device independently. These are synthetic inputs. A hot device requests
the coarsest tier. If no tier fits, omit the effect. The replay does not
change resolution in flight or predict a sustained frame rate.

## Reproduce

From `rust/`, follow the [build and device setup](../rd01-11-endurance/README.md#reproduce).
The runs used Godot 4.8 on Mac and a 4.7.1 Android export with a
1280 × 720 viewport. The following commands check the published table
and the independent Jolt room fixture.

```sh
python3 scripts/physics/debris_report.py ../research/rd02-debris/results.csv --failed-surge A16
python3 -m unittest discover -s scripts/tests -p test_debris_report.py
python3 scripts/physics/check_rooms.py "$fixture"
```

For new measurements use fresh installs. Run the Android devices in
turn. Leave the million-fragment test out on A16. Keep large captures,
application logs and APKs outside Git.

```bash
set -e
out=$(mktemp -d)
lab=scripts/physics/debris_lab.py
collect_bursts() (
    set -e
    local name="$1" trial
    shift
    for trial in scale detail budget surge; do
        if [[ "$name" == A16 && "$trial" == surge ]]; then continue; fi
        python3 "$lab" "$out/$name/timed" --trial "$trial" "$@"
        if [[ "$trial" != detail ]]; then
            python3 "$lab" "$out/$name/film" --trial "$trial" --film "$@"
        fi
    done
)
run_phone() (
    set -e
    local device="$2" pkg=org.rivenfjord.debris2
    test -z "$(adb -s "$device" shell pm path "$pkg")"
    adb -s "$device" install "$out/debris.apk"
    trap 'adb -s "$device" uninstall "$pkg"' EXIT
    adb -s "$device" reverse --no-rebind tcp:42910 tcp:42910
    trap 'adb -s "$device" reverse --remove tcp:42910
          adb -s "$device" uninstall "$pkg"' EXIT
    collect_bursts "$1" --device "$device"
)
collect_bursts Mac
python3 "$lab" "$out/debris.apk" --export --godot "$GODOT_ANDROID"
run_phone A16 "$A16_DEVICE"
run_phone S26 "$S26_DEVICE"
python3 scripts/physics/debris_report.py "$out" --failed-surge A16 \
    --save "$out/tables" --movie "$out/comparison.mp4"
```
