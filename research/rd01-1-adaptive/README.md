# R&D 1.1 · Choosing a voxel support pass

[C6](../c6-rollout/README.md) later enabled bounded adaptive support
for repeated anchored queries. The measurements below use the original
explicit policies.

**Decision at 1.1.** Keep adaptive support opt-in. Across the four sequences,
it took less support time than either fixed policy on each device.
The two indexed modes were close on the tower. The new policy mainly
avoided expensive local searches after cuts through load-bearing walls
and piers. The wider edit cost still dominates on the house and bridge.

## Results

Median support time in milliseconds. Each structure has 17 edits.
The four-structure row combines 68 edits per repetition. Ratios divide
the original full scan by adaptive support. Higher is better.

| Device | Structure | Full | Incremental | Adaptive | Full / adaptive |
| --- | --- | ---: | ---: | ---: | ---: |
| Mac | Tower | 2.460 | 1.137 | 1.143 | 2.15× |
| Mac | Bridge | 2.053 | 1.421 | 1.127 | 1.82× |
| Mac | House | 3.547 | 2.739 | 2.102 | 1.69× |
| Mac | Solid | 0.622 | 1.089 | 0.598 | 1.04× |
| Mac | All | 8.759 | 6.470 | 4.945 | 1.77× |
| Galaxy A16 | Tower | 7.372 | 4.486 | 4.487 | 1.64× |
| Galaxy A16 | Bridge | 6.236 | 5.271 | 3.633 | 1.72× |
| Galaxy A16 | House | 10.695 | 10.082 | 6.853 | 1.56× |
| Galaxy A16 | Solid | 1.913 | 4.400 | 1.948 | 0.98× |
| Galaxy A16 | All | 26.550 | 24.264 | 16.934 | 1.57× |
| Galaxy S26 Ultra | Tower | 2.670 | 1.461 | 1.472 | 1.81× |
| Galaxy S26 Ultra | Bridge | 2.304 | 1.892 | 1.339 | 1.72× |
| Galaxy S26 Ultra | House | 5.010 | 4.677 | 3.073 | 1.63× |
| Galaxy S26 Ultra | Solid | 0.877 | 2.080 | 0.875 | 1.00× |
| Galaxy S26 Ultra | All | 10.843 | 10.022 | 6.781 | 1.60× |

The wider timer includes the edit and CPU rebuild in milliseconds.
These are totals over the same 68 edits. Small differences in this
table are hard to separate from variation between processes.

| Device | Full | Incremental | Adaptive |
| --- | ---: | ---: | ---: |
| Mac | 2,228.6 | 2,248.0 | 2,221.3 |
| Galaxy A16 | 9,337.9 | 9,271.9 | 9,265.6 |
| Galaxy S26 Ultra | 3,297.7 | 3,318.5 | 3,217.8 |

The S26 Ultra's full-scan house medians were 3.968 and 6.305 ms in
the two orders. The corresponding adaptive medians were 2.979 and
3.211 ms. The combined figures describe this session. We did not
control temperature or clock frequency.

### Where the decision helped

The tower stayed indexed. On both the bridge and house, edit 14
crossed the repair limit. The abandoned searches checked 18,012 and
29,094 neighbours respectively. The next three cuts used the full
scan. On Mac the first bridge pier cost 146.7 µs with the switch,
99.3 µs full and 93.8 µs incremental. The controller lost on that
edit but won over the whole sequence.

The solid block stayed on the full path for all 17 edits. This avoids
the wide-cut regression from R&D 1. The following numbers isolate edit
14 of this experiment, in microseconds.

| Device | Full | Incremental | Adaptive |
| --- | ---: | ---: | ---: |
| Mac | 38.7 | 286.5 | 37.6 |
| Galaxy A16 | 115.9 | 1225.1 | 119.1 |
| Galaxy S26 Ultra | 51.5 | 603.9 | 52.2 |

### What still costs time

The [projection code](../../rust/voxel-core/src/destruction/source.rs)
can perform a nearest-surface lookup at each corner for nonuniform
colours. In a separate Mac diagnostic we filled the source vertex
colour array with white before preparation, preserving positions,
indices and edit coordinates. Over six adaptive repeats the house
edit total fell from 1,916 to 492 ms and the bridge from 318 to 93 ms
against the first coloured process. The tower and solid controls
changed by under 0.5 ms. The first paired sequence kept its occupancy
counts, brush changes, fragment counts and support regions. This
changes the appearance and only helps locate the cost. All reported
comparisons and video use the original colours.

Next, measure repeated projection queries on shared vertices. Check
material and colour seams against the uncached output. For support
itself, test longer sequences that outlast the four-pass cooldown and
reserve unseen structures for evaluation.

## Selection rule

[Adaptive support](../../rust/voxel-core/src/destruction/support/incremental.rs)
uses occupancy and observed work. Given grid size N and current occupied
count S, it prefers the full scan when 3S ≥ N. After a dense scan, that
choice persists while 4S ≥ N. This gap keeps a cut near one third from
triggering an immediate index build. In a pilot without that gap, the
solid block paid for an index one edit before separation. We added the
second threshold after observing that case. These scenes are development
workloads, not a held-out evaluation.

