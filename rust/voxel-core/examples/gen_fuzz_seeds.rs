//! Generates starter corpora for the `cargo fuzz` targets in `rust/fuzz/`.
//!
//! The fuzz crate git-ignores its working corpus (`fuzz/corpus/`), so valid
//! seed inputs live under `rust/fuzz/seed_corpus/` and are produced here:
//!
//! ```sh
//! cd rust
//! cargo run -p voxel-core --example gen_fuzz_seeds
//! cargo +nightly fuzz run vox_parser fuzz/seed_corpus/vox_parser
//! ```
//!
//! Seeds are small VALID inputs — one per parser path — which libFuzzer
//! mutates from. They shrink the time the fuzzer spends rediscovering the
//! basic format structure.
//!
//! Seventeen go to `vox_parser`, one of them a file whose only root node
//! has id -1, which the parser refuses as upstream does, and sixteen
//! to each of `block_serializer` and `region_file`.
//! Of `fastnoise2_tree` the six trees checked in before stay, and ten more
//! are written here. An input of the two block targets starts with eight
//! control bytes that say what block it describes and where its payload
//! goes; their layout is the one `fuzz/src/structured.rs` and
//! `fuzz/src/region.rs` document, and `fuzz/tests/seeds.rs` runs every seed
//! through the check of its target.

use std::fs;
use std::path::PathBuf;

use voxel_core::format::vox::{self, VoxelValues};
use voxel_core::generators::fast_noise2::Tree;
use voxel_core::math::{Color8, Vector3i};
use voxel_core::storage::voxel_buffer::MAX_CHANNELS;
use voxel_core::storage::{ChannelDepth, MetadataValue, VoxelBuffer, VoxelFormat};
use voxel_core::streams::block_serializer;
use voxel_core::streams::compressed_data::Compression;
use voxel_core::streams::region::format::{
    RegionFormat, HEADER_CHECKSUM_SIZE, PALETTE_SIZE_IN_BYTES,
};

fn seed_dir(target: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../fuzz/seed_corpus")
        .join(target);
    fs::create_dir_all(&dir).expect("create seed_corpus dir");
    dir
}

fn write_seed(target: &str, name: &str, bytes: &[u8]) {
    let path = seed_dir(target).join(name);
    fs::write(&path, bytes).expect("write seed");
    println!("wrote {} ({} bytes)", path.display(), bytes.len());
}

/// The control bytes of an input in front of its body.
fn structured(control: [u8; 8], payload: &[u8]) -> Vec<u8> {
    let mut input = control.to_vec();
    input.extend_from_slice(payload);
    input
}

fn main() {
    vox_seeds();
    block_seeds();
    region_seeds();
    fastnoise2_seeds();
}

// ---------------------------------------------------------------------------
// vox_parser: files with what the parser and the loader read — models of
// many sizes, a palette, a scene graph, materials.
// ---------------------------------------------------------------------------

