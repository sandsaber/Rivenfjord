//! Exercise decoding and evaluation together, including dimensional changes,
//! back-references, hybrid inputs, and arithmetic on arbitrary node settings.
#![no_main]

use libfuzzer_sys::fuzz_target;
use std::hint::black_box;
use std::sync::Arc;
use voxel_core::generators::fast_noise2::{Source, Tree};
use voxel_core::generators::simple::NoiseConfig;

fuzz_target!(|data: &[u8]| {
    let Ok(input) = std::str::from_utf8(data) else {
        return;
    };
    let Ok(tree) = Tree::decode(input) else {
        return;
    };
    let sampler = NoiseConfig {
        seed: Some(i32::MAX),
        fast_noise2: Some(Source::Encoded(Arc::new(tree))),
        ..Default::default()
    }
    .sampler();
    black_box(sampler.get_noise_2d(-25.5, 0.125));
    black_box(sampler.get_noise_3d(0.0, -8192.25, 3.125));
    black_box(sampler.tileable_2d(1, 7, 11, 9));
});
