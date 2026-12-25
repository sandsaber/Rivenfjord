# E5 · Reconnecting during a bridge collapse

One Rust Jolt server owned the 18 arch sections and the 10 t cart. The
driver killed it after saving step 204, before sending that step. Three
clients held step 203 and reconnected to a new process. Each received
the same 300 payloads as in the uninterrupted run.

| Client | Godot | Last step | First step after reconnect | Gap during capture |
| --- | --- | ---: | ---: | ---: |
| Mac M5 Pro | 4.8 | 203 | 204 | 466 ms |
| Galaxy A16 | 4.7.1 | 203 | 204 | 469 ms |
| Galaxy S26 Ultra | 4.7.1 | 203 | 204 | 469 ms |

The [client receipts](clients.csv) include a deliberate 400 ms pause
before launching the replacement, socket retries, rendering and capture.
These observations come from one run. They cannot predict network
latency or frame rate.

## Why replay the last 46 steps?

The [checkpoint](../../rust/voxel-jolt/src/checkpoint.rs) stores body
identities, geometry, poses, velocities, ownership generations, contact
episodes, damage and scene state. A direct load reconstructs Jolt bodies
without the live solver's internal contact history. Its first payload
matched step 204 exactly. The largest position difference among the
19 bodies was 2.779 mm at 205 and 1.947 m at 299.

The verified path reopens the pre-release state at step 158 and advances
46 steps. The server compares the reconstructed checkpoint in full and
keeps the solver that produced the match. In this experiment, concatenating
the original and replacement process logs gave the exact reference bytes
for steps 0 through 299. The [step table](steps.csv) records the reference
digest, central section drop and the direct-load control. The cold error
is the maximum Euclidean position difference at that step.

The [bridge](../../rust/voxel-jolt/src/bin/bridge_server/session.rs),
[Underflow](../../rust/voxel-jolt/src/bin/mine_server/session.rs) and
[Rift](../../rust/voxel-jolt/src/bin/rift_server/region.rs) share
`Checkpoint::replay_verified`. Each scene supplies a private base,
the expected tick, a replay limit, its ordered inputs and its payload
encoder. The helper rejects an invalid window, a step that advances the
clock incorrectly or a mismatched checkpoint. The caller publishes
only the returned world. A separate mine restart on Mac matched all
481 reference payloads after this change. Rift's two-handoff and
invalid-state tests also passed.

The live castle still selects a valid generation from two save slots.
Migrating it requires a replayable base and complete input history.
A pose checkpoint alone cannot supply either.

## Ownership and scope

- The [geometry export](../../rust/demo/tools/bridge_fixture.gd) takes
  the two measured seats, dead loads, abutments and collision shapes
  from [E4](../e4-bridge/README.md). The server embeds the
  [fixture](../../rust/voxel-jolt/src/bin/bridge_server/geometry.json)
  and regenerates the local terrain from seed 731. It runs without Godot.
- The server evaluates the moving load at 60 Hz. At step 159 the right
  seat exceeds the stone limit with an unbalanced moment. The failed
  ledge is absent from the collision mesh. The arch and attached rails
  become 18 compounds. The cart retains its horizontal velocity.
  Jolt supplies the compound centre and inertia, with only the diagonal
  stored in the portable body format.
- At step 204 the server had 26 contact pairs. The central section had
  fallen 2.262 m and was moving down at 4.679 m/s. The driver sent
  SIGKILL after the durable write. A damaged write is a separate test.
- The [clients](../../rust/demo/tools/bridge_client.gd) check the world,
  epoch, tick, ordered IDs and generations before applying a complete
  snapshot. They check the frozen nodes' positions and orientations
  against the received transforms before acknowledging. The
  [audit](../../rust/scripts/physics/bridge_rejoin_report.py) also checks
  every packet digest against the reference. This tests one authority
  with different rendering clients. It makes no claim about independent
  Jolt simulations on different CPUs.
- The trusted TCP driver waits for every client at every step. The film
  samples even steps and holds the last reference image (202) while
  the live clients show their disconnected state (203). Both rows
  resume at 204. Pauses highlight the events.

## Reproduce

From `rust/`, build the desktop and Android extensions as described in
the [integration guide](../../rust/docs/INTEGRATION.md). Use Godot 4.8
on Mac and set `ANDROID_EDITOR` to Godot 4.7.1 with matching export
templates. Use an empty output directory. The driver kills only the
test server it starts.

```bash
set -e
OUT="$(mktemp -d)"
godot --headless --path demo --script res://tools/bridge_fixture.gd -- "$OUT/geometry.json"
cmp "$OUT/geometry.json" voxel-jolt/src/bin/bridge_server/geometry.json
cargo build --release --locked --manifest-path voxel-jolt/Cargo.toml --bin bridge_server --bin mine_server
cargo test --release --locked --manifest-path voxel-jolt/Cargo.toml
python3 scripts/physics/bridge_rejoin.py "$OUT/mac-only" --film
python3 scripts/physics/bridge_rejoin.py "$OUT/span.apk" --export --godot "$ANDROID_EDITOR"
```

Check that the test package `org.rivenfjord.span` and the following
reverse mappings are absent before installing the APK on both phones.
Keep both screens unlocked. Use `adb reverse --no-rebind` with these TCP
ports. The local Mac client uses port 42918 for capture.

| Device port | Mac destination for A16 | Mac destination for S26 Ultra |
| ---: | ---: | ---: |
| 42910 | 42920 | 42922 |
| 42924 | 42924 | 42924 |
| 42925 | 42925 | 42925 |

```bash
python3 scripts/physics/bridge_rejoin.py "$OUT/movie" --a16 "$A16" --s26 "$S26" --film
python3 scripts/physics/bridge_rejoin_report.py "$OUT/movie" --save "$OUT/tables" \
    --movie "$OUT/three-devices.mp4"
```

Remove the three mappings and the test package from each device afterwards.
The report expects all three clients. Omit `--movie` to skip Pillow and
FFmpeg. Keep the APK, raw logs, checkpoints and video local.
