# Rivenfjord parser tests

This separate Cargo workspace contains five `voxel-core` test targets.
Their small starter inputs are in [seed_corpus](seed_corpus/).

| Target | Coverage |
|---|---|
| `vox_parser` | MagicaVoxel model parsing |
| `block_serializer` | Decompression and deserialization of voxel block envelopes |
| `region_file` | Block payloads stored in region files. File headers, lookup tables and sector selection remain outside the test. |
| `fastnoise2_tree` | Decoding and sampling encoded FastNoise2 trees |
| `destruction_archive` | RVT1 template loading, RVD1 source and fragment preflight, restoration and round trips |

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

For `destruction_archive`, add `-max_len=65536` after `--` to include the full
template body. The harness limits both input and declared decompressed sizes
to 64 KiB. It reads stored files directly. Each `.raw` seed contains a one-byte
tag (`T` for a template or `D` for edits) and the uncompressed record body.
For tagged inputs the harness rebuilds the checksum and LZ4 envelope after
mutation so changes reach the record reader.

## Maintain the starter inputs

From `rust/`, run `cargo run -p voxel-core --example gen_fuzz_seeds`
to rebuild the model and block examples. Review changes under
`fuzz/seed_corpus/` before committing. The FastNoise2 examples are
maintained separately.

Run `cargo test --manifest-path fuzz/Cargo.toml --test destruction_archive`
from `rust/` to check the saved template, edited source and detached fragment,
including invalid samples and materials with valid checksums. To regenerate
these seeds with the production writers, run
`cargo run --manifest-path fuzz/Cargo.toml --example gen_destruction_seeds`.
