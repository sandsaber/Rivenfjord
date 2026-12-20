use voxel_core::destruction::support::*;
use voxel_core::math::{Box3i, Vector3f, Vector3i};

fn free() -> SupportConfig {
    SupportConfig {
        faces: 0,
        ..Default::default()
    }
}

// Deliberately use single sample steps and coordinate bounds so this reference
// catches run expansion errors and accidental wrap into the next column.
fn reference(size: Vector3i, sdf: &[i16]) -> Vec<Vec<u32>> {
    let mut solid: Vec<_> = sdf.iter().map(|&s| s < 0).collect();
    let mut expected = Vec::new();
    for seed in 0..solid.len() {
        if !solid[seed] {
            continue;
        }
        let mut group = vec![seed as u32];
        solid[seed] = false;
        let mut cursor = 0;
        while cursor < group.len() {
            let p = Vector3i::from_zxy_index(group[cursor], size);
            cursor += 1;
            for axis in 0..3 {
                for step in [-1, 1] {
                    let mut q = p;
                    q[axis] += step;
                    if (0..size[axis]).contains(&q[axis]) {
                        let j = q.zxy_index(size);
                        if std::mem::take(&mut solid[j as usize]) {
                            group.push(j);
                        }
                    }
                }
            }
        }
        group.sort_unstable();
        expected.push(group);
    }
    expected
}

#[test]
fn every_small_field_matches_face_connectivity() {
    let size = Vector3i::new(2, 3, 2);
    for mask in 0..1 << 12 {
        let sdf: Vec<_> = (0..12)
            .map(|i| if mask & (1 << i) != 0 { -1 } else { 0 })
            .collect();
        let expected = reference(size, &sdf);
        let report = analyze_support(size, &sdf, &[], free()).unwrap();
        assert_eq!(report.retained_samples, 0);
        assert_eq!(report.detached_islands, expected.len());
        let mut actual = Vec::new();
        for mut fragment in report.fragments {
            assert_eq!(fragment.islands, 1);
            fragment.indices.sort_unstable();
            actual.push(fragment.indices);
        }
        actual.sort_unstable();
        assert_eq!(actual, expected, "mask {mask:012b}");
    }
}

#[test]
fn padding_extends_each_face_inward_and_empty_anchors_do_not_hold() {
    let size = Vector3i::splat(7);
    let mut sdf = vec![1; 343];
    let points = [
        (NEG_X, Vector3i::new(1, 3, 3)),
        (POS_X, Vector3i::new(5, 3, 3)),
        (NEG_Y, Vector3i::new(3, 1, 3)),
        (POS_Y, Vector3i::new(3, 5, 3)),
        (NEG_Z, Vector3i::new(3, 3, 1)),
        (POS_Z, Vector3i::new(3, 3, 5)),
    ];
    for (_, p) in points {
        sdf[p.zxy_index(size) as usize] = -1;
    }
    let empty = Box3i::new(Vector3i::splat(3), Vector3i::splat(1));
    for (faces, point) in points {
        let mut config = SupportConfig { faces, ..free() };
        let report = analyze_support(size, &sdf, &[empty], config).unwrap();
        assert_eq!(report.retained_samples, 0);
        config.padding = 1;
        let report = analyze_support(size, &sdf, &[empty], config).unwrap();
        assert_eq!(report.retained_samples, 1);
        assert_eq!(report.fragments.len(), 5);
        assert!(report
            .fragments
            .iter()
            .all(|body| !body.indices.contains(&point.zxy_index(size))));
    }
    let config = SupportConfig {
        faces: ALL_FACES,
        padding: 1,
        ..free()
    };
    assert_eq!(
        analyze_support(size, &sdf, &[], config)
            .unwrap()
            .retained_samples,
        6
    );
}

