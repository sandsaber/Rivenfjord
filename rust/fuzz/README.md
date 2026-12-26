# Rivenfjord parser tests

This separate Cargo workspace contains twelve `voxel-core` test targets.
Their small starter inputs are in [seed_corpus](seed_corpus/).

| Target | Coverage |
|---|---|
| `vox_parser` | MagicaVoxel model parsing, and the first model written into a buffer of the default channel depths, through every channel both ways a voxel is written |
| `block_serializer` | Decompression and deserialization of voxel block envelopes; serialization of the block an input describes, and its read back, raw and in every envelope |
| `region_file` | A region file on disk, in versions 3 and 4: a block payload stored and read back, a block saved as a stream saves one, a bit of the file flipped, and the file opened, read and written again |
| `fastnoise2_tree` | Decoding and sampling encoded FastNoise2 trees |
| `destruction_archive` | RVT1 template loading, RVD1 source and fragment preflight, restoration and round trips |
| `replication` | LOD0 snapshot frames, both protocol versions and exact re-encoding |
| `instance_data` | Transform decoding and round trips |
| `expression_parser` | Graph expressions and nesting limits |
| `forest_meta` | Region metadata parsing, validation and round trips |
| `blocky_id` | Block type names and attributes |
| `variant_wire` | Godot values in block metadata, and their exact re-encoding |
| `save_log` | The log of staged saves: its records, a cut end and a limit of records |

The fuzz workspace enables Zstandard alongside the LZ4 and raw envelopes.

## Run a local check

Install the nightly toolchain and `cargo-fuzz`. Run the following commands
from the repository root. The test writes new inputs to the ignored
working corpus, keeping the checked-in starter files intact.

```sh
rustup toolchain install nightly
cargo install cargo-fuzz --locked
cd rust
target=vox_parser
mkdir -p "fuzz/corpus/$target"
cp -R "fuzz/seed_corpus/$target/." "fuzz/corpus/$target/"
cargo +nightly fuzz run "$target" -- -max_total_time=60
```

Choose another target from the table to exercise a different format.
Local failure artifacts go in `fuzz/artifacts/`.

`region_file` makes its file under the system temp directory and removes it
once an input is over; a slow disk there slows the target down.

For `destruction_archive`, add `-max_len=65536` after `--` to include the full
template body. The harness limits both input and declared decompressed sizes
to 64 KiB. It reads stored files directly. Each `.raw` seed contains a one-byte
tag (`T` for a template or `D` for edits) and the uncompressed record body.
For tagged inputs the harness rebuilds the checksum and LZ4 envelope after
mutation so changes reach the record reader.

## Structured inputs

An input of `block_serializer` and `region_file` is `[8 control bytes][body]`.
The body is a block payload, which the decoder reads. The control bytes say
what block it describes — a side of at most 8 voxels, the depth of every
channel, which of them hold bytes, and the metadata — and, for `region_file`,
what file to make, where the payload goes and which bit of the file to flip.
The layout is documented in `src/structured.rs` and `src/region.rs`. An input
shorter than eight bytes reaches the decoder alone.

## Maintain the starter inputs

From `rust/`, run `cargo run -p voxel-core --example gen_fuzz_seeds`
to rebuild the model, block and FastNoise2 trees: seventeen for
`vox_parser` — one of them a file whose only root node has id -1, which the
parser refuses as upstream does — and sixteen for each of
`block_serializer` and `region_file`. Review changes under
`fuzz/seed_corpus/` before committing.

Run `cargo test --manifest-path fuzz/Cargo.toml --test seeds` from `rust/`
after changing a harness, a decoder or the seeds: every seed must parse,
round-trip or reach its region file the way its target checks. The one
seed a target refuses is named in that test; it keeps the refusal covered.

Run `cargo test --manifest-path fuzz/Cargo.toml --test destruction_archive`
from `rust/` to check the saved template, edited source and detached fragment,
including invalid samples and materials with valid checksums. To regenerate
these seeds with the production writers, run
`cargo run --manifest-path fuzz/Cargo.toml --example gen_destruction_seeds`.
