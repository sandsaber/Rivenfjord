# Headless server

Run the voxel core in a terminal. The example changes terrain around a
viewer, sends snapshots to two simulated peers and checks the saved
blocks in a second server instance. It opens no window or network port.

## Run it

From the repository root with Rust and a native linker.

```sh
cd rust
world="$(mktemp -d)"
cargo run --locked --release -p voxel-core --example headless_server -- "$world"
```

The shell example uses Bash. Choose an empty directory for each run.
The example can write to an existing world if you reuse its path.

## Read the output

![One successful run with eight brush strokes, two peers and 1,000 reloaded blocks](../images/demos/server.svg)

The example above condenses one run. Match the final status even if
your timings and block counts differ.

| Line | What to check |
| --- | --- |
| `SERVER paging` | Blocks have loaded around the viewer. |
| `SERVER edit` | Eight strokes change blocks and trigger mesh rebuilds. |
| `SERVER replication` | Each peer receives frames for its own area. Their byte counts may differ. |
| `SERVER save` and `SERVER reload` | The writer closes and the next instance opens the same world. |
| `SERVER OK` | The round trip passed. |

## Test a real connection

From the same `rust/` directory, run the material example. This one
uses local TCP. One peer heats a timber panel and transfers it. The
second heats it again and checks the change in mass. Look for
`REPLAY OK`.

```sh
cargo run --locked -p voxel-core --example material_replay
```

The [Rust integration guide](../setup/standalone.md) describes the
dependencies and what your host needs to provide. A standalone visual
host is the next milestone in the [research plan](https://github.com/sandsaber/Rivenfjord/blob/master/research/PLAN.md#next-goal).
The other gallery scenes use Godot for display.

---

[All demos](index.md) · [Snapshot transport](../multiplayer.md) · [Rust example source](https://github.com/sandsaber/Rivenfjord/blob/master/rust/voxel-core/examples/headless_server.rs)
