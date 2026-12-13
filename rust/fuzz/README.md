# Rivenfjord parser tests

This separate Cargo workspace contains four `voxel-core` test targets.
Their small starter inputs are in [seed_corpus](seed_corpus/).

| Target | Coverage |
|---|---|
| `vox_parser` | MagicaVoxel model parsing |
| `block_serializer` | Decompression and deserialization of voxel block envelopes |
| `region_file` | Block payloads stored in region files. File headers, lookup tables and sector selection remain outside the test. |
| `fastnoise2_tree` | Decoding and sampling encoded FastNoise2 trees |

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

## Maintain the starter inputs

From `rust/`, run `cargo run -p voxel-core --example gen_fuzz_seeds`
to rebuild the model and block examples. Review changes under
`fuzz/seed_corpus/` before committing. The FastNoise2 examples are
maintained separately.
