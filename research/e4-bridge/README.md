# E4 · Moving loads on a damaged bridge

A 10 t cart crossed the intact middle span. After a notch reduced the
right bearing from 5.000 to 0.554 m², a 5 t cart crossed safely and the
10 t cart brought down the span. All three devices released the damaged
span at step 159, with the cart 2.125 m beyond the centre.

| Crossing | Right bearing | Peak pressure | Result |
| --- | ---: | ---: | --- |
| Intact, 10 t | 5.000 m² | 0.1922 MPa | Held |
| Notched, 5 t | 0.554 m² | 1.5587 MPa | Held |
| Notched, 10 t | 0.554 m² | 1.6005 MPa | Failed at 159 |
| Notched, 10 t with reload | 0.554 m² | 1.6005 MPa | Failed at 159 |

These [twelve runs](runs.csv) used Godot 4.7.1 on Mac M5 Pro, Galaxy A16
and Galaxy S26 Ultra. The stone limit of 1.6 MPa comes from the game's
[material profile](../../rust/voxel-core/src/destruction/damage.rs).
The experiment tests game behaviour. It cannot certify a real bridge.

## What moved the load

The [castle graph](../../rust/demo/fortress/structure.gd) measures the
two patches under `Span1`. Its dead load includes the arch and the
reaction of the two rails. Each pier also supports another span, so its
total load would overstate the force on this joint.

At midspan, the left reaction rose from 917.9 to 967.0 kN after the cut.
The right reaction fell from 913.9 to 864.8 kN. The notch shifted the
right contact centroid about 0.50 m along the bridge. Its smaller area
raised the local pressure from 0.183 to 1.560 MPa even though it carried
less force. The [fixed-centroid test](../../rust/voxel-core/tests/destruction_stress.rs)
changes area alone and verifies that the reaction stays the same.

The [Rust API](../../rust/voxel-core/src/destruction/stress.rs) uses the
existing compression solver. The [independent check](../../rust/scripts/physics/bridge_lab.py)
projects the world coordinates onto the horizontal line between the two
centroids. With the left seat at zero, spacing L and load positions xᵢ,
the checks are

```text
R_left + R_right = Σ mᵢ g
R_right L        = Σ mᵢ g xᵢ
pressure         = R / area
```

The largest force error was below 0.000001 N. The largest longitudinal
moment error was 6.95 N·m against a moment of roughly 8 million N·m.
The solver stores the resultant position as a 32-bit vector. The
reference sums the individual moments in double precision. The
[geometry](geometry.csv) and [reaction traces](reactions.csv) retain
the inputs and outputs. The checker requires the same readings across
devices and saves the shared trace once.

## What triggers the fall

The [test scene](../../rust/demo/tools/bridge_load.gd) drives the cart
8.5 m in three seconds and evaluates one vertical point load per physics
step. At step 158 the right pressure was 1.599634 MPa. At 159 it reached
1.600529 MPa while both contacts were still present. Crushing the
remaining ledge leaves 8.273 MN·m about the left seat. The graph still
finds a path to the left pier, but that point support cannot balance the
moment. The scene retires the span and rails from the static graph and
releases 18 convex sections and the cart to Godot physics. The first
measured drop occurs at step 160.

This is an opt-in two-seat model with one patch per seat. It assumes
quasi-static vertical loading before release. It omits horizontal arch
thrust, wheel impulses, torsion and fatigue. The section boundaries follow
the authored arch polygon. The playable district retains its existing
section stress and delayed crushing rules.

## Recovery and engine versions

At step 110 the replay writes the right capital's voxel delta and the
current step, rebuilds the field in the same process, then checks the
restored seats and dead loads. An old contact revision must fail. The
cart follows the same prescribed path. All 300 samples of the central
section's [vertical motion](motion.csv) matched to the millimetre with
and without reload on each device. This checks a reload before collapse.
It does not cover restoring the rigid bodies in flight.

In a [second Mac run](versions.csv), the same extension under Godot 4.8
gave the same reactions and failure step. The centre drop first differed
at step 165 by 1 mm. The largest difference was 2.190 m at step 282.
At step 299 it was 13.247 m with 4.7.1 and 12.255 m with 4.8.
The cause within the runtime remains open. Use the same version for
paired motion tests and keep authoritative poses for gameplay debris.
The video compares 4.7.1 on all three devices. It pauses around the
failure and reload and does not measure real-time frame rate.

## Reproduce

Build the [extension](../../rust/docs/INTEGRATION.md) for desktop and
arm64 Android. Put the desktop library in `rust/demo/bin`. From `rust/`,
set `EDITOR` to the Godot 4.7.1 executable with matching Android export
templates and `ALT` to the 4.8 executable.

```bash
set -e
OUT="$(mktemp -d)"
cargo test --locked -p voxel-core --test destruction_stress --test destruction_contacts
"$EDITOR" --headless --path demo --fixed-fps 60 --script res://tools/load_check.gd
python3 scripts/physics/bridge_lab.py "$OUT/Mac" --film --godot "$EDITOR"
python3 scripts/physics/bridge_lab.py "$OUT/Mac48" --film --godot "$ALT" --trial reload
python3 scripts/physics/bridge_lab.py "$OUT/bridge.apk" --export --godot "$EDITOR"
```

On each unlocked test phone, check that `org.rivenfjord.bridge` and the
reverse mapping for port 42910 are absent. Install the temporary APK,
reverse device port 42910 to a free local TCP port and set `NAME` to
`A16` or `S26`. Remove the test package and mapping after the capture.

```bash
python3 scripts/physics/bridge_lab.py "$OUT/$NAME" --device "$DEVICE" --listen-port "$PORT" --film
```

After both phones finish, check the reports and compose the local movie.

```bash
python3 scripts/physics/bridge_report.py "$OUT" --alternate-mac "$OUT/Mac48" \
    --save "$OUT/report" --movie "$OUT/bridge.mp4"
```

Omit `--movie` to skip Pillow and FFmpeg. Omit `--alternate-mac` to
skip the second editor comparison.
