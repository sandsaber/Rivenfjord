# R&D 4.3 · When should an edit trigger a full scan?

Keep local updates for these traces. The basic selector saved 14.9%
against full scans on Galaxy A16 but lost to local updates in all 12
matched groups. Even a schedule chosen after seeing all the timings
saved only 3.1% against local on A16. Keep the selector experimental.

## Results

Median milliseconds per pair of castle traces, 89 synchronous updates.
Each row covers 12 groups. Lower is better.

| Device | Full | Local | Basic | Extended | Hindsight replay |
| --- | ---: | ---: | ---: | ---: | ---: |
| Mac M5 Pro | 35.81 | 29.76 | 29.79 | 30.09 | 28.51 |
| Galaxy A16 | 95.94 | 78.17 | 81.66 | 86.35 | 75.45 |
| Galaxy S26 Ultra | 40.01 | 32.76 | 32.49 | 32.84 | 30.99 |

The [protocol](protocol.md) requires 5% median savings and at least
10 wins out of 12 against each fixed policy, with at most a 5% p95
regression. We calculate each saving within a matched group before
taking the median. On S26 the separate medians above reverse the
paired ranking. The paired range against local ran from −26.7% to
+20.3%. Two launches per device give limited evidence about variance.

| Basic policy | Saving vs full | Wins | Saving vs local | Wins | Calibration | Replays to repay vs full |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Mac | 16.43% | 12 | −0.29% | 5 | 46.7 ms | 8 |
| A16 | 14.91% | 12 | −4.43% | 0 | 135.0 ms | 10 |
| S26 Ultra | 17.69% | 10 | −0.46% | 5 | 49.4 ms | 8 |

No device repaid calibration against local. On A16 the basic policy
also raised the paired p95 by 7.66% against full. The median p95
was 8.13 ms and the slowest update took 13.32 ms. The timer includes
validation, the journal, feature extraction, selection, conversion
and both update kernels. Input generation, audits, drawing and
recording run outside it. These times cannot predict frame rates.

On A16 basic feature extraction took 3.19 ms per pair, compared with
7.57 ms for the extended model. Basic transitions took about 0.005 ms.
The two kernels together took 14.25 ms with basic selection and
13.91 ms with fixed local updates. Each figure is a separate median.
Of 696 active consumer decisions, basic chose the slower path 181 times
and fixed local did so 123 times, priced at matched kernel timings
plus entry costs. On S26, substituting Mac coefficients offline gave
120 slower choices, the same count as the device fit. This diagnostic
does not measure execution time with a foreign calibration.

On A16 the median group mean absolute error for local face time on
the reversal trace was 131 µs with basic inputs, 539 µs with the added
face term alone and 585 µs with both extra inputs. The bridge gave
150, 143 and 174 µs respectively. The middle fit is an offline
ablation. Extra features did not reliably improve extrapolation to
large edits. Before another fit, try counting boundary changes during
journal writes and measure the remaining opportunity on longer traces.

## Model and implementation

The [Rust selector](../../rust/voxel-core/src/edition/selection.rs)
implements a one-step version of the [cost model](../adaptive-cost-model.md).
Each consumer chooses between full and local updates independently.
For each path, fit ridge regression on kernel nanoseconds with
$\lambda=0.001$ and predict $T=\max(0,x^T\beta)$. Switch from $i$ to
$j$ only when

$$
T_j + C_{i\to j} + e_i + e_j < T_i.
$$

$C$ is the measured median directional entry cost. Each $e$ is the
upper median absolute training residual for that path. This margin
discourages marginal switches. It gives no statistical guarantee.
Start full, retain full without calibration, and keep the current
mode through ticks with no occupancy changes. Both alternatives
have already paid for the current model's inputs at decision time.

For a grid of $N$ cells, let $K$ count occupancy flips and $B$ count
flipped cells touching a face of a 16³ block, including exterior faces.
Basic full uses $(1,N/4096)$. Basic local adds $(K,B)/4096$. Extended
face prediction adds $NS/(4096·256)$ to both paths, where $S$ counts
occupied samples among 256 deterministic locations before the edit.
Local face prediction also adds $D_F/4096$, with $D_F=6K-2E$ and $E$
the number of face-adjacent pairs of flips in the same direction.
Occupancy column predictors use basic inputs in both models.

The [Godot binding](../../rust/voxel-gdext/src/edit_journal.rs) owns a
bounded replay grid. Reset loads the palette snapshot and preserves the
fit. Each accepted batch advances its revision, including idle ticks.
A batch contains up to 65,536 strictly increasing ZXY indices packed
as `(index << 8) | palette`. Zero means air. Duplicate indices,
stale revisions and invalid ranges fail before mutation. Finish-only
edits update palette data without rebuilding either output.

