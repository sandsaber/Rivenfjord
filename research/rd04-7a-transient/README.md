# R&D 4.7a · One change set per step

The synchronous grid replay can now update four consumers in one pass
without retaining change history. Compared with the retained journal,
the transient path saved **19.61–26.72% of CPU replay time in the castle**
and **5.86–6.07% in the mine**. Compared with the existing independent
readers, no rendered scene met the [promotion criteria](protocol.md).
Keep the default unchanged.

## Three ways to distribute the same edits

The [writer](../../rust/voxel-core/src/edition/grouping.rs) resolves
overlapping impacts and movement first. It emits one before and after
value per changed cell. All arms pay for that work. Step 7 rebuilds
the world from its source state during a fall.

| Policy | How consumers find their work | History |
| --- | --- | --- |
| A · independent | Face, collision, support and aperture readers filter the same batch separately. Support and aperture can stop on the first relevant edit. | None |
| C · retained | The region journal sorts the changes by coordinate, updates revisions and exposes the latest entry to one dispatch loop. | Bounded |
| T · transient | The same dispatch loop borrows the writer's batch in its original order, then releases it. | None |

T skips the journal's extra sort, revision and retention work. The
writer still consolidates simultaneous falls and edits. On a policy
switch into T, the lab drops its private journal after validating the
incoming step. This change does not clear other journals or remove
history needed by asynchronous readers.

A versus T tests the net effect of fusing the readers. C versus T
also changes traversal order, allocation lifetime, cache locality and
the cost of measuring journal capacity. It cannot isolate the cost of
retaining bytes alone. The [boundary tests](../../rust/voxel-core/tests/grouping.rs)
cover 65,536 and 65,537 changes, an ordinary step and a reload. C falls
back to independent processing above that limit. The largest timed
batch in the castle had 1,523 changes and the mine peaked at 246.

## Primary result with rendering

The [summary](summary.csv) and [12 pairs per scene and device](paired.csv)
use the same 24 steps as [4.7](../rd04-7-grouping/README.md).
Positive savings mean T was faster. The p95 and opening columns are
regressions relative to A, so a positive value there means slower.
A pass needs at least 5% median savings, 10 wins, at most 5% regression
on both latency checks and the exact-state and image checks.

| Device | Scene | T vs A | Wins vs A | Frame p95 change | Opening time change | T vs C |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Mac M5 Pro | Castle | −0.16% | 5 | −1.08% | +3.81% | −0.49% |
| Mac M5 Pro | Mine | −2.27% | 4 | −1.05% | +2.25% | −4.51% |
| Galaxy A16 | Castle | −2.96% | 4 | +0.19% | +18.72% | −7.30% |
| Galaxy A16 | Mine | +2.21% | 7 | +1.76% | +0.68% | +0.68% |
| Galaxy S26 Ultra | Castle | +1.00% | 9 | −1.33% | −1.20% | −0.03% |
| Galaxy S26 Ultra | Mine | +0.14% | 6 | +0.07% | +0.31% | −0.10% |

In the first Mac process, five castle groups took roughly 196 ms
per arm. In the last group T took 184.25 ms, A took 39.37 ms and C
took 25.44 ms, in that order. Most of the next process ran at a
different cadence. We kept the transition and all outliers. The
cause is unknown. Use within-group differences instead of dividing
unpaired medians.

In the [separate Mac repeat](repeat.csv) after all other tests,
the 24-step castle replays took 194.73–196.78 ms across all three
policies. T saved 0.02% against A with six wins, and lost 0.13% in
the mine with three wins. Neither scene passed. The [repeat frame
intervals](repeat_frames.csv) show steadier pacing. This session
does not replace or pool with the original measurements.

## CPU results without rendering

The [CPU table](cpu.csv) includes writer work, change tracking,
recomputation, water transfer and the mid-fall reload. Each time is
a median for the full scene in milliseconds. Each percentage is a
median of within-group savings. The two operations need not agree
in sign when times vary.

| Device | Scene | A | C | T | T vs A | T vs C |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Mac | Castle | 1.619 | 2.163 | 1.572 | +2.95% | +26.72% |
| Mac | Mine | 0.513 | 0.544 | 0.517 | +1.36% | +6.07% |
| A16 | Castle | 5.667 | 7.027 | 5.661 | +0.72% | +19.61% |
| A16 | Mine | 2.310 | 2.433 | 2.316 | +0.62% | +6.00% |
| S26 Ultra | Castle | 1.714 | 2.291 | 1.685 | +0.91% | +25.64% |
| S26 Ultra | Mine | 0.626 | 0.665 | 0.627 | −0.57% | +5.86% |

The [scale controls](models.csv) vary resident blocks and spread
independently. They do not show a consistent CPU advantage over A.
For example, on A16, spreading the same 64 writes across 1, 8 and
64 of 64 resident blocks yielded +2.44%, −1.41% and +3.57%.
The small controls run in microseconds and are sensitive to noise.

T and A used the same retained array capacity on every step. Relative
to C, T reduced the measured peak by 658,656 bytes in the castle and
61,824 bytes in the mine. The counter covers core arrays and retained
change and revision buffers. It excludes scratch space, allocator
overhead, engine allocations and GPU memory.

## How much of the rendered time can tracking explain?

For group g and baseline X, let D be the elapsed time through the last
post-draw and H the time spent dispatching changes in that same run.
Sum the 24 disjoint tracking intervals once. The journal timer is
nested inside H. Define the observed savings and the tracking share as

