# Shattered Coast checkpoint · 14 December 2026

**Open task — verify the release on stable hardware.** Keep the existing
visual settings, uncapped frame rate and five terrain detail levels. A
different GPU can reveal portability problems. Only a physical Radeon
8060S can establish the 8060S targets.

## What to resume

| Checkpoint | Evidence |
|---|---|
| [db003d062](https://github.com/sandsaber/Rivenfjord/tree/db003d062c4309bdb80b1c80010ab286b1d81258) | Native code and demo used for the Linux packages. Smooth and blocky edits, runtime mesh conversion, six material profiles, support failure, editable moving fragments, checkpoints and district reloads are implemented. See the [actor guide](../../doc/source/fracture.md) and [remaining limits](../../ROADMAP.md#shattered-coast). |
| [35db0766d](https://github.com/sandsaber/Rivenfjord/tree/35db0766d90cb6b0297498fff612d535c60cb308) | [Runtime evidence](benchmarks/runtime/README.md) includes eight software Vulkan workloads, three Jolt checks and a separate 607.6 s headless test with 73 save/restore cycles, 2,679 edits and 6,110 completed jobs. These runs do not establish hardware FPS or long-term GPU stability. |
| [e6cec44fb](https://github.com/sandsaber/Rivenfjord/tree/e6cec44fbc1de145c62bbe764b63f695abe1abfd) | Benchmark supervisor with independent sensor logs and interruption records. All 43 runner and reporting tests passed. The native code and demo are unchanged since the package build. |

The Linux packages passed functional checks on Godot 4.7.2 and 4.8 with
Godot Physics and Jolt. The Rust workspace passed 2,930 default and 2,932
all-feature tests, formatting and Clippy. Both Godot versions passed the
18 default and 19 script-enabled smoke checks. These are local results.

The original desktop had five AMDGPU timeouts with device resets. Four
interrupted Rivenfjord checks. The [last isolated collapse](benchmarks/godot-4.8/README.md#reserved-window)
on an earlier revision failed even with no other Godot process detected.
The cause remains unknown. Leave this host out of uncapped tests until
the fault has been investigated. A separate compositor still shares the GPU.

## Prepare a different Linux host

Start in `rust/`. For a fresh online checkout, use the exact supervisor
revision below. If you already have the transferred source, skip the clone.

```sh
git clone https://github.com/sandsaber/Rivenfjord.git
cd Rivenfjord
git switch --detach e6cec44fbc1de145c62bbe764b63f695abe1abfd
cd rust
```

Use a dedicated desktop with Godot 4.7+ on PATH, Python 3.10+, Bash,
Vulkan and a local result directory that supports hard links. Use a
temporary filesystem that allows loading native libraries. For an exact
Godot 4.8 comparison use the same editor version for both builds.

```bash
godot --version
getconf GNU_LIBC_VERSION
python3 -m unittest discover -s scripts/tests -v
python3 scripts/benchmark-coast.py --check-host --watch-amdgpu
```

The preflight launches no renderer. Investigate a fault warning or stop
before continuing. On Linux with a different GPU vendor omit
`--watch-amdgpu` and replace `8060S` below with the actual adapter name.
The AMD monitor needs a readable systemd kernel journal. Keep competing
process checks enabled. Save open work before starting a GPU test.

Choose the demo in **one Bash session**. The transferred standard Linux
x86-64 ZIP requires glibc 2.43 or newer and `libgcc_s.so.1`. Its release
library SHA-256 is `aa953ef39b0ee7d5964456284c7ba4234913acb0e0283dcc7916dc04d0f8b996`.

```bash
# With the transferred packages on a compatible Linux x86-64 host
demo=(--demo ../packages/Rivenfjord-linux-x86_64.zip)
```

For a source checkout or an older glibc, use the native build instead.
Install the [build prerequisites](INTEGRATION.md#desktop-quick-start).
The runner builds the locked release library once per invocation.
Record the new library hash and keep its results separate.

```bash
# Alternative for a local release build
demo=(--demo demo)
```

## Run in stages

Run each stage separately. Stop at the first device fault, driver reset
or invalid trial. Keep the output even after a failure. The first stage
checks a single viewport and adapter. It does not exercise collapse.

```bash
out="$(mktemp -d "$HOME/coast-results.XXXXXXXX")"
echo "$out"
runner=(python3 scripts/benchmark-coast.py "${demo[@]}" --watch-amdgpu --adapter-contains 8060S)
"${runner[@]}" --scenarios explore --seconds 6 --warmup 2 --repeats 1 \
    --resolutions 1920x1080 --output "$out/probe"
```

Confirm the adapter, viewport, native library hash, VSync off, zero frame
cap and valid GPU samples in the JSON. Then try the previously interrupted
route with a short edit and collapse run.

```bash
"${runner[@]}" --scenarios edit,collapse --seconds 12 --warmup 2 --repeats 1 \
    --resolutions 1920x1080 --output "$out/impact"
```

Once both stages are clean, run the [full matrix](COAST_BENCH.md#run-a-matrix).
The first command below includes six ten-minute endurance trials. Allow
roughly 90 minutes plus startup time. Use only supported display sizes
and record any missing rows. Keep the blocky comparison separate.

```bash
"${runner[@]}" --scenarios legacy,explore,stream,voxelize,edit,collapse,debris,save,endurance \
    --resolutions 1920x1080,2560x1440,3840x2160 --repeats 2 --warmup 2 \
    --seconds 30 --legacy-seconds 60 --endurance-seconds 600 --output "$out/matrix"
```

```bash
"${runner[@]}" --mode blocky --scenarios edit,voxelize,save --resolutions 1920x1080 \
    --seconds 30 --warmup 2 --repeats 2 --output "$out/blocky"
```

Generate tables and charts only for completed batches.

```bash
python3 scripts/plot-coast.py --after "$out/matrix" "$out/blocky" \
    --require-process-check --output "$out/report"
```

## What to bring back

- Keep the entire output directory, including logs, JSON, CSV, traces and
  plots. Record the revision, OS, kernel, CPU, GPU, driver, RAM, Godot
  version, backend, display setup, power profile and any host changes.
  Review console logs for local paths before sharing.
- For an interruption record the UTC time, scenario, last valid sample
  and corresponding driver event. See [monitoring](COAST_BENCH.md#monitor-amdgpu-on-linux).
  Never fill a missing result with an earlier run.
- Check 1080p exploration against 144–240+ FPS and active edits against
  120+ FPS. For extreme collapse examine the 60 FPS floor using the worst
  rolling second and first impact second alongside lows, p99 and maximum
  frame time. A passing workload alone does not establish the target.
- Compare memory at equivalent points across endurance loops. Investigate
  stalls and queue growth. Repeat any proposed optimization on the same
  machine with identical workloads and graphics settings. Preserve the
  original and candidate raw data and update the [measurement report](benchmarks/README.md).

## Windows and macOS

The Linux binaries and process supervisor are Linux-specific. A native
source build can exercise the demo on another desktop. These paths still
need testing on the respective machines. Use a matching Godot executable
and native Rust toolchain from the [integration guide](INTEGRATION.md).
Run from `rust/` with the default Cargo target directory.

Windows x86-64 with MSVC, in PowerShell

```powershell
cargo build --locked --release -p voxel-gdext
if ($LASTEXITCODE -ne 0) { throw "Release build failed" }
New-Item -ItemType Directory -Force demo/bin | Out-Null
Copy-Item target/release/voxel_gdext.dll demo/bin/
```

macOS with Xcode Command Line Tools

```sh
cargo build --locked --release -p voxel-gdext &&
    mkdir -p demo/bin && cp target/release/libvoxel_gdext.dylib demo/bin/
```

Open `demo/project.godot` in the matching Godot editor and let it scan
the extension. Use the [demo controls](../demo/README.md#explore-and-edit)
to check edits, physics and save/reload. Close the editor before running
the following optional direct route with Godot on PATH.

```sh
godot --path demo --resolution 1920x1080 --disable-vsync --max-fps 0 -- --coast-bench --scenario=explore --seconds=6 --warmup=2 --mode=smooth
```

Copy the file printed after `COAST REPORT` before rerunning. Record the
console result and adapter. Direct runs lack the Linux supervisor's
process checks, kernel monitoring and build metadata. Keep them separate.
