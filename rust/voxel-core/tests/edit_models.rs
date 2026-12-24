//! Small controls for the R&D 4 model comparisons. These do not time the runtime.
use std::collections::{BTreeMap, BTreeSet};
use voxel_core::{
    destruction::support::{analyze_support, SupportConfig},
    math::{Color8, Vector3i},
    meshers::cubes::{greedy::build_greedy_cubes, CubesArrays},
};

type P = [i32; 3];
type Grid = BTreeSet<P>;

// Pack one Y column per word. Adjacent words share a face at the 63/0 seam.
// Count adjacent pairs once along the three positive directions.
fn bit_faces<'a>(cells: impl Iterator<Item = &'a P>) -> usize {
    let mut words = BTreeMap::<P, u64>::new();
    for &[x, y, z] in cells {
        *words.entry([x, y.div_euclid(64), z]).or_default() |= 1u64 << y.rem_euclid(64);
    }
    let get = |p: P| words.get(&p).copied().unwrap_or_default();
    let mut changed = 0usize;
    let mut neighbours = 0usize;
    for (&[x, y, z], &word) in &words {
        changed += word.count_ones() as usize;
        let up = (word >> 1) | (get([x, y + 1, z]) << 63);
        for next in [up, get([x + 1, y, z]), get([x, y, z + 1])] {
            neighbours += (word & next).count_ones() as usize;
        }
    }
    6 * changed - 2 * neighbours
}

fn faces(g: &Grid) -> BTreeSet<(P, P)> {
    let mut f = BTreeSet::new();
    for &p in g {
        for k in 0..3 {
            for s in [-1, 1] {
                let mut q = p;
                q[k] += s;
                if !g.contains(&q) {
                    f.insert((p, q));
                }
            }
        }
    }
    f
}

fn delta(a: &Grid, b: &Grid) -> usize {
    let d: BTreeMap<P, i32> = a
        .symmetric_difference(b)
        .map(|&p| (p, if a.contains(&p) { -1 } else { 1 }))
        .collect();
    let mut total = 0;
    for (&p, &v) in &d {
        for k in 0..3 {
            for step in [-1, 1] {
                let mut q = p;
                q[k] += step;
                if let Some(&w) = d.get(&q) {
                    if step > 0 {
                        total += v.abs_diff(w);
                    }
                } else {
                    total += 1;
                }
            }
        }
    }
    total as usize
}

#[test]
fn signed_and_bitset_face_counts_match_all_two_by_two_by_two_transitions() {
    let grids: Vec<Grid> = (0..256)
        .map(|m| {
            (0..8)
                .filter(|i| m & (1 << i) != 0)
                .map(|i| [15 + (i & 1), -1 + ((i >> 1) & 1), -1 + ((i >> 2) & 1)])
                .collect()
        })
        .collect();
    let f: Vec<_> = grids.iter().map(faces).collect();
    for (i, a) in grids.iter().enumerate() {
        for (j, b) in grids.iter().enumerate() {
            let expected = f[i].symmetric_difference(&f[j]).count();
            assert_eq!(expected, delta(a, b));
            assert_eq!(
                expected,
                bit_faces(a.difference(b)) + bit_faces(b.difference(a))
            );
        }
    }
    println!(
        "Exact surface delta: {} ordered transitions passed",
        grids.len().pow(2)
    );
}

#[test]
fn packed_columns_include_full_words_and_signed_seams() {
    let cells: Grid = (-65..=65)
        .flat_map(|y| [[0, y, 0], [1, y, 0], [0, y, 1]])
        .collect();
    assert_eq!(bit_faces(cells.iter()), faces(&cells).len());
}

fn wall(checker: bool, cut: bool) -> (Grid, CubesArrays) {
    let mut g = Grid::new();
    let mut vox = vec![0; 12 * 12 * 5];
    for z in 1..=3 {
        for x in 1..=10 {
            for y in 1..=10 {
                let patch = (3..=8).contains(&x) && (3..=8).contains(&y);
                if cut && patch && z == 1 {
                    continue;
                }
                let c = if checker && patch && z == 2 {
                    1 + (x + y) % 2
                } else {
                    1
                };
                vox[(y + 12 * (x + 12 * z)) as usize] = c as u32;
                g.insert([x, y, z]);
            }
        }
    }
    let mut arrays = [CubesArrays::new(), CubesArrays::new()];
    build_greedy_cubes(&mut arrays, &vox, [12, 12, 5], |c| {
        Color8::new(c as u8, 0, 0, if c == 0 { 0 } else { 255 })
    });
    (g, arrays[0].clone())
}