#[test]
fn interior_anchor_pins_connected_bridge_until_the_cut() {
    let size = Vector3i::new(5, 6, 1);
    let mut sdf = vec![0; 30];
    for x in 0..5 {
        sdf[(x * 6 + 4) as usize] = -1;
    }
    sdf[0..4].fill(i16::MIN);
    sdf[25..28].fill(-2);
    let anchor = Box3i::from_coords(0, 2, 0, 1, 1, 1);
    assert_eq!(
        analyze_support(size, &sdf, &[anchor], free())
            .unwrap()
            .retained_samples,
        12
    );
    sdf[16] = 0;
    let report = analyze_support(size, &sdf, &[anchor], free()).unwrap();
    assert_eq!(report.retained_samples, 6);
    let piece = &report.fragments[0];
    assert_eq!(piece.bounds, Box3i::from_coords(3, 1, 0, 2, 4, 1));
    assert_eq!(piece.centroid, Vector3f::new(3.8, 2.8, 0.0));
    assert_eq!(piece.indices.len(), 5);
    // Restoring the bridge joins both sides on the very next query.
    sdf[16] = -1;
    assert!(analyze_support(size, &sdf, &[anchor], free())
        .unwrap()
        .fragments
        .is_empty());
}

#[test]
fn a_moving_body_keeps_only_the_largest_even_if_other_islands_touch_faces() {
    let size = Vector3i::new(1, 9, 1);
    let sdf = [-1, 0, -1, -1, 0, -1, -1, 0, -1];
    let config = SupportConfig {
        keep_largest: true,
        faces: ALL_FACES,
        max_fragments: 1,
        ..free()
    };
    let report =
        analyze_support(size, &sdf, &[Box3i::new(Vector3i::zero(), size)], config).unwrap();
    assert_eq!(report.retained_samples, 2);
    assert_eq!(report.detached_islands, 3);
    let mut indices = report.fragments[0].indices.clone();
    indices.sort_unstable();
    assert_eq!(indices, [0, 5, 6, 8]);
}

#[test]
fn budget_merges_into_nearest_larger_body_without_dropping_samples() {
    let size = Vector3i::new(1, 13, 1);
    let sdf = [-1, 0, -1, -1, 0, 0, 0, -1, 0, -1, -1, -1, 0];
    for (max_fragments, min_samples) in [(2, 1), (32, 2)] {
        let cfg = SupportConfig {
            max_fragments,
            min_samples,
            ..free()
        };
        let report = analyze_support(size, &sdf, &[], cfg).unwrap();
        assert_eq!(report.detached_islands, 4);
        assert_eq!(report.retained_samples, 0);
        assert_eq!(report.fragments.len(), 2);
        let a = &report.fragments[0];
        let b = &report.fragments[1];
        assert_eq!(a.indices, [9, 10, 11, 7]);
        assert_eq!(a.centroid, Vector3f::new(0.0, 9.25, 0.0));
        assert_eq!(a.bounds, Box3i::from_coords(0, 7, 0, 1, 5, 1));
        assert_eq!(b.indices, [2, 3, 0]);
        assert_eq!(b.islands, 2);
    }
    let cfg = SupportConfig {
        max_fragments: 0,
        ..free()
    };
    let report = analyze_support(size, &sdf, &[], cfg).unwrap();
    assert!(report.fragments.is_empty());
    assert_eq!(report.detached_islands, 4);
    assert_eq!(report.retained_samples, 7);
    let cfg = SupportConfig {
        min_samples: 100,
        ..free()
    };
    let report = analyze_support(size, &sdf, &[], cfg).unwrap();
    assert_eq!(report.fragments.len(), 1);
    assert_eq!(report.fragments[0].indices.len(), 7);
}

#[test]
fn separate_macro_islands_defers_over_budget_detachment() {
    let size = Vector3i::new(1, 32, 1);
    let mut sdf = vec![1; 32];
    sdf[0..4].fill(-1);
    sdf[20..23].fill(-1);
    sdf[5] = -1;
    sdf[24] = -1;
    let config = SupportConfig {
        max_fragments: 1,
        min_samples: 3,
        ..free()
    };
    // Both large islands are candidates for detachment, but there is only one
    // body available. Legacy callers can still use the compound policy.
    let legacy = analyze_support(size, &sdf, &[], config).unwrap();
    assert_eq!(legacy.fragments.len(), 1);
    assert_eq!(legacy.fragments[0].indices.len(), 9);
    assert_eq!(
        analyze_support_separate_macro_islands(size, &sdf, &[], config),
        Err(SupportError::FragmentBudgetExceeded)
    );

    let retry = SupportConfig {
        max_fragments: 2,
        ..config
    };
    let report = analyze_support_separate_macro_islands(size, &sdf, &[], retry).unwrap();
    assert_eq!(report.retained_samples, 0);
    assert_eq!(report.detached_islands, 4);
    assert_eq!(report.fragments.len(), 2);
    assert_eq!(report.fragments[0].indices, [0, 1, 2, 3, 5]);
    assert_eq!(report.fragments[1].indices, [20, 21, 22, 24]);
    assert_eq!(report.fragments[0].islands, 2);
    assert_eq!(report.fragments[1].islands, 2);
    assert_eq!(
        analyze_support_separate_macro_islands(size, &sdf, &[], retry).unwrap(),
        report
    );

    // The limit counts only islands to be detached, after anchors or largest
    // island retention have been applied.
    let anchored = SupportConfig {
        faces: NEG_Y,
        ..config
    };
    let moving = SupportConfig {
        keep_largest: true,
        ..config
    };
    for config in [anchored, moving] {
        let report = analyze_support_separate_macro_islands(size, &sdf, &[], config).unwrap();
        assert_eq!(report.retained_samples, 4);
        assert_eq!(report.detached_islands, 3);
        assert_eq!(report.fragments.len(), 1);
        assert_eq!(report.fragments[0].indices.len(), 5);
    }
}

