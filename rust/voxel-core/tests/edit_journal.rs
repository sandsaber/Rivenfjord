use std::sync::{Arc, Barrier};
use voxel_core::{
    edition::journal::{
        apply_palette, region, Change, Journal, ALL, FINISH, MATERIAL, OCCUPANCY, STATE,
    },
    math::Vector3i,
    meshers::{CubesMesher, MesherInput, MesherOutput, VoxelMesher},
    storage::{ChannelId, VoxelBuffer},
};

fn change(cell: [i32; 3], mask: u8) -> Change {
    Change {
        cell,
        mask,
        before: 1,
        after: 2,
    }
}

#[test]
fn selective_readers_and_atomic_failure() {
    let mut log = Journal::default();
    let a = [-1, 0, 1];
    let b = [0, 0, 1];
    assert_eq!(region([-16, 0, 31]), a);
    assert_eq!(region([-17, 0, 32]), [-2, 0, 2]);
    let render = log.request(0, &[(a, FINISH)]).unwrap();
    let support = log
        .request(1, &[(a, MATERIAL | OCCUPANCY), (b, OCCUPANCY)])
        .unwrap();
    let tint = change([-1, 1, 16], FINISH);
    assert_eq!(log.record(2, vec![tint, tint]), None);
    assert_eq!(log.record(2, vec![tint, change([0, 2, 16], 0)]), None);
    assert_eq!(log.sequence(), 0);
    assert_eq!(
        log.record(2, vec![tint, change([0, 0, 16], STATE)]),
        Some(2)
    );
    assert_eq!(log.record(1, vec![tint]), None);
    assert_eq!(log.stamp(a).revisions, [0, 1, 0, 0]);
    assert!(!log.accept(0, render));
    assert!(log.accept(1, support));
    assert!(!log.accept(1, support));
    assert_eq!(log.since(0).unwrap().next().unwrap().updates.len(), 2);
    assert_eq!(log.since(0).unwrap().count(), 1);
    let mut buffer = VoxelBuffer::with_size(Vector3i::splat(4));
    for row in [
        [0, 0, 0, 0, 1, 1, 0, 0, 1, 2],
        [0, 0, 0, 0, 1, 0, 0, 0, 0, 3],
        [0, 0, 0, 0, 1, 4, 0, 0, 0, 2],
    ] {
        assert_eq!(
            apply_palette(&mut buffer, [0; 3], 3, &row, Some(&mut log)),
            None
        );
        assert_eq!(buffer.get_voxel(0, 0, 0, ChannelId::Color.index()), 0);
        assert_eq!(log.sequence(), 1);
    }
}

#[test]
fn retry_missing_neighbour_reload_and_cursor_gap() {
    let mut log = Journal::default();
    let a = [0; 3];
    let b = [1, 0, 0];
    let reads = [(a, ALL), (b, OCCUPANCY)];
    let old = log.request(4, &reads).unwrap();
    let fresh = log.request(4, &reads).unwrap();
    assert!(!log.accept(4, old));
    assert!(log.accept(4, fresh));
    let absent = log.request(4, &reads).unwrap();
    log.residency(0, b, true).unwrap();
    assert!(!log.accept(4, absent));
    let first = log.stamp(b);
    let held = log.request(4, &reads).unwrap();
    let local = log.request(5, &[(a, ALL)]).unwrap();
    log.residency(0, b, false).unwrap();
    log.residency(0, b, true).unwrap();
    assert_eq!(first.revisions, log.stamp(b).revisions);
    assert_ne!(first.lifetime, log.stamp(b).lifetime);
    assert!(!log.accept(4, held));
    assert!(log.accept(5, local));
    for i in 1..=270 {
        log.record(i, vec![change([0; 3], STATE)]).unwrap();
    }
    assert!(log.since(1).is_none());
    assert_eq!(log.since(log.sequence() - 2).unwrap().count(), 2);
    assert!(log.since(log.sequence() + 1).is_none());
}

fn triangles(buffer: &VoxelBuffer) -> usize {
    let mut out = MesherOutput::default();
    CubesMesher::new().build(&mut out, &MesherInput::new(buffer, Vector3i::zero(), 0));
    out.total_triangle_count()
}

#[test]
fn stale_neighbour_snapshot_rejected_across_a_worker_barrier() {
    let mut log = Journal::default();
    let mut buffer = VoxelBuffer::with_size(Vector3i::splat(6));
    let origin = [13, 0, 0];
    apply_palette(
        &mut buffer,
        origin,
        0,
        &[15, 2, 2, 0, 255, 16, 2, 2, 0, 255],
        Some(&mut log),
    )
    .unwrap();
    let keys = [([0; 3], OCCUPANCY), ([1, 0, 0], OCCUPANCY)];
    let owner = log.stamp([0; 3]);
    // The owner snapshots both the input and the read set before the worker runs.
    let old = log.request(0, &keys).unwrap();
    let snapshot = buffer.copy_to_owned();
    let gate = Arc::new(Barrier::new(2));
    let worker = gate.clone();
    let handle = std::thread::spawn(move || {
        worker.wait();
        triangles(&snapshot)
    });
    let count = apply_palette(&mut buffer, origin, 1, &[16, 2, 2, 255, 0], Some(&mut log));
    let new = triangles(&buffer);
    gate.wait();
    let old_mesh = handle.join().unwrap();
    assert_eq!(count, Some(1));
    assert_eq!(log.stamp([0; 3]), owner);
    assert!(new > 0 && old_mesh > 0);
    assert!(!log.accept(0, old));
    let current = log.request(0, &keys).unwrap();
    assert!(log.accept(0, current));
}