* Bit 0 selects local visible-face masks. Mark changed cells and
  six neighbours in bitsets, then visit each marked cell once.
* Bit 1 selects local occupancy columns. Update the changed bits in
  64-bit vertical columns. A clear bit in the mode selects a full scan.
* Modes 0–3 force these combinations. Modes 4 and 5 use the basic
  and extended fits. Modes 6 and 7 gather full and local samples.

At 64³ the shared material and mask arrays use 2 MiB together, plus
32 KiB for occupancy. Local face marks cost 32 KiB on entry and
are released on exit. Column switches reuse the same storage.
The extended features need another 256 KiB of temporary signs.
These array sizes exclude journal entries, edits, replay buffers,
render data and allocator overhead. Process peak memory was not measured.

## Workloads and checks

Each launch trained on 144 synthetic observations at 16³, 32³ and
48³ with compact and distributed edits in both orders. Calibration
allows 256 observations and stops starting new training blocks after
500 ms of solver work. Each launch ran all six orders of full, local
and basic with fresh state. Extended and hindsight ran afterwards
as diagnostics. The two launches used seeds 43073 and 43074.

The [held-out traces](../../rust/demo/tools/selection_trace.gd) use
a 64³ keep and bridge. The two castle traces share seven steps.
Spreading 64 changes over 1, 8 and 64 blocks expands the local face
work to 224, 336 and 448 cells. A stress edit flips 65,533 cells
and marks 196,602. One trace waits 60 ticks before waking. The other
reverses immediately and alternates edits. We checked equal decisions
on the common prefix and compared materials, every face mask and every
occupancy bit with a dense reference after each step in separate audits.
The eight-step bridge is a separate test.

For hindsight, a two-state dynamic program per consumer minimizes
the sum of matched fixed kernel times and directional transition
charges. It starts full and forbids idle switches. We replay the
chosen modes on fresh state. The priced optimum excludes common work
and timing noise, so it cannot bound measured replay time. Python
recomputes the online and offline decisions independently.

The local movie compares full and basic runs on the same edits.
[The scene](../../rust/demo/tools/selection_stage.gd) draws instances
from the actual masks and probes occupancy at the gate. A separate
exploratory pass measures 11 publications through forced draw on Mac
or post-draw on Android, without a GPU fence. These results cover
synchronous masks and occupancy only. Jolt shapes, support, fluids,
asynchronous cancellation and production scheduling remain outside
this experiment. See the [rollout plan](../rd04-plan.md#engine-rollout-after-43).

## Evidence

* [Training rows](training.csv) and [coefficients](fit.csv)
* [Active steps](steps.csv), [decisions](decisions.csv) and [local face errors](errors.csv)
* [Group costs](groups.csv), [paired comparisons](paired.csv) and [summary](summary.csv)
* [Report generator](../../rust/scripts/physics/selection_report.py) and [tests](../../rust/scripts/tests/test_selection_lab.py)


## Reproduce

From `rust/`, follow the [build and device setup](../rd01-support/README.md#reproduce).
Build both release extensions first. The captures use Godot 4.8 on Mac
and one Godot 4.7.1 Android APK. We ran the two phones concurrently via
different local ports. These commands reuse a single port sequentially.
Use disposable installs, Pillow and FFmpeg. Keep the movie, logs, ADB
selectors and raw traces local.

```bash
set -e
cargo test --locked -p voxel-core --lib edition::selection
python3 -m unittest discover -s scripts/tests -p test_selection_lab.py
out=$(mktemp -d)
lab=scripts/physics/selection_lab.py
capture_selection() (
    local name="$1"
    shift
    python3 "$lab" "$out/${name}Timing" "$@"
    python3 "$lab" "$out/$name" "$@" --film
)
capture_selection Mac
python3 "$lab" "$out/selection.apk" --export --godot "$GODOT_ANDROID"
device_selection() (
    local device="$2" pkg=org.rivenfjord.selectionlab
    test -z "$(adb -s "$device" shell pm path "$pkg")"
    adb -s "$device" install --no-streaming "$out/selection.apk"
    trap 'adb -s "$device" uninstall "$pkg"' EXIT
    adb -s "$device" reverse --no-rebind tcp:42910 tcp:42910
    trap 'adb -s "$device" reverse --remove tcp:42910
          adb -s "$device" uninstall "$pkg"' EXIT
    capture_selection "$1" --device "$device"
)
device_selection A16 "$A16_DEVICE"
device_selection S26 "$S26_DEVICE"
python3 scripts/physics/selection_report.py "$out" --save "$out/tables" --movie "$out/comparison.mp4"
```