$$
s_g(X,T)=100\frac{D_g(X)-D_g(T)}{D_g(X)},\qquad
u_g(X)=100\frac{\sum_{k=1}^{24}H_{g,k}(X)}{D_g(X)}.
$$

If all other work and scheduling stay fixed and each removed microsecond
saves at most one microsecond of wall time, eliminating tracking entirely
would save at most u. Crossing a display deadline, changing cache
behaviour or shifting other work can invalidate that model. Use it
as a diagnostic. The [frame measurements](frames.csv) determine the
actual decision.

| Device | Scene | A share | C share | T share |
| --- | --- | ---: | ---: | ---: |
| Mac | Castle | 0.397% | 2.786% | 0.165% |
| Mac | Mine | 0.177% | 0.485% | 0.144% |
| A16 | Castle | 0.129% | 0.852% | 0.107% |
| A16 | Mine | 0.055% | 0.184% | 0.049% |
| S26 Ultra | Castle | 0.346% | 1.913% | 0.250% |
| S26 Ultra | Mine | 0.059% | 0.251% | 0.063% |

The median share for A was below 0.4% in each scene. Full face
publication still submitted 26,931,328 bytes across 19 castle updates
and 2,015,488 bytes across 16 mine updates. These are logical instance
bytes. Profile emission, copying and submission separately before
attributing any delay to GPU bandwidth.

## Correctness and captures

The [runner](../../rust/scripts/physics/transient_lab.py) requests
policies 5, 7 and 8 through the [same scene](../../rust/demo/tools/grouping_lab.gd).
Two timing processes per device each run all six orders once, after
an audit against the full reference. The process names independent and
retained select the order seed only. Both run all three policies.
Setup is [timed separately](cold.csv). Frame intervals include draw
waits. Opening latency ends at post-draw on the first update that
admits water after closure. Mac disables VSync. Android uses normal
display pacing. Temperatures were not logged continuously. Both
phones reported thermal status 0 before measurement and before
capture. Mac reported nominal state on either side of the timing runs.

The full state, contact counts, support, openings, material changes,
mask work and water accounting matched. The test uses 64³ grids,
vertical lattice motion and two reservoirs. It does not test continuous
Jolt collisions, granular dynamics or a network restart. Two Mac screens
were excluded, one before and one after adding the in-frame tracking
timer. The original 4.7 runner also passed a six-order regression check.

The [movie](../../rust/scripts/physics/transient_movie.py) uses the
first three recordings per device. Of 432 same-device JPEG triplets,
431 matched byte for byte. In the first mine image on A16, frame 72
of the capture, T differed from A and C at 2,978 of 921,600 pixels.
The maximum absolute channel difference after JPEG decoding was 10
on a scale from 0 to 255. This fails the exact image gate.

In the [repeat](images.csv) with the same APK, C and T matched each
other throughout. A changed against its own first recording on the
first castle image and five mine images. Holding the scene for eight
initial draws gave 72 matching castle triplets and 71 matching mine
triplets. A differed on the first mine image. The effect did not
consistently follow T. Its cause is unresolved. The repeat and the
warm-up diagnostic leave the original result intact.

In the image table, same-arm comparisons refer to the first recording
against the repeat. Different arms refer to the same capture session.
The changed pixel count sums pixel differences over affected frames
in a pair. The [validator](../../rust/scripts/physics/transient_report.py)
checks the recorded events and face payload lengths separately.

## Reproduce

From `rust/`, follow the [build and device setup](../rd01-support/README.md#reproduce).
The runs used Godot 4.8 on Mac and 4.7.1 on Android with release
extensions. Install Pillow and FFmpeg for the report and movie.
Keep device selectors, APKs, logs and images outside the repository.
The commands use one port sequentially. In the original session
some device runs overlapped on separate ports.

```bash
set -e
cargo test --locked -p voxel-core --test grouping
python3 -m unittest discover -s scripts/tests -p test_transient_lab.py
out=$(mktemp -d)
lab=scripts/physics/transient_lab.py
capture_transient() (
    local name="$1"
    shift
    python3 "$lab" "$out/${name}Timing" "$@"
    python3 "$lab" "$out/$name" "$@" --film
)
phone_transient() (
    local name="$1" device="$2" apk="$3" pkg=org.rivenfjord.transient
    test -z "$(adb -s "$device" shell pm path "$pkg")"
    adb -s "$device" install --no-streaming "$apk"
    trap 'adb -s "$device" uninstall "$pkg"' EXIT
    adb -s "$device" reverse --no-rebind tcp:42910 tcp:42910
    trap 'adb -s "$device" reverse --remove tcp:42910
          adb -s "$device" uninstall "$pkg"' EXIT
    if test "$#" -eq 3; then
        capture_transient "$name" --device "$device"
    else
        python3 "$lab" "$out/$name" --device "$device" --film
    fi
)
python3 "$lab" "$out/screen" --trial independent
python3 "$lab" "$out/test.apk" --export --godot "$GODOT_ANDROID"
phone_transient A16 "$A16_DEVICE" "$out/test.apk"
capture_transient Mac
phone_transient S26 "$S26_DEVICE" "$out/test.apk"
phone_transient recheck/A16 "$A16_DEVICE" "$out/test.apk" film
python3 "$lab" "$out/settled.apk" --export --settle-capture --godot "$GODOT_ANDROID"
phone_transient settled/A16 "$A16_DEVICE" "$out/settled.apk" film
python3 "$lab" "$out/repeat/MacTiming"
python3 scripts/physics/transient_report.py "$out" --save "$out/tables" \
    --repeat "$out/repeat" --recheck "$out/recheck" --settled "$out/settled" \
    --movie "$out/comparison.mp4"
```
