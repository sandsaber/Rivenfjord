# C4 · Selecting an update policy before an edit

Keep the fixed local paths. The selector saved 83–86% against full
recomputation on the two held-out workloads. It failed the [adoption
rule](protocol.md) against both local policies on all three devices.
The full path never won a decision. The model chose between separate
and fused readers of a temporary change list.

## Measured times

Median milliseconds for a bridge sequence and a spread sequence together.
Each device ran three fresh processes with four balanced orders apiece.
The first four columns include the owner loop. Hindsight uses per-step
timers. The fit runs once per launch and is excluded from all five columns.

| Device | Full | Independent | Shared | Adaptive | Hindsight | Fit |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Mac M5 Pro | 20.967 | 3.131 | 3.048 | 3.049 | 3.025 | 106.044 |
| Galaxy A16 | 77.050 | 12.576 | 12.481 | 12.762 | 12.006 | 417.134 |
| Galaxy S26 Ultra | 27.095 | 3.843 | 3.734 | 3.755 | 3.720 | 131.788 |

The [paired comparisons](comparison.csv) measure savings within each
order. Adaptive lost to shared by median margins of 0.083%, 2.316% and
0.562%, respectively. It won 5, 2 and 1 of 12 pairs. Four pairs in
one process share a calibration. Small differences can be noise.

The [application driver](../../rust/demo/tools/policy_lab.gd) freezes
six cost buckets after the slab run. Mac and S26 switched twice per
pair. A16 stayed independent in two launches and switched twice in
the third. The [estimated switching charge](fit.csv) on A16 ranged
from 3 to 5.5 µs. Nonpositive medians clamp to zero, as on Mac and
S26. The timer resolves microseconds, so zero does not establish a
free switch. Each timed adaptive step includes classification,
selection and the actual kernel. Adding the estimate again to its
measured duration would double count the transition.

The [hindsight calculation](../../rust/scripts/physics/policy_report.py)
starts in independent mode for each workload. It minimizes the sum of
[measured step costs](steps.csv) and a charge for changing policy.
It excludes feature extraction and fitting. Compare with [measured
runs](runs.csv) as an estimate of remaining opportunity. The CPU
comparison covers neither drawing nor Jolt. Both holdouts have zero
loose cells. C5 must exercise falling components and a mid-fall reload.

## Reproduce

From `rust/`, follow the [build and device setup](../rd01-support/README.md#reproduce).
Use the Mac release extension and Android arm64 build. We used Godot 4.8
on Mac and 4.7.1 on Android. Set device selectors locally. Keep raw logs
and temporary packages outside Git.

```bash
set -e
out=$(mktemp -d)
lab=scripts/physics/policy_lab.py
python3 "$lab" "$out/MacTiming"
python3 "$lab" "$out/app.apk" --export --godot "$GODOT_ANDROID"
device_run() (
    pkg=org.rivenfjord.policy
    device="$2"
    test -z "$(adb -s "$device" shell pm path "$pkg")"
    adb -s "$device" install --no-streaming "$out/app.apk"
    trap 'adb -s "$device" uninstall "$pkg"' EXIT
    adb -s "$device" reverse --no-rebind tcp:42910 tcp:42910
    trap 'adb -s "$device" reverse --remove tcp:42910
          adb -s "$device" uninstall "$pkg"' EXIT
    python3 "$lab" "$out/${1}Timing" --device "$device"
)
device_run A16 "$A16_DEVICE"
device_run S26 "$S26_DEVICE"
python3 scripts/physics/policy_report.py "$out" --save "$out/tables"
python3 -m unittest discover -s scripts/tests -p test_policy_lab.py
```