fn fixture(offset: [i32; 3], workers: usize) {
    let mut log = Journal::default();
    let origin = [7 + offset[0], -1, 14 + offset[2]];
    let mut cells = VoxelBuffer::with_size(Vector3i::new(18, 14, 4));
    let mut jobs = Vec::new();
    let mut counts = Vec::new();
    let mut snapshot = None;
    let mut reads = Vec::new();
    for x in 8..24 {
        for z in 15..17 {
            let key = (region([x + offset[0], 0, z + offset[2]]), ALL);
            if !reads.contains(&key) {
                reads.push(key);
            }
        }
    }
    let mut commands = Vec::new();
    for (t, (xs, ys, zs, value)) in [
        (8..24, 0..12, 15..17, 255),
        (15..16, 2..3, 15..16, 252),
        (13..19, 0..6, 15..16, 0),
        (14..18, 0..5, 15..17, 0),
        (14..18, 0..5, 15..17, 0),
        (15..16, 2..3, 16..17, 255),
    ]
    .into_iter()
    .enumerate()
    {
        let mut rows = Vec::new();
        for x in xs {
            for y in ys.clone() {
                for z in zs.clone() {
                    let v = cells.get_voxel(x - 7, y + 1, z - 14, ChannelId::Color.index());
                    rows.extend([x + offset[0], y, z + offset[2], v as i32, value]);
                }
            }
        }
        let count = apply_palette(&mut cells, origin, t as i64, &rows, Some(&mut log)).unwrap();
        assert_eq!(count, [384, 1, 36, 20, 0, 1][t]);
        commands.push(rows);
        let occupied = (1..=16)
            .flat_map(|x| (1..=12).flat_map(move |y| (1..=2).map(move |z| (x, y, z))))
            .filter(|&(x, y, z)| cells.get_voxel(x, y, z, ChannelId::Color.index()) != 0)
            .count();
        counts.push(occupied);
        if t == 2 || t == 3 {
            let ticket = log.request(3, &reads).unwrap();
            jobs.push((ticket, cells.copy_to_owned()));
        }
        if t == 3 {
            snapshot = Some(cells.copy_to_owned());
            assert_eq!(
                log.since(3).unwrap().next().unwrap().updates.len(),
                if offset == [0; 3] { 2 } else { 1 }
            );
            let results = std::thread::scope(|s| {
                let mut handles = Vec::new();
                for slice in jobs.chunks(jobs.len().div_ceil(workers)) {
                    handles.push(s.spawn(move || {
                        slice
                            .iter()
                            .map(|(ticket, b)| (*ticket, triangles(b)))
                            .collect::<Vec<_>>()
                    }));
                }
                handles
                    .into_iter()
                    .flat_map(|h| h.join().unwrap())
                    .collect::<Vec<_>>()
            });
            assert_eq!(results[1].1, triangles(&cells));
            assert_ne!(results[0].1, results[1].1);
            assert!(log.accept(3, results[1].0));
            assert!(!log.accept(3, results[0].0));
        }
    }
    assert_eq!(counts, [384, 384, 348, 328, 328, 329]);
    assert_eq!(log.sequence(), 5);
    let mut restored = snapshot.unwrap();
    let mut replay = Journal::default();
    for (t, rows) in commands.iter().enumerate().skip(4) {
        apply_palette(&mut restored, origin, t as i64, rows, Some(&mut replay)).unwrap();
    }
    assert_eq!(triangles(&restored), triangles(&cells));
    let mut from_log = VoxelBuffer::with_size(cells.size());
    for e in log.since(0).unwrap() {
        let mut rows = Vec::new();
        for c in &e.changes {
            rows.extend(c.cell);
            rows.extend([c.before, c.after]);
        }
        apply_palette(&mut from_log, origin, e.tick, &rows, None).unwrap();
    }
    for i in 0..18 * 14 * 4 {
        let at = |b: &VoxelBuffer| {
            b.get_voxel(i / 14 % 18, i % 14, i / (18 * 14), ChannelId::Color.index())
        };
        assert_eq!(at(&from_log), at(&cells));
        assert_eq!(at(&restored), at(&cells));
    }
}

#[test]
fn seam_and_interior_replay_match_serial_and_parallel() {
    let normal = std::thread::available_parallelism().map_or(1, usize::from);
    for workers in [1, 2, normal] {
        fixture([0, 0, 0], workers);
        fixture([-8, 0, -8], workers);
    }
}