#[test]
fn separate_macro_islands_respects_clamped_and_zero_budgets() {
    let size = Vector3i::new(1, (MAX_FRAGMENTS * 2 + 1) as i32, 1);
    let sdf: Vec<_> = (0..size.y)
        .map(|y| if y % 2 == 0 { -1 } else { 1 })
        .collect();
    let config = SupportConfig {
        max_fragments: usize::MAX,
        ..free()
    };
    assert_eq!(
        analyze_support_separate_macro_islands(size, &sdf, &[], config),
        Err(SupportError::FragmentBudgetExceeded)
    );

    let tiny = SupportConfig {
        min_samples: 2,
        ..config
    };
    let report = analyze_support_separate_macro_islands(size, &sdf, &[], tiny).unwrap();
    assert_eq!(report.fragments.len(), 1);
    assert_eq!(report.fragments[0].islands, MAX_FRAGMENTS + 1);
    assert_eq!(report.fragments[0].indices.len(), MAX_FRAGMENTS + 1);

    let zero = SupportConfig {
        max_fragments: 0,
        ..config
    };
    let report = analyze_support_separate_macro_islands(size, &sdf, &[], zero).unwrap();
    assert_eq!(report.retained_samples, MAX_FRAGMENTS + 1);
    assert_eq!(report.detached_islands, MAX_FRAGMENTS + 1);
    assert!(report.fragments.is_empty());
}

#[test]
fn fragmented_field_conserves_all_samples_and_clamps_body_count() {
    let size = Vector3i::new(35, 29, 17);
    let sdf: Vec<_> = (0..35 * 29 * 17)
        .map(|i| if i % 2 == 0 { -1 } else { 1 })
        .collect();
    let cfg = SupportConfig {
        max_fragments: usize::MAX,
        ..free()
    };
    let report = analyze_support(size, &sdf, &[], cfg).unwrap();
    assert_eq!(report.detached_islands, sdf.len().div_ceil(2));
    assert_eq!(report.fragments.len(), MAX_FRAGMENTS);
    let mut indices: Vec<_> = report
        .fragments
        .into_iter()
        .flat_map(|f| f.indices)
        .collect();
    indices.sort_unstable();
    assert!(indices.into_iter().eq((0..sdf.len() as u32).step_by(2)));
}

#[test]
fn maximum_dense_volume_and_tall_columns() {
    let sdf = vec![-1; MAX_SUPPORT_SAMPLES];
    let size = Vector3i::new(256, 128, 128);
    let report = analyze_support(size, &sdf, &[], SupportConfig::default()).unwrap();
    assert_eq!(report.retained_samples, MAX_SUPPORT_SAMPLES);
    assert!(report.fragments.is_empty());
    let size = Vector3i::new(1, MAX_SUPPORT_SAMPLES as i32, 1);
    let report = analyze_support(size, &sdf, &[], free()).unwrap();
    assert_eq!(report.fragments[0].centroid.y, 2_097_151.5);
    assert_eq!(report.fragments[0].indices.len(), MAX_SUPPORT_SAMPLES);
}