For sparse volumes, an anchor forest starts cold as in [R&D 1](../rd01-support/README.md).
The limit is max(64, floor(N / 48)) samples. If the sign-change journal
exceeds it, skip replay. Otherwise count invalidated descendants after
each six-neighbour expansion. Exceeding the limit discards the partial
forest before any fragments are extracted. The reference flood then
reads the edited field, including the stroke that triggered the switch.
The next four eligible sparse passes use full scans. A subsequent pass
can build a fresh forest. This limit bounds discovery work. It does
not cap fragment extraction, mesh time or total latency.

The policy uses no clock, device name or scene label. For the same
field and cache history each device should choose the same path.
Restoring a save or changing modes can change the next choice because
the index is transient. Decisions must preserve the parent field and
the order and contents of fragments. The default remains a full scan.
Ground contact and moving objects keep their existing support rules.

## Method

The [scene](../../rust/demo/tools/adaptive_case.gd) uses 0.125 m samples
and bottom-face anchors. Each trial runs four sequences in fixed order.

* Raven repeats the curved cuts, repair and panel release from R&D 1.
* A timber bridge loses material along the deck. A repair precedes four
  pier cuts, ending with the deck falling as one piece.
* A hollow merchant house combines the town wall panels, upper floor,
  roof and eave beams. A facade repair precedes four cuts through the
  lower walls. The upper room must stay attached until the last cut.
* A 3 × 4 × 3 m block receives surface cuts and a repair. Edit 14 leaves
  a narrow path around a wide slot, edit 15 restores it and the final two
  edits separate the upper block. This uses the scene's padding and
  edit history, unlike the isolated fresh-fork probe in R&D 1.

A, B and C denote full, incremental and adaptive. Each device runs
ABC then CBA in fresh Godot processes. Each process runs six fresh
forks per geometry. The [table](measurements.csv) holds one row per
sequence. `support_ns` sums the 17 support calls, including index builds,
abandoned discovery, full scans and fragment extraction. `edit_us`
sums brush application through synchronous remeshing and poll. It
excludes tile draining, upload, hashing, physics playback and rendering.
`cut14_ns` records support time at edit 14. For the combined workload
we sum the four sequences at the same repeat index within each process,
then take the median over 12 sums. The individual rows report medians
over 12 sequences each.

The [reporter](../../rust/scripts/physics/adaptive_report.py) checks
wall counts and parent and ordered fragment delta hashes against the
first full Mac sequence. It also checks the chosen path, region size
and neighbour visits across repeats, devices and captures. There are
7,344 timed observations and 612 captured states. Video comes from
separate runs on each device. The capture process gives mesh publication
a larger budget to finish each stroke before readback. The film aligns
every second 60 Hz simulation tick, plays at half speed with holds,
and shows median support times from the separate measurements.
It does not compare rendering speed or network synchronization.

The host uses Apple M5 Pro, Godot 4.8 and the release extension. Both
Android clients use the Godot 4.7.1 exporter and ARM64 release extension.
The fixed scene order, back-to-back processes, shared thermal state and
one physical device per model limit the conclusions. Timed runs on
different devices overlapped, with each device running its own solver.
The separate Mac film preceded its timed runs. The phone films followed
their respective timed runs. Small differences
need confirmation in independent sessions.

## Reproduce

Run from `rust/`. To read the published table or test the policy locally,

```sh
python3 scripts/physics/adaptive_report.py ../research/rd01-1-adaptive/measurements.csv
cargo test --locked -p voxel-core --test destruction_incremental
python3 -m unittest discover -s scripts/tests -p test_adaptive_report.py
```

For a fresh comparison use the [R&D 1 setup](../rd01-support/README.md#reproduce)
through the desktop and Android extension builds. With the same tool
paths and two disposable test installs, run the following in Bash.

```bash
set -e
out=$(mktemp -d)
lab=scripts/physics/adaptive_lab.py
run_adaptive_trials() {
    local folder="$out/$1"
    shift
    python3 "$lab" "$folder/ABC" "$@"
    for policy in adaptive incremental full; do
        python3 "$lab" "$folder/CBA" "$@" --trial "$policy"
    done
    python3 "$lab" "$folder/film" "$@" --film
}
run_adaptive_trials Mac
python3 "$lab" "$out/probe.apk" --export --godot "$GODOT_ANDROID"
run_adaptive_phone() {
    adb -s "$2" install "$out/probe.apk"
    adb -s "$2" reverse --no-rebind tcp:42910 tcp:42910
    run_adaptive_trials "$1" --device "$2"
    adb -s "$2" reverse --remove tcp:42910
    adb -s "$2" uninstall org.rivenfjord.supportlab
}
run_adaptive_phone A16 "$A16_DEVICE"
run_adaptive_phone S26 "$S26_DEVICE"
python3 scripts/physics/adaptive_report.py "$out" --csv "$out/measurements.csv" \
    --movie "$out/comparison.mp4"
```