type Chunk = (&'static [u8; 4], Vec<u8>);

/// A `.vox` file out of chunks: a tag, the size of its content, a size of
/// children the parser does not read, and the content.
fn vox_file(version: u32, chunks: &[Chunk]) -> Vec<u8> {
    let mut vox = b"VOX ".to_vec();
    vox.extend_from_slice(&version.to_le_bytes());
    for (tag, content) in chunks {
        vox.extend_from_slice(*tag);
        vox.extend_from_slice(&(content.len() as u32).to_le_bytes());
        vox.extend_from_slice(&0u32.to_le_bytes());
        vox.extend_from_slice(content);
    }
    vox
}

fn u32s(values: &[u32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn size(x: u32, y: u32, z: u32) -> Chunk {
    (b"SIZE", u32s(&[x, y, z]))
}

/// Every voxel of a box, in order, a color each.
fn box_voxels(size: [u32; 3]) -> Vec<(u8, u8, u8, u8)> {
    let mut voxels = Vec::new();
    for z in 0..size[2] {
        for y in 0..size[1] {
            for x in 0..size[0] {
                let color = (x + y * 3 + z * 7) % 255 + 1;
                voxels.push((x as u8, y as u8, z as u8, color as u8));
            }
        }
    }
    voxels
}

fn xyzi(voxels: &[(u8, u8, u8, u8)]) -> Vec<u8> {
    let mut chunk = u32s(&[voxels.len() as u32]);
    for &(x, y, z, color) in voxels {
        chunk.extend_from_slice(&[x, y, z, color]);
    }
    chunk
}

fn dictionary(items: &[(&str, &str)]) -> Vec<u8> {
    let mut dict = u32s(&[items.len() as u32]);
    for (key, value) in items {
        for text in [key, value] {
            dict.extend_from_slice(&(text.len() as u32).to_le_bytes());
            dict.extend_from_slice(text.as_bytes());
        }
    }
    dict
}

/// The 255 colors of a palette, a color a component, and the reserved word.
fn rgba(colors: [u8; 4]) -> Vec<u8> {
    let mut chunk = Vec::new();
    for _ in 1..256 {
        chunk.extend_from_slice(&colors);
    }
    chunk.extend_from_slice(&[0; 4]);
    chunk
}

/// Writes a file the parser reads, whose first model goes into a buffer of
/// the default depths through every channel, both as indexes and as colors.
fn vox_seed(name: &str, bytes: Vec<u8>) {
    let data = vox::parse(&bytes).unwrap_or_else(|error| panic!("{name} must parse: {error:?}"));
    for channel in 0..MAX_CHANNELS {
        for values in [VoxelValues::Index, VoxelValues::PackedColor] {
            let mut voxels = VoxelBuffer::with_size(Vector3i::zero());
            let written = vox::write_model(&data, &mut voxels, channel, values);
            assert_eq!(
                written.is_err(),
                data.models.is_empty(),
                "{name}: writing the first model"
            );
            if let Some(model) = data.models.first() {
                assert_eq!(voxels.size(), model.size, "{name}: the buffer's size");
            }
        }
    }
    write_seed("vox_parser", name, &bytes);
}

fn vox_seeds() {
    // A minimal valid MagicaVoxel file: magic, version, MAIN{SIZE, XYZI}.
    let mut vox: Vec<u8> = Vec::new();
    vox.extend_from_slice(b"VOX ");
    vox.extend_from_slice(&150u32.to_le_bytes());
    vox.extend_from_slice(b"MAIN");
    vox.extend_from_slice(&0i32.to_le_bytes());
    vox.extend_from_slice(&48i32.to_le_bytes());
    vox.extend_from_slice(b"SIZE");
    vox.extend_from_slice(&12i32.to_le_bytes());
    vox.extend_from_slice(&0i32.to_le_bytes());
    vox.extend_from_slice(&4u32.to_le_bytes());
    vox.extend_from_slice(&4u32.to_le_bytes());
    vox.extend_from_slice(&4u32.to_le_bytes());
    vox.extend_from_slice(b"XYZI");
    vox.extend_from_slice(&12i32.to_le_bytes());
    vox.extend_from_slice(&0i32.to_le_bytes());
    vox.extend_from_slice(&2u32.to_le_bytes());
    vox.extend_from_slice(&[0, 0, 0, 1]);
    vox.extend_from_slice(&[1, 0, 0, 5]);
    vox_seed("minimal_valid.vox", vox);

    vox_seed(
        "model_1x1x1.vox",
        vox_file(150, &[size(1, 1, 1), (b"XYZI", xyzi(&[(0, 0, 0, 255)]))]),
    );
    vox_seed(
        "model_8x8x8_full.vox",
        vox_file(
            150,
            &[size(8, 8, 8), (b"XYZI", xyzi(&box_voxels([8, 8, 8])))],
        ),
    );
    // A model with a side of 32, the longest that is written into every
    // channel. Seeds stay under the 4096 bytes a fuzz run keeps of an input.
    vox_seed(
        "model_2x32x4.vox",
        vox_file(
            150,
            &[size(2, 32, 4), (b"XYZI", xyzi(&box_voxels([2, 32, 4])))],
        ),
    );
    // The longest side a model can have.
    vox_seed(
        "model_256x1x1.vox",
        vox_file(
            150,
            &[size(256, 1, 1), (b"XYZI", xyzi(&box_voxels([256, 1, 1])))],
        ),
    );
    // Not a cube.
    vox_seed(
        "model_3x5x7.vox",
        vox_file(
            150,
            &[size(3, 5, 7), (b"XYZI", xyzi(&box_voxels([3, 5, 7])))],
        ),
    );
    // A size with no voxel in it.
    vox_seed(
        "model_empty.vox",
        vox_file(150, &[size(4, 4, 4), (b"XYZI", xyzi(&[]))]),
    );
    // A model of no voxel at all.
    vox_seed(
        "model_zero_size.vox",
        vox_file(150, &[size(0, 0, 0), (b"XYZI", xyzi(&[]))]),
    );
    // Voxels with no size before them: a model of no voxel again.
    vox_seed("model_no_size.vox", vox_file(150, &[(b"XYZI", xyzi(&[]))]));
    vox_seed(
        "with_palette.vox",
        vox_file(
            150,
            &[
                size(2, 3, 4),
                (b"XYZI", xyzi(&[(1, 2, 3, 7)])),
                (b"RGBA", rgba([0x80, 0xff, 0x40, 0xc0])),
            ],
        ),
    );
    // A scene graph over two models: a transform under a layer, a group, and
    // a shape for each model.
    vox_seed(
        "scene_graph.vox",
        vox_file(
            150,
            &[
                size(2, 2, 2),
                (b"XYZI", xyzi(&[(0, 0, 0, 1)])),
                size(3, 3, 3),
                (b"XYZI", xyzi(&[(1, 1, 1, 2)])),
                (
                    b"LAYR",
                    [
                        u32s(&[0]),
                        dictionary(&[("_name", "root")]),
                        u32s(&[u32::MAX]),
                    ]
                    .concat(),
                ),
                (
                    b"nTRN",
                    [
                        u32s(&[0]),
                        dictionary(&[("_name", "root")]),
                        u32s(&[1]),
                        u32s(&[u32::MAX]),
                        u32s(&[0]),
                        u32s(&[1]),
                        dictionary(&[]),
                    ]
                    .concat(),
                ),
                (
                    b"nGRP",
                    [u32s(&[1]), dictionary(&[]), u32s(&[2]), u32s(&[2, 3])].concat(),
                ),
                (
                    b"nSHP",
                    [
                        u32s(&[2]),
                        dictionary(&[("_name", "a")]),
                        u32s(&[1]),
                        u32s(&[0]),
                        dictionary(&[]),
                    ]
                    .concat(),
                ),
                (
                    b"nSHP",
                    [
                        u32s(&[3]),
                        dictionary(&[("_name", "b")]),
                        u32s(&[1]),
                        u32s(&[1]),
                        dictionary(&[]),
                    ]
                    .concat(),
                ),
            ],
        ),
    );
    vox_seed(
        "materials.vox",
        vox_file(
            150,
            &[
                size(2, 2, 2),
                (b"XYZI", xyzi(&[(0, 0, 0, 1), (1, 1, 1, 2)])),
                (
                    b"MATL",
                    [
                        u32s(&[1]),
                        dictionary(&[
                            ("_type", "_diffuse"),
                            ("_weight", "1"),
                            ("_rough", "0.5"),
                            ("_spec", "0.1"),
                        ]),
                    ]
                    .concat(),
                ),
                (
                    b"MATL",
                    [
                        u32s(&[2]),
                        dictionary(&[("_type", "_glass"), ("_ior", "1.5"), ("_att", "0.2")]),
                    ]
                    .concat(),
                ),
            ],
        ),
    );
    vox_seed(
        "version_200.vox",
        vox_file(200, &[size(2, 2, 2), (b"XYZI", xyzi(&[(0, 1, 0, 9)]))]),
    );
    // A chunk this parser does not know is skipped.
    vox_seed(
        "unknown_chunk.vox",
        vox_file(
            150,
            &[
                (b"PACK", u32s(&[1, 0])),
                size(2, 2, 2),
                (b"XYZI", xyzi(&[(0, 1, 0, 9)])),
            ],
        ),
    );
    // A root of id -1: upstream keeps -1 for "no root yet", reads such a root
    // as none found and refuses the file, and the parser does the same. The
    // seed is the one input the target refuses; the test of the seeds
    // expects it to.
    let root_minus_one = vox_file(
        150,
        &[
            size(2, 2, 2),
            (b"XYZI", xyzi(&[(0, 1, 0, 9)])),
            (
                b"nSHP",
                [
                    u32s(&[u32::MAX]),
                    dictionary(&[("_name", "root")]),
                    u32s(&[1]),
                    u32s(&[0]),
                    dictionary(&[]),
                ]
                .concat(),
            ),
        ],
    );
    assert!(
        matches!(
            vox::parse(&root_minus_one),
            Err(vox::VoxError::BadSceneGraph(_))
        ),
        "a file whose only root node has id -1 is refused"
    );
    write_seed("vox_parser", "root_minus_one.vox", &root_minus_one);
    // A transform with a translation and a rotation over one shape.
    vox_seed(
        "transform.vox",
        vox_file(
            150,
            &[
                size(2, 2, 2),
                (b"XYZI", xyzi(&[(1, 0, 1, 3)])),
                (
                    b"LAYR",
                    [
                        u32s(&[7]),
                        dictionary(&[("_name", "one")]),
                        u32s(&[u32::MAX]),
                    ]
                    .concat(),
                ),
                (
                    b"nTRN",
                    [
                        u32s(&[12]),
                        dictionary(&[("_name", "pivot"), ("_hidden", "0")]),
                        u32s(&[4]),
                        u32s(&[u32::MAX]),
                        u32s(&[7]),
                        u32s(&[1]),
                        dictionary(&[("_t", "1 2 3"), ("_r", "1")]),
                    ]
                    .concat(),
                ),
                (
                    b"nSHP",
                    [
                        u32s(&[4]),
                        dictionary(&[("_name", "shape")]),
                        u32s(&[1]),
                        u32s(&[0]),
                        dictionary(&[("_type", "voxel")]),
                    ]
                    .concat(),
                ),
            ],
        ),
    );
    // Two models: the loader writes the first.
    vox_seed(
        "two_models.vox",
        vox_file(
            150,
            &[
                size(1, 1, 1),
                (b"XYZI", xyzi(&[(0, 0, 0, 200)])),
                size(4, 4, 4),
                (b"XYZI", xyzi(&box_voxels([4, 4, 4]))),
            ],
        ),
    );
}

// ---------------------------------------------------------------------------
// block_serializer: a block an input describes, and its payload written with
// an envelope; then payloads with sections a decoder skips or refuses.
// ---------------------------------------------------------------------------

/// What an input says about a block (see `fuzz/src/structured.rs`).
#[derive(Clone, Copy)]
struct BlockInput {
    size: Vector3i,
    /// The depth of each channel.
    depths: [ChannelDepth; MAX_CHANNELS],
    /// The channels that hold bytes; the others stay uniform.
    materialized: u8,
    /// The kind of the block entry, and of each voxel entry.
    entries: (u8, u8),
    /// How many voxels carry an entry.
    count: u8,
    /// Whether the first voxel entry sits outside the block.
    outside: bool,
}

const ALL_8_BITS: [ChannelDepth; MAX_CHANNELS] = [ChannelDepth::Bit8; MAX_CHANNELS];

/// The value a kind of entry stands for: 1 an integer, 2 a float, 3 text,
/// 4 bytes.
fn value(kind: u8) -> MetadataValue {
    match kind {
        1 => MetadataValue::Int(64),
        2 => MetadataValue::Float(0.25),
        3 => MetadataValue::Text("seed".into()),
        4 => MetadataValue::Bytes(vec![1, 2, 3]),
        _ => MetadataValue::Nil,
    }
}

impl BlockInput {
    fn control(&self) -> [u8; 8] {
        let axis = |side: i32| {
            if side == 0 {
                0x80
            } else {
                (side - 1) as u8
            }
        };
        let depths = self
            .depths
            .iter()
            .enumerate()
            .fold(0u16, |bits, (channel, &depth)| {
                bits | (u16::from(depth as u8) << (2 * channel))
            });
        [
            axis(self.size.x),
            axis(self.size.y),
            axis(self.size.z),
            depths as u8,
            (depths >> 8) as u8,
            self.materialized,
            self.entries.0 | (self.count << 3),
            self.entries.1 | (u8::from(self.outside) << 3),
        ]
    }

    /// A buffer of what the input says: the bytes of its channels a pattern,
    /// and the metadata its kinds stand for at the first voxels.
    fn buffer(&self) -> VoxelBuffer {
        let mut buffer = VoxelBuffer::with_size(self.size);
        for (channel, depth) in self.depths.iter().enumerate() {
            buffer.set_channel_depth(channel, *depth);
        }
        for channel in 0..MAX_CHANNELS {
            if self.materialized & (1 << channel) == 0 {
                continue;
            }
            for (i, byte) in buffer.channel_bytes_mut(channel).iter_mut().enumerate() {
                *byte = (i as u8).wrapping_mul(channel as u8 + 1) ^ 0x5a;
            }
        }
        buffer.set_block_metadata(value(self.entries.0));
        let (x, y, z) = (self.size.x.max(1), self.size.y.max(1), self.size.z.max(1));
        for index in 0..i32::from(self.count) {
            let position = Vector3i::new(index % x, index / x % y, index / (x * y) % z);
            buffer.set_voxel_metadata(position, value(self.entries.1));
        }
        if self.outside {
            // The serializer refuses an entry it would have to drop.
            buffer.set_voxel_metadata(Vector3i::new(self.size.x, 0, 0), MetadataValue::Int(1));
        }
        buffer
    }

    /// The input: its control bytes, then the block written with `envelope`.
    fn input(&self, envelope: Compression) -> Vec<u8> {
        let mut payload = Vec::new();
        block_serializer::serialize_and_compress(&self.buffer(), &mut payload, envelope)
            .expect("serialize the seed block");
        structured(self.control(), &payload)
    }
}

/// Writes a block seed after checking that its payload round-trips through
/// the entry point the decoder targets read.
fn block_seed(name: &str, input: &[u8]) {
    let payload = &input[8..];
    let mut check = VoxelBuffer::with_size(Vector3i::zero());
    block_serializer::decompress_and_deserialize(payload, &mut check)
        .unwrap_or_else(|error| panic!("{name} must deserialize: {error:?}"));
    write_seed("block_serializer", name, input);
}

fn block_seeds() {
    let uniform = BlockInput {
        size: Vector3i::splat(2),
        depths: ALL_8_BITS,
        materialized: 0,
        entries: (0, 0),
        count: 0,
        outside: false,
    };
    let base = BlockInput {
        size: Vector3i::splat(4),
        ..uniform
    };
    block_seed(
        "valid_4x4x4_lz4.bin",
        &BlockInput {
            materialized: 0x07,
            ..base
        }
        .input(Compression::Lz4),
    );
    block_seed(
        "block_1x1x1_none.bin",
        &BlockInput {
            size: Vector3i::splat(1),
            materialized: 0x01,
            ..base
        }
        .input(Compression::None),
    );
    block_seed(
        "block_2x2x2_uniform_lz4.bin",
        &uniform.input(Compression::Lz4),
    );
    block_seed(
        "block_8x8x8_deep_lz4.bin",
        &BlockInput {
            size: Vector3i::splat(8),
            depths: [
                ChannelDepth::Bit8,
                ChannelDepth::Bit16,
                ChannelDepth::Bit32,
                ChannelDepth::Bit64,
                ChannelDepth::Bit8,
                ChannelDepth::Bit16,
                ChannelDepth::Bit32,
                ChannelDepth::Bit64,
            ],
            materialized: 0xff,
            ..base
        }
        .input(Compression::Lz4),
    );
    block_seed(
        "block_3x5x7_mixed_lz4be.bin",
        &BlockInput {
            size: Vector3i::new(3, 5, 7),
            depths: [
                ChannelDepth::Bit8,
                ChannelDepth::Bit16,
                ChannelDepth::Bit8,
                ChannelDepth::Bit16,
                ChannelDepth::Bit8,
                ChannelDepth::Bit16,
                ChannelDepth::Bit8,
                ChannelDepth::Bit16,
            ],
            materialized: 0x55,
            ..base
        }
        .input(Compression::Lz4Be),
    );
    block_seed(
        "block_4x4x4_meta_int.bin",
        &BlockInput {
            materialized: 0x01,
            entries: (1, 1),
            count: 3,
            ..base
        }
        .input(Compression::Lz4),
    );
    block_seed(
        "block_4x4x4_meta_float.bin",
        &BlockInput {
            materialized: 0x03,
            entries: (2, 2),
            count: 2,
            ..base
        }
        .input(Compression::Lz4),
    );
    block_seed(
        "block_4x4x4_meta_text.bin",
        &BlockInput {
            materialized: 0x02,
            entries: (3, 3),
            count: 2,
            ..base
        }
        .input(Compression::Lz4Be),
    );
    block_seed(
        "block_4x4x4_meta_bytes.bin",
        &BlockInput {
            entries: (4, 4),
            count: 2,
            ..base
        }
        .input(Compression::None),
    );

    // Metadata section (R7): a valid payload carrying every MetadataValue
    // kind, plus hostile-section anchors (a foreign C++ custom tag 32 and a
    // truncated entry) for the skip-not-fail contract. Hostile sections are
    // spliced in front of the trailing magic with the same u32 envelope the
    // serializer uses.
    let mut meta_buffer = VoxelBuffer::with_size(Vector3i::splat(2));
    meta_buffer.set_voxel(5, 1, 0, 0, 0);
    meta_buffer.set_block_metadata(MetadataValue::Text("seed".into()));
    meta_buffer.set_voxel_metadata(Vector3i::new(0, 1, 0), MetadataValue::Int(64));
    meta_buffer.set_voxel_metadata(Vector3i::new(1, 1, 1), MetadataValue::Float(0.25));
    meta_buffer.set_voxel_metadata(Vector3i::new(1, 0, 0), MetadataValue::Bytes(vec![1, 2, 3]));
    let mut meta_payload = Vec::new();
    block_serializer::serialize_and_compress(&meta_buffer, &mut meta_payload, Compression::Lz4)
        .expect("serialize the metadata seed");
    block_seed(
        "metadata-section-lz4.bin",
        &structured(uniform.control(), &meta_payload),
    );

    let mut four = VoxelBuffer::with_size(Vector3i::splat(4));
    four.set_voxel(7, 0, 0, 0, 0);
    four.set_voxel(3, 1, 2, 0, 0);
    let hostile = |section: &[u8]| -> Vec<u8> {
        // Start from the metadata-free block, serialize with a verbatim
        // (None) compression envelope, then insert the section in front of
        // the trailing magic.
        let mut raw = Vec::new();
        block_serializer::serialize_and_compress(&four, &mut raw, Compression::None)
            .expect("serialize the seed base");
        let magic = raw.split_off(raw.len() - 4);
        raw.extend_from_slice(&(section.len() as u32).to_le_bytes());
        raw.extend_from_slice(section);
        raw.extend_from_slice(&magic);
        raw
    };

    // Foreign C++ custom tag (32 = Godot Variant): must decode as lossy, not
    // panic and not fail the voxel load.
    let foreign = hostile(&[32, 0xde, 0xad]);
    block_seed(
        "metadata-foreign-tag.bin",
        &structured(uniform.control(), &foreign),
    );

    // Truncated u64 entry: skip-not-fail again.
    let truncated = hostile(&[1u8, 0x00, 0x01]);
    block_seed(
        "metadata-truncated.bin",
        &structured(uniform.control(), &truncated),
    );

    // More entries than the 4x4x4 base block's 64 voxels: pins the decoder's
    // volume cap (duplicates-only territory, rejected by budget).
    let mut flooded = vec![0u8]; // TYPE_EMPTY block entry
    flooded.extend(std::iter::repeat_n(0u8, 65 * 7)); // 65 nil entries
    let flooded = hostile(&flooded);
    block_seed(
        "metadata-entry-flood.bin",
        &structured(uniform.control(), &flooded),
    );

    // Wide Variant section: a Godot-wire Dictionary under tag 32.
    let mut variant_section = vec![0u8]; // TYPE_EMPTY block entry
    let mut variant_payload = Vec::new();
    voxel_core::streams::variant_wire::encode_variant(
        &voxel_core::streams::variant_wire::VariantWireValue::Dictionary(vec![(
            voxel_core::streams::variant_wire::VariantWireValue::Text("k".into()),
            voxel_core::streams::variant_wire::VariantWireValue::Array(vec![
                voxel_core::streams::variant_wire::VariantWireValue::Int(1),
                voxel_core::streams::variant_wire::VariantWireValue::Bool(true),
            ]),
        )]),
        &mut variant_payload,
    );
    variant_section.push(32); // METADATA_TYPE_VARIANT voxel entry
    variant_section.extend_from_slice(&[0, 0, 0, 0, 0, 0]); // position (0,0,0)
    variant_section.extend_from_slice(&variant_payload);
    let variant = hostile(&variant_section);
    block_seed(
        "metadata-variant.bin",
        &structured(uniform.control(), &variant),
    );

    // Text entry whose declared length (0x00ffffff) trips the string budget
    // before any bytes are consumed.
    let mut budget = vec![0u8]; // TYPE_EMPTY block entry
    budget.extend_from_slice(&[0, 0, 0, 0, 0, 0]); // position (0,0,0)
    budget.push(41); // METADATA_TYPE_TEXT
    budget.extend_from_slice(&0x00ff_ffffu32.to_le_bytes());
    let budget = hostile(&budget);
    block_seed(
        "metadata-string-budget.bin",
        &structured(uniform.control(), &budget),
    );

    // An empty axis: the payload reads, and the serializer refuses the block
    // the input describes.
    let payload = BlockInput {
        materialized: 0x07,
        ..base
    }
    .input(Compression::Lz4);
    let mut empty = base.control();
    empty[0] = 0x80;
    block_seed("block_empty_axis.bin", &structured(empty, &payload[8..]));
}

// ---------------------------------------------------------------------------
// region_file: a block payload after the control bytes that say what file to
// make, where the payload goes and which bit of the file to flip.
// ---------------------------------------------------------------------------

/// Which byte of the region file a seed flips a bit of.
#[derive(Clone, Copy)]
enum Flip {
    /// The version.
    Version,
    /// The size of a block, as a power of two.
    BlockSize,
    /// The first color of the palette.
    Palette,
    /// The sum of the first slot, in a file of version 4.
    Sum,
    /// The first entry of the block table.
    Entry,
    /// The length the first sector announces.
    Length,
    /// The first byte of the first payload.
    Payload,
    /// The last byte of the first sector.
    Last,
}

/// What an input says about its region file (see `fuzz/src/region.rs`).
struct RegionInput {
    /// Whether the file keeps block sums (version 4).
    sums: bool,
    /// Which of the four smaller sector sizes the input picks.
    sector: u8,
    palette: bool,
    /// The compression the block is saved with: 0 none, 1 LZ4 big-endian,
    /// 2 LZ4, 3 ZSTD.
    envelope: u8,
    /// Whether the block is saved twice.
    again: bool,
    /// Whether the payload goes outside the region.
    outside: bool,
    /// The blocks of the region along x, y and z.
    axes: [i32; 3],
    /// Where the payload goes.
    position: u8,
    flip: Flip,
    bit: u8,
}

impl RegionInput {
    /// A region of 16 by 16 by 16 blocks, its payload in the first slot, a
    /// bit of the first payload flipped.
    fn new(sums: bool, sector: u8, palette: bool, envelope: u8) -> Self {
        Self {
            sums,
            sector,
            palette,
            envelope,
            again: false,
            outside: false,
            axes: [16, 16, 16],
            position: 0,
            flip: Flip::Payload,
            bit: 0,
        }
    }

    /// The block is saved twice.
    fn again(mut self) -> Self {
        self.again = true;
        self
    }

    /// The payload goes outside the region.
    fn outside(mut self) -> Self {
        self.outside = true;
        self
    }

    /// The region's blocks along x, y and z, and the slot of the payload.
    fn at(mut self, axes: [i32; 3], position: u8) -> Self {
        self.axes = axes;
        self.position = position;
        self
    }

    /// The byte whose bit is flipped, and the bit.
    fn flip(mut self, flip: Flip, bit: u8) -> Self {
        self.flip = flip;
        self.bit = bit;
        self
    }

    /// The input: its control bytes, then the payload.
    fn input(&self, payload: &[u8]) -> Vec<u8> {
        let flags = u8::from(self.sums)
            | (self.sector << 1)
            | (u8::from(self.palette) << 3)
            | (self.envelope << 4)
            | (u8::from(self.again) << 6)
            | (u8::from(self.outside) << 7);
        let axes = (self.axes[0] - 1) as u8
            | ((self.axes[1] - 1) as u8) << 2
            | ((self.axes[2] - 1) as u8) << 4;
        let format = RegionFormat {
            region_size: Vector3i::new(self.axes[0], self.axes[1], self.axes[2]),
            palette: self.palette.then(|| [Color8::new(0, 0, 0, 0); 256]),
            ..RegionFormat::default()
        };
        // Where the target's file puts what: a header of the format and the
        // version, then the sectors of its blocks. The format of a seed is
        // one `validate_result` takes.
        let version = if self.sums { 4 } else { 3 };
        let v3 = format.header_size_of(3).expect("a valid region format") as u32;
        let header = format
            .header_size_of(version)
            .expect("a valid region format") as u32;
        let table = format.block_count_checked().expect("a valid region format") as u32 * 4;
        let at = match self.flip {
            Flip::Version => 4,
            Flip::BlockSize => 5,
            Flip::Palette => v3 - PALETTE_SIZE_IN_BYTES as u32,
            Flip::Sum => v3 + HEADER_CHECKSUM_SIZE as u32,
            Flip::Entry => header - table,
            Flip::Length => header,
            Flip::Payload => header + 4,
            Flip::Last => header + 511,
        };
        let control = [
            flags,
            axes,
            self.position,
            at as u8,
            (at >> 8) as u8,
            (at >> 16) as u8,
            (at >> 24) as u8,
            self.bit,
        ];
        structured(control, payload)
    }
}

fn region_seeds() {
    let mut block = VoxelBuffer::with_size(Vector3i::splat(4));
    VoxelFormat::new().configure_buffer(&mut block);
    block.set_voxel(7, 0, 0, 0, 0);
    block.set_voxel(3, 1, 2, 0, 0);
    block.set_voxel_f(-0.25, 2, 2, 2, 1);
    let mut payload = Vec::new();
    block_serializer::serialize_and_compress(&block, &mut payload, Compression::Lz4)
        .expect("serialize the seed block");
    // Self-check: the payload round-trips through the fuzzed entry point.
    let mut check = VoxelBuffer::with_size(Vector3i::zero());
    block_serializer::decompress_and_deserialize(&payload, &mut check)
        .expect("the region seed payload must deserialize");

    use Flip::{BlockSize, Entry, Last, Length, Palette, Payload, Sum, Version};
    let seeds: [(&str, RegionInput); 16] = [
        ("region_v3_16_lz4.bin", RegionInput::new(false, 2, false, 2)),
        (
            "region_v4_16_lz4.bin",
            RegionInput::new(true, 2, false, 2)
                .at([16, 16, 16], 3)
                .flip(Sum, 0),
        ),
        (
            "region_v3_1_none.bin",
            RegionInput::new(false, 0, false, 0)
                .at([1, 1, 1], 0)
                .flip(Length, 7),
        ),
        (
            "region_v4_2_lz4.bin",
            RegionInput::new(true, 1, false, 2)
                .at([2, 2, 2], 5)
                .flip(Entry, 3),
        ),
        (
            "region_v3_16_palette.bin",
            RegionInput::new(false, 2, true, 2).flip(Palette, 0),
        ),
        (
            "region_v4_4x1x3_lz4be.bin",
            RegionInput::new(true, 3, false, 1)
                .at([4, 1, 3], 2)
                .flip(Sum, 5),
        ),
        (
            "region_v3_16_again.bin",
            RegionInput::new(false, 2, false, 0)
                .again()
                .at([16, 16, 16], 7)
                .flip(Payload, 3),
        ),
        (
            "region_v4_16_again_lz4.bin",
            RegionInput::new(true, 2, false, 2)
                .again()
                .at([16, 16, 16], 7)
                .flip(Last, 1),
        ),
        (
            "region_v3_outside.bin",
            RegionInput::new(false, 2, false, 2)
                .outside()
                .flip(Payload, 1),
        ),
        (
            "region_v3_16_flip_version.bin",
            RegionInput::new(false, 2, false, 2)
                .at([16, 16, 16], 1)
                .flip(Version, 1),
        ),
        (
            "region_v4_16_flip_version.bin",
            RegionInput::new(true, 2, false, 2)
                .at([16, 16, 16], 1)
                .flip(Version, 0),
        ),
        (
            "region_v3_16_flip_block_size.bin",
            RegionInput::new(false, 2, false, 2)
                .at([16, 16, 16], 1)
                .flip(BlockSize, 1),
        ),
        (
            "region_v3_16_flip_entry.bin",
            RegionInput::new(false, 2, false, 2).flip(Entry, 0),
        ),
        (
            "region_v4_16_flip_palette.bin",
            RegionInput::new(true, 2, true, 2).flip(Palette, 0),
        ),
        (
            "region_v3_16_flip_length.bin",
            RegionInput::new(false, 2, false, 2).flip(Length, 0),
        ),
        (
            "region_v3_zstd.bin",
            RegionInput::new(false, 2, false, 3).flip(Payload, 1),
        ),
    ];
    for (name, seed) in seeds {
        write_seed("region_file", name, &seed.input(&payload));
    }
}

// ---------------------------------------------------------------------------
// fastnoise2_tree: trees as FastNoise2's Metadata.cpp encodes them, in base64.
// ---------------------------------------------------------------------------

/// An encoded FastNoise2 node, as `Tree::decode` reads it: the id of its
/// kind, its variables, then what it takes for each of its inputs.
#[derive(Clone)]
struct Encoded(Vec<u8>);

// The ids of the generators, in the order of FastNoise2's build list.
const CONSTANT: u16 = 0;
const CHECKERBOARD: u16 = 2;
const SINE_WAVE: u16 = 3;
const PERLIN: u16 = 7;
const SIMPLEX: u16 = 8;
const OPEN_SIMPLEX: u16 = 9;
const CELLULAR_VALUE: u16 = 10;
const FRACTAL_RIDGED: u16 = 15;
const DOMAIN_ROTATE: u16 = 21;
const REMAP: u16 = 23;
const FADE: u16 = 33;

impl Encoded {
    fn node(kind: u16, variables: &[u8]) -> Self {
        let mut bytes = kind.to_le_bytes().to_vec();
        bytes.extend_from_slice(variables);
        Self(bytes)
    }

    /// Takes `source` as its next input.
    fn of(mut self, source: Self) -> Self {
        self.0.extend(source.0);
        self
    }

    /// Takes a constant as its next hybrid input.
    fn and(mut self, value: f32) -> Self {
        self.0.push(0);
        self.0.extend_from_slice(&value.to_le_bytes());
        self
    }

    /// Takes `source` as its next hybrid input.
    fn hybrid(mut self, source: Self) -> Self {
        self.0.push(1);
        self.of(source)
    }

    /// The node as FastNoise2 writes it: base64 with padding.
    fn text(self) -> String {
        const ALPHABET: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut text = String::new();
        for chunk in self.0.chunks(3) {
            let first = u32::from(chunk[0]) << 16;
            let second = chunk.get(1).map_or(0, |&byte| u32::from(byte) << 8);
            let third = u32::from(chunk.get(2).copied().unwrap_or(0));
            let triple = first | second | third;
            let digit = |shift: u32| char::from(ALPHABET[(triple >> shift) as usize & 0x3f]);
            text.push(digit(18));
            text.push(digit(12));
            text.push(if chunk.len() > 1 { digit(6) } else { '=' });
            text.push(if chunk.len() > 2 { digit(0) } else { '=' });
        }
        text
    }
}

fn float(value: f32) -> Vec<u8> {
    value.to_le_bytes().to_vec()
}

fn integer(value: i32) -> Vec<u8> {
    value.to_le_bytes().to_vec()
}

/// Writes a tree after checking that it decodes.
fn tree_seed(name: &str, tree: Encoded) {
    let text = tree.text();
    Tree::decode(&text).unwrap_or_else(|error| panic!("{name} must decode: {error}"));
    write_seed("fastnoise2_tree", name, text.as_bytes());
}

fn fastnoise2_seeds() {
    let simplex = Encoded::node(SIMPLEX, &[]);
    let perlin = Encoded::node(PERLIN, &[]);
    // Each of a generator the checked-in trees do not hold.
    tree_seed("Constant", Encoded::node(CONSTANT, &float(0.5)));
    tree_seed("Checkerboard", Encoded::node(CHECKERBOARD, &float(1.0)));
    tree_seed("SineWave", Encoded::node(SINE_WAVE, &float(2.0)));
    tree_seed("Perlin", perlin.clone());
    tree_seed("OpenSimplex2", Encoded::node(OPEN_SIMPLEX, &[]));
    // A distance function and a value index, over the frequency a simplex
    // gives, as a hybrid.
    tree_seed(
        "CellularValue",
        Encoded::node(CELLULAR_VALUE, &[integer(0), integer(1)].concat())
            .hybrid(Encoded::node(SIMPLEX, &[])),
    );
    // Four octaves over a simplex, with a gain and a weighting.
    tree_seed(
        "FractalRidged",
        Encoded::node(FRACTAL_RIDGED, &[integer(4), float(2.0)].concat())
            .of(simplex.clone())
            .and(0.5)
            .and(1.0),
    );
    // A yaw, a pitch and a roll over a perlin.
    tree_seed(
        "DomainRotate",
        Encoded::node(
            DOMAIN_ROTATE,
            &[float(0.5), float(0.25), float(0.0)].concat(),
        )
        .of(perlin.clone()),
    );
    // From -1..1 to 0..10.
    tree_seed(
        "Remap",
        Encoded::node(
            REMAP,
            &[float(-1.0), float(1.0), float(0.0), float(10.0)].concat(),
        )
        .of(simplex.clone()),
    );
    // Two sources and a hybrid.
    tree_seed(
        "Fade",
        Encoded::node(FADE, &[]).of(perlin).of(simplex).and(0.5),
    );
}
