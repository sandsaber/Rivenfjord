use std::sync::Arc;
use voxel_core::destruction::hybrid::{Assembly, Path, Template};

fn room() -> Arc<Template> {
    Template::bake(&[
        -16, 0, 16, 16, 20, 19, 20, 0, -12, 23, 20, 12, -16, 0, -19, 16, 20, -16, -23, 0, -12, -20,
        20, 12, -24, 20, -20, 24, 22, 20, -24, 22, 18, 24, 40, 20, 22, 22, -18, 24, 40, 18, -24,
        22, -20, 24, 40, -18, -24, 22, -18, -22, 40, 18, -24, 40, -20, 24, 42, 20,
    ])
    .unwrap()
}

fn run(a: &mut Assembly, tick: i64, cmd: &[i32]) -> Vec<i64> {
    let v = a.apply(tick, cmd).unwrap();
    assert!(a.accept(v[0]));
    assert!(!a.accept(v[0]));
    v
}

#[test]
fn seams_hold_until_last_wall_and_removing_the_ground_releases_all() {
    let asset = room();
    for path in [Path::Authored, Path::Voxel, Path::Hybrid] {
        for last in 0..4 {
            let mut a = Assembly::new(asset.clone(), path);
            let mut mass = 20448;
            for k in 0..4 {
                let id = (last + k + 1) % 4;
                let row = run(&mut a, k as i64, &[0, id]);
                mass -= if id % 2 == 0 { 1920 } else { 1440 };
                assert_eq!(row[3], 20448);
                assert_eq!(row[4], if k == 3 { 0 } else { mass });
                assert_eq!(row[5] & 16 != 0, k == 3);
                assert_eq!(row[6], if path == Path::Voxel { 20448 } else { 0 });
            }
        }
        let mut a = Assembly::new(asset.clone(), path);
        assert_eq!(run(&mut a, 0, &[3, 0])[4], 0);
        assert_eq!(run(&mut a, 1, &[3, 15])[4], 20448);
    }
}

#[test]
fn delayed_cross_member_jobs_do_not_resurrect_a_missing_collider() {
    let asset = room();
    let mut a = Assembly::new(asset.clone(), Path::Hybrid);
    let initial = a.partition();
    let door = [1, -6, 0, 16, 6, 16, 19];
    let row = a.apply(0, &door).unwrap();
    assert_eq!(&row[2..9], &[1, 19872, 19872, 0, 1920, 1929, 96]);
    assert!(a.apply(0, &door).is_none());
    assert!(a.apply(1, &[4, 0, 0, 0, i32::MAX]).is_none());
    let latest = a.apply(1, &[1, 20, 19, -2, 23, 21, 2]).unwrap();
    assert_eq!(latest[2], 1 | 2 | 16);
    assert_eq!(latest[9], 60);
    assert_eq!(latest[6], 1920 + 1440 + 3840);
    assert!(!a.accept(row[0]));
    assert!(a.accept(latest[0]));
    assert_eq!(run(&mut a, 2, &door)[2], 0);
    let repaired = run(&mut a, 3, &[2, -24, 0, -20, 24, 42, 20]);
    assert_eq!(repaired[6], 0);
    assert_eq!(a.partition(), initial);
    let mut fixed = Assembly::new(asset, Path::Authored);
    assert_eq!(run(&mut fixed, 0, &door)[1], 1);
    assert_eq!(fixed.partition(), initial);
}

#[test]
fn a_horizontal_cut_leaves_a_grounded_foot_and_an_unsupported_lintel() {
    let mut a = Assembly::new(room(), Path::Hybrid);
    for id in 1..4 {
        run(&mut a, id as i64 - 1, &[0, id]);
    }
    let r = run(&mut a, 3, &[1, -16, 7, 16, 16, 8, 19]);
    assert_eq!(r[4], 32 * 7 * 3);
    assert_eq!(r[8], 96);
    assert_ne!(r[5] & 16, 0);
    let p = a.partition();
    assert!(p[0] > 0 && p[8] < 0 && p[7] == 0);
    assert_eq!(p[8], p[6720]);
    assert_eq!(run(&mut a, 4, &[2, -16, 7, 16, 16, 8, 19])[4], 1920 + 13728);
}

#[test]
fn overlapping_cuts_match_the_dense_partition_and_exact_disjoint_boxes() {
    let asset = room();
    let mut dense = Assembly::new(asset.clone(), Path::Voxel);
    let mut local = Assembly::new(asset.clone(), Path::Hybrid);
    let twin = Assembly::new(asset, Path::Hybrid);
    let original = twin.partition();
    let mut seed = 4301u32;
    let mut next = |n: u32| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed % n) as i32
    };
    for k in 0..100 {
        let cmd = match k % 10 {
            0 => vec![3, next(16)],
            1 => vec![0, next(4)],
            2 => vec![5, next(4)],
            3 => vec![2, -10, 0, 15, 12, 26, 20],
            _ => vec![4, next(43) - 21, next(40), next(39) - 19, next(7) + 1],
        };
        let a = run(&mut dense, k, &cmd);
        let b = run(&mut local, k, &cmd);
        assert_eq!(&a[1..6], &b[1..6]);
        assert_eq!(&a[8..], &b[8..]);
        assert_eq!(dense.partition(), local.partition());
        let mut seen = std::collections::HashSet::new();
        for member in 0..10 {
            let boxes = local.boxes(member).unwrap();
            assert_eq!(boxes, dense.boxes(member).unwrap());
            for r in boxes.chunks_exact(6) {
                for x in r[0]..r[3] {
                    for y in r[1]..r[4] {
                        for z in r[2]..r[5] {
                            assert!(seen.insert((x, y, z)));
                        }
                    }
                }
            }
        }
        assert_eq!(seen.len() as i64, b[3]);
        assert_eq!(
            seen.len(),
            dense.partition().iter().filter(|&&id| id != 0).count()
        );
    }
    assert_eq!(twin.partition(), original);
}

#[test]
fn rejects_bad_bounds_and_overlapping_stock() {
    assert!(Template::bake(&[0; 29]).is_none());
    assert!(Template::bake(&[0, 0, 0, 2, 2, 2].repeat(5)).is_none());
    assert!(Template::bake(&[i32::MIN, 0, 0, i32::MAX, 2, 2].repeat(5)).is_none());
}
