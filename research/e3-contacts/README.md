# E3 · Changing contacts on Raven tower

The roof stays up through three cuts. The fourth cut disconnects
`RavenEaves`, followed by `RavenSpire`. All four posts keep their feet
on the tower. Removing either endpoint of a joint would test a different
failure.

## Comparison

The [replay](../../rust/demo/tools/contact_replay.gd) uses the complete
189-member citadel. Initially 199 of 209 authored links carry load.
Both paths use the same Rust reachability and wave solver.

- **Full.** After each cut, measure all 209 authored links from the
  current fields and call the existing wave query.
- **Local and reload.** Stage the two links incident to the cut post.
  Commit the measured patches together. After cut two, write both field
  deltas to disk, clear the graph, rebuild both posts from their original
  mesh and apply the deltas. Reject the old revision. Retry each edit
  against the committed state and require an empty list of new releases.

Each hit leaves 54 solid samples in a post. The active link count falls
from 199 to 195. The [four edits](contacts.csv) account for 836 link
checks in the control and eight in the staged path. Those counts cover
the four edit proposals only. They exclude initialization, restore and
the extra retry probes. The district already sampled incident links
before E3. These counts compare work against an exhaustive reference.
They do not measure a speedup over E2. Both paths still scan the graph.

The [checker](../../rust/scripts/physics/contact_report.py) compares the
ordered active endpoint pairs, surviving sample counts and release waves
after every hit. It compares [roof displacement](motion.csv) every other
physics step at 60 Hz. Sample 69 is the final cut. The first movement
should appear at sample 70. The [paired results](comparisons.csv) show the same release
and final height on all three devices.

| Device | First motion | Paired samples | Final drop | Largest paired difference |
| --- | ---: | ---: | ---: | ---: |
| Mac M5 Pro | 70 | 120 | 2.516 m | 0 mm |
| Galaxy A16 | 70 | 120 | 2.516 m | 0 mm |
| Galaxy S26 Ultra | 70 | 120 | 2.516 m | 0 mm |

We used Godot 4.8 on macOS and 4.7.1 on Android. Motion is rounded to
millimetres. This comparison does not establish bitwise determinism or
measure frame rate.

The film uses real Godot viewport captures with a fixed simulation step
and pauses at each cut. The shortened post meshes illustrate the box cuts.
A single rigid proxy carries the eaves and spire and lands on four box
colliders. The two graph waves describe the order of support loss within
one publication. The replay restores fields in the same process, before
the fall. Separate district tests cover body ownership and reloading
a saved district in another process.

## Why the first post fell too early

At the district's 0.25 m pitch, converting a 0.65 m wide post from its
triangle solid to a sampled distance field lost the untouched contact at
its foot. A finer contact lattice alone still lost that link. Baking the
post at 0.125 m retained it.

The [field check](../../rust/voxel-core/src/destruction/volume.rs)
compares distances and paint with the original samples in a local box.
The [castle](../../rust/demo/fortress/structure.gd) includes the outer
contact samples in that box and transforms it into the member's local
frame. It uses the original solid at an untouched bearing if the source,
pose and substrate still match. Fragments and edited bearings use the
voxel field. This keeps the normal 0.25 m bake and leaves the air gap
at the top of the post open.

## Release and recovery

[contact_change](../../rust/voxel-core/src/destruction/support/contacts.rs)
returns the complete pending collapse schedule and the subset that just
lost support. The district uses the complete set to reconcile reservations
until publication. Previously released bodies own their material and
their emptied source fields leave the graph. The proposal keeps the
ordered waves before grouping members for physics.

A contact revision belongs to one live graph. A nonempty root publication,
a direct contact update, a reset or a rebuild invalidates old proposals.
The district checks this revision and the actor signatures before swapping
colliders. A restore reconstructs contacts from saved fields. No revision
token enters the save format.

The [contact regression](../../rust/demo/tools/contact_graph_check.gd)
cuts a strip through one interface, leaving two patches. Removing one
patch changes the revision while the link survives. Removing the last
patch releases two storeys. A stale request cannot replace an already
staged valid one. [Rust tests](../../rust/voxel-core/tests/support_contacts.rs)
cover parallel contacts, cycles, direct removals, repairs and invalid inputs.

## Reproduce

From `rust/`, follow the [integration guide](../../rust/docs/INTEGRATION.md)
to build the desktop extension into `demo/bin` and the Android library
into `target/aarch64-linux-android/release`. Use a fresh private directory
for the district save. The write test clears its own test slot.

```bash
set -e
OUT="$(mktemp -d)"
cargo test --locked -p voxel-core --test support_contacts --test destruction_contacts
godot --headless --path demo --fixed-fps 60 --script res://tools/contact_graph_check.gd
for mode in write read; do
    HOME="$OUT" XDG_DATA_HOME="$OUT" godot --headless --path demo --fixed-fps 60 \
        --script res://tools/district_check.gd -- "--$mode"
done
godot --headless --path demo --fixed-fps 60 --script res://tools/castle_motion_check.gd
godot --headless --path demo --fixed-fps 60 --script res://tools/castle_motion_check.gd -- --bridge
python3 scripts/physics/contact_lab.py "$OUT/Mac" --film
python3 scripts/physics/contact_lab.py "$OUT/contacts.apk" --export --godot "$ANDROID_EDITOR"
```

Use a matching editor and Android export templates. On each unlocked
test device, check that `org.rivenfjord.contacts` and the reverse mapping
for TCP port 42910 are absent. Install the test APK, reverse that port to
a free local port, and run the following command with `NAME` set to
`A16` or `S26`. Remove the test package and mapping afterwards.

```bash
python3 scripts/physics/contact_lab.py "$OUT/$NAME" --device "$DEVICE" --listen-port "$PORT" --film
```

After both runs, compose the comparison locally with Pillow and FFmpeg.
Omit `--movie` to validate the captures and export only the tables.

```bash
python3 scripts/physics/contact_report.py "$OUT" --save "$OUT/report" --movie "$OUT/three-devices.mp4"
```