#[test]
fn a_hidden_finish_changes_quad_count_at_fixed_face_delta() {
    let (a, base) = wall(false, false);
    let (_, other) = wall(true, false);
    assert_eq!(base.positions, other.positions);
    assert_eq!(base.colors, other.colors);
    assert_eq!(base.normals, other.normals);
    assert_eq!(base.indices, other.indices);
    for checker in [false, true] {
        let (b, out) = wall(checker, true);
        let back = out
            .positions
            .chunks_exact(4)
            .filter(|v| v.iter().all(|p| p.z == 1.))
            .count();
        let d = faces(&a).symmetric_difference(&faces(&b)).count();
        assert_eq!(d, 96);
        assert_eq!(back, if checker { 36 } else { 1 });
        assert_eq!(out.triangle_count() / 2, if checker { 49 } else { 14 });
        assert_eq!(bit_faces(a.difference(&b)), d);
        println!(
            "Checker {checker}: {} removed, D_F={d}, {} -> {} quads, recess floor {back}",
            a.len() - b.len(),
            base.triangle_count() / 2,
            out.triangle_count() / 2
        );
    }
}

#[test]
fn interior_cuts_with_equal_face_counts_have_different_support() {
    let mut g: Grid = (0..48).map(|x| [x, 4, 8]).collect();
    g.extend((0..4).map(|y| [0, y, 8]));
    g.extend((2..=8).map(|x| [x, 6, 8]));
    g.extend([[2, 5, 8], [8, 5, 8]]);
    for x in [5, 11] {
        let mut after = g.clone();
        after.remove(&[x, 4, 8]);
        let mut sdf = vec![1i16; 48 * 16 * 16];
        for &[i, j, k] in &after {
            sdf[(j + 16 * (i + 48 * k)) as usize] = -1;
        }
        let report = analyze_support(
            Vector3i::new(48, 16, 16),
            &sdf,
            &[],
            SupportConfig::default(),
        )
        .unwrap();
        let lost = after.len() - report.retained_samples;
        assert_eq!(lost, if x == 5 { 0 } else { 36 });
        assert_eq!(delta(&g, &after), 6);
        println!(
            "Cut at X={x}, D_F=6, unsupported {lost}, anchored {}",
            report.retained_samples
        );
    }
}

#[test]
fn a_live_last_joint_can_fail_before_its_anchor_disappears() {
    use voxel_core::destruction::support::support_graph;
    // Ground, bonded bearing, upper room. Same mass and topology in every case.
    let connected = support_graph(3, &[0], &[(0, 1), (1, 2)], &[]).unwrap();
    assert_eq!(connected.supported, [true; 3]);
    // Synthetic game joint, compression positive, one bending axis, no shear.
    let load_n = 1000.0_f64 * 9.81;
    let area = 1.0 * 0.25;
    let section_modulus = 1.0 * 0.25_f64.powi(2) / 6.0;
    for (offset, health, should_fail) in
        [(0.0, 0.6, false), (0.125, 1.0, false), (0.125, 0.6, true)]
    {
        let axial = load_n / area;
        let bending = load_n * offset / section_modulus;
        let ratio = ((axial + bending) / (health * 300_000.0))
            .max((bending - axial) / (health * 100_000.0));
        let failed = ratio > 1.0;
        assert_eq!(failed, should_fail);
        let links = [(0, 1), (1, 2)];
        let remaining = if failed { &links[..1] } else { &links[..] };
        let result = support_graph(3, &[0], remaining, &[]).unwrap();
        assert_eq!(result.supported, [true, true, !should_fail]);
        println!("Offset {offset} m, capacity fraction {health}, demand ratio {ratio:.3}, failed {failed}");
    }
}
