use super::*;
use crate::generators::simple::NoiseConfig;
use std::sync::Arc;

#[test]
fn generator_cache_distinguishes_seed_offset_branches() {
    // Add(Cache(White), SeedOffset(+1, reference to Cache)).
    let tree =
        Tree::from_bytes(&[25, 0, 40, 0, 1, 0, 1, 22, 0, 1, 0, 0, 0, 255, 255, 1, 0]).unwrap();
    let source = Tree::from_bytes(&[1, 0]).unwrap();
    let p = [1.0, 2.0];
    let a = source.sample(42, p);
    let b = source.sample(43, p);
    assert_ne!(a, b);
    assert_eq!(tree.sample(42, p), a + b);
}

#[test]
fn encoded_trees_match_pinned_scalar_generators() {
    // Metadata::SerialiseNodeData -> NewFromEncodedNodeTree at 44ef4bf1
    // with only FASTSIMD_COMPILE_SCALAR enabled, g++ -O1 -fwrapv
    // -ffp-contract=off. Columns: type, serialized tree, GenSingle2D,
    // GenSingle3D and GenTileable2D(12, 8, 1, 1337)[17] as raw float bits.
    // The final composite shares a Perlin and an Add through references.
    let mut cases = 0;
    for line in include_str!("fixtures.txt").lines() {
        let fields: Vec<_> = line.split_ascii_whitespace().collect();
        let tree = Tree::decode(fields[1]).unwrap();
        if cases < METADATA.len() {
            assert_eq!(tree.nodes.last().unwrap().kind, METADATA[cases].0);
        }
        let sampler = NoiseConfig {
            seed: Some(1337),
            frequency: Some(0.125),
            fast_noise2: Some(Source::Encoded(Arc::new(tree))),
            ..Default::default()
        }
        .sampler();
        let values = [
            sampler.get_noise_2d(3.125, -11.75),
            sampler.get_noise_3d(3.125, -11.75, 5.25),
            sampler.tileable_2d(5, 1, 12, 8).unwrap(),
        ];
        for (i, v) in values.into_iter().enumerate() {
            assert_eq!(
                v.to_bits(),
                u32::from_str_radix(fields[i + 2], 16).unwrap(),
                "{line}, sample {i}"
            );
        }
        cases += 1;
    }
    assert_eq!(cases, METADATA.len() + 1);
}

#[test]
fn rejects_malformed_and_unsupported_trees() {
    for s in [
        "",
        "\u{e9}00=",
        "AQA",
        "AQB=",
        "AQ=Z",
        "AQAA",
        "AAA=",
        "//8AAA==",
        "KgA=",
    ] {
        assert!(Tree::decode(s).is_err(), "{s:?}");
    }
    assert!(Tree::decode(&"A".repeat(Tree::MAX_ENCODED_LEN + 4)).is_err());
    // An unfinished Add cannot reference itself. A hybrid must be tagged
    // literal (0) or node (1), and only a warp may feed a warp fractal.
    let malformed: &[&[u8]] = &[
        &[25, 0, 255, 255, 0, 0, 0, 0, 0, 0, 0],
        &[25, 0, 8, 0, 2, 0, 0, 0, 0],
        &[
            17, 0, 3, 0, 0, 0, 0, 0, 0, 64, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ],
        &[0, 0, 0, 0, 128, 127],
        &[25, 0, 8, 0, 0, 0, 0, 192, 127],
        &[39, 0, 4, 0, 0, 0, 8, 0],
        &[36, 0, 255, 255, 255, 127, 8, 0],
    ];
    for bytes in malformed {
        assert!(Tree::from_bytes(bytes).is_err(), "{bytes:?}");
    }
}

#[test]
fn accepts_the_ranges_upstream_accepts_and_bounds_the_work() {
    // A terrace of no steps passes its source through, as upstream runs it,
    // and a negative smoothness steps hard.
    let plain = [8, 0];
    let flat = [34, 0, 0, 0, 0, 0, 0, 0, 0, 0, 8, 0];
    let hard = [34, 0, 0, 0, 128, 63, 0, 0, 128, 191, 8, 0];
    for bytes in [plain.as_slice(), flat.as_slice(), hard.as_slice()] {
        assert!(Tree::from_bytes(bytes).is_ok(), "{bytes:?}");
    }
    for p in [[0.25, -0.5, 0.75], [2.5, 3.25, -4.5]] {
        let source = Tree::from_bytes(&plain).unwrap().sample(1337, p);
        assert_eq!(
            Tree::from_bytes(&flat).unwrap().sample(1337, p).to_bits(),
            source.to_bits()
        );
    }
    // An exponent above the old limit of 1024 decodes; the work estimate
    // refuses what would cost too much per sample.
    let power = |pow: i32| {
        let mut bytes = vec![36, 0];
        bytes.extend_from_slice(&pow.to_le_bytes());
        bytes.extend_from_slice(&[8, 0]);
        bytes
    };
    assert!(Tree::from_bytes(&power(2)).is_ok());
    assert!(Tree::from_bytes(&power(2_000)).is_ok());
    assert_eq!(
        Tree::from_bytes(&power(4_096)).unwrap_err(),
        "encoded tree exceeds the evaluation limit"
    );
    assert_eq!(
        Tree::from_bytes(&power(1)).unwrap_err(),
        "invalid integer exponent"
    );
    assert_eq!(
        Tree::from_bytes(&power(-1)).unwrap_err(),
        "invalid integer exponent"
    );
    // An empty remap range divides by zero upstream.
    let remap = [
        23, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 128, 63, 0, 0, 128, 63, 8, 0,
    ];
    assert_eq!(Tree::from_bytes(&remap).unwrap_err(), "empty input range");
}

#[test]
fn bounds_depth_repeated_references_and_nested_fractals() {
    let mut deep = [40, 0].repeat(MAX_DEPTH - 1);
    deep.extend([8, 0]);
    assert!(Tree::from_bytes(&deep).is_ok());
    deep.splice(0..0, [40, 0]);
    assert!(Tree::from_bytes(&deep).is_err());

    let mut shared = vec![8, 0];
    for index in 0..12 {
        shared.splice(0..0, [25, 0]);
        shared.extend([1, 255, 255, index, 0]);
        assert_eq!(Tree::from_bytes(&shared).is_ok(), index < 11);
    }
    let mut fractal = vec![8, 0];
    for _ in 0..3 {
        fractal.splice(0..0, [13, 0, 32, 0, 0, 0, 0, 0, 0, 64]);
        fractal.extend([0, 0, 0, 0, 63, 0, 0, 0, 0, 0]);
    }
    assert!(Tree::from_bytes(&fractal).is_err());
}