#[test]
fn malformed_inputs_are_rejected_before_traversal() {
    let unit = Vector3i::splat(1);
    for invalid in [
        Vector3i::zero(),
        Vector3i::splat(i32::MAX),
        Vector3i::new(-1, -1, 1),
        Vector3i::splat(2),
    ] {
        assert_eq!(
            analyze_support(invalid, &[-1], &[], free()),
            Err(SupportError::InvalidGrid)
        );
    }
    for anchor in [
        Box3i::default(),
        Box3i::new(Vector3i::splat(i32::MAX), unit),
    ] {
        assert_eq!(
            analyze_support(unit, &[-1], &[anchor], free()),
            Err(SupportError::InvalidAnchors)
        );
    }
    for config in [
        SupportConfig {
            padding: -1,
            ..free()
        },
        SupportConfig {
            faces: 64,
            ..free()
        },
    ] {
        assert_eq!(
            analyze_support(unit, &[-1], &[], config),
            Err(SupportError::InvalidAnchors)
        );
    }
    assert!(support_graph(1, &[1], &[], &[]).is_err());
    assert!(support_graph(1, &[], &[(1, 0)], &[]).is_err());
    assert!(support_graph(1, &[], &[], &[1]).is_err());
    assert!(support_graph(usize::MAX, &[], &[], &[]).is_err());
}

#[test]
fn loss_of_the_last_foundation_cascades_through_cycles_and_parallel_paths() {
    // Foundation 0 or 1 -> column 2 -> arch (3, 4) -> roof 5.
    // The short path 2 -> 5 must not bring down the roof before the arch.
    let mut links = [
        (0, 2),
        (1, 2),
        (2, 3),
        (3, 4),
        (4, 3),
        (4, 5),
        (2, 5),
        (3, 3),
    ];
    let partial = support_graph(7, &[0, 1], &links, &[0]).unwrap();
    assert_eq!(
        partial.supported,
        [false, true, true, true, true, true, false]
    );
    assert_eq!(partial.collapse, [vec![6]]);
    let whole = support_graph(7, &[0, 1], &links, &[0, 1]).unwrap();
    assert_eq!(whole.collapse, [vec![2, 6], vec![3, 4], vec![5]]);
    links.reverse();
    assert_eq!(support_graph(7, &[0, 1], &links, &[0, 1]).unwrap(), whole);
    let cut = support_graph(7, &[0, 1], &links, &[3]).unwrap();
    assert_eq!(cut.collapse, [vec![4, 6]]);
    assert!(cut.supported[5]);
}

#[test]
fn long_unsupported_chain_does_not_recurse() {
    let edges: Vec<_> = (1..MAX_SUPPORT_NODES).map(|v| (v - 1, v)).collect();
    let report = support_graph(MAX_SUPPORT_NODES, &[0], &edges, &[0]).unwrap();
    assert_eq!(report.collapse.len(), MAX_SUPPORT_NODES - 1);
    for (i, wave) in report.collapse.iter().enumerate() {
        assert_eq!(wave, &[i + 1]);
    }
}

/// Run with `cargo test --locked -p voxel-core --test destruction_support -- --ignored --nocapture`.
#[test]
#[ignore = "manual CPU timing, run without concurrent builds"]
fn time_support_queries() {
    use std::{hint::black_box, time::Instant};
    for (size, repeats) in [
        (Vector3i::new(96, 48, 24), 40),
        (Vector3i::new(256, 128, 128), 12),
    ] {
        let volume = Box3i::new(Vector3i::zero(), size);
        for case in ["solid", "perforated", "split", "empty"] {
            let sdf: Vec<i16> = volume
                .iter_cells_zxy()
                .map(|p| {
                    let solid = match case {
                        "solid" => true,
                        "perforated" => {
                            p.z > size.z / 3
                                && p.z < size.z * 2 / 3
                                && (p.x % 12 < 4 || p.y < 6 || p.y > size.y - 6)
                        }
                        "split" => p.y != size.y / 2,
                        _ => false,
                    };
                    if solid {
                        -1
                    } else {
                        1
                    }
                })
                .collect();
            let query =
                || analyze_support(size, black_box(&sdf), &[], SupportConfig::default()).unwrap();
            let report = query();
            assert_eq!(report.fragments.len(), usize::from(case == "split"));
            let mut timings = Vec::new();
            for _ in 0..repeats {
                let start = Instant::now();
                black_box(query());
                timings.push(start.elapsed());
            }
            timings.sort_unstable();
            eprintln!(
                "{case} {} samples, n={repeats}, median {:?}, max {:?}",
                sdf.len(),
                timings[repeats / 2],
                timings[repeats - 1]
            );
        }
    }
}
