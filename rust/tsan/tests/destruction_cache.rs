//! Exercise simultaneous first hits, cache invalidation, private edits and
//! abandoned results during destruction worker shutdown.

#[path = "../../voxel-core/tests/destruction/fixture.rs"]
mod fixture;

use std::sync::{Arc, Barrier};
use std::time::Duration;
use voxel_core::destruction::{
    service::{Templates, Workers},
    volume::{Brush, Mode, Operation},
};
use voxel_core::math::Vector3f as V;

#[test]
fn shared_bakes_survive_clear_and_cancelled_publications() {
    let cache = Arc::new(Templates::default());
    let pool = Workers::new(4).unwrap();
    let mut previous = None;
    for _ in 0..3 {
        let start = Arc::new(Barrier::new(5));
        let mut tickets = Vec::new();
        for index in 0..4 {
            let cache = cache.clone();
            let start = start.clone();
            let rx = pool
                .submit(move || {
                    let mesh = fixture::cube(V::splat(1.0));
                    start.wait();
                    let (base, _) = cache.prepare(mesh, 0.0625, 2, false).unwrap();
                    let mut field = base.instance(Mode::Smooth);
                    let intact = field.clone();
                    let origin = V::new(0.0, 0.0, 0.95);
                    let count = field
                        .edit(origin, Brush::Sphere(0.27), Operation::Cut)
                        .unwrap();
                    assert!(count > 0 && field.solid_count() < intact.solid_count());
                    assert!(!field.rebuild().unwrap().is_empty());
                    let changes = field.delta();
                    assert_eq!(
                        intact.fork_delta(&changes).unwrap().solid_count(),
                        field.solid_count()
                    );
                    (base.prepared_data(), changes)
                })
                .unwrap();
            // The final consumer leaves before the worker publishes its result.
            if index != 3 {
                tickets.push(rx);
            }
        }
        start.wait();
        cache.clear();
        for ticket in tickets {
            let result = ticket.recv_timeout(Duration::from_secs(60)).unwrap();
            if let Some(expected) = &previous {
                assert_eq!(&result, expected);
            }
            previous = Some(result);
        }
    }
    drop(pool);
    cache.clear();
}

#[test]
fn parallel_tile_builds_keep_readers_and_rollback_pages_isolated() {
    let cache = Templates::default();
    let (base, _) = cache
        .prepare(fixture::cube(V::splat(1.25)), 0.0625, 2, false)
        .unwrap();
    let mut field = base.instance(Mode::Smooth);
    field
        .edit(V::zero(), Brush::Sphere(0.55), Operation::Cut)
        .unwrap();
    let saved = field.delta();
    let initial = field.solid_count();
    let barrier = Arc::new(Barrier::new(4));
    let results = std::thread::scope(|scope| {
        let jobs: Vec<_> = (0..3)
            .map(|_| {
                let mut local = field.clone();
                let barrier = barrier.clone();
                scope.spawn(move || {
                    barrier.wait();
                    local
                        .edit(V::zero(), Brush::Sphere(0.3), Operation::Build(4))
                        .unwrap();
                    local.invalidate_all();
                    let tiles = local.rebuild().unwrap();
                    let vertices: usize = tiles
                        .iter()
                        .flat_map(|t| t.surfaces.values())
                        .map(Vec::len)
                        .sum();
                    assert!(tiles.len() > 12 && vertices > 0);
                    assert!(local.solid_count() > initial);
                    (vertices, local.delta())
                })
            })
            .collect();
        barrier.wait();
        for _ in 0..8 {
            assert_eq!(field.delta(), saved);
            assert_eq!(field.solid_count(), initial);
        }
        jobs.into_iter()
            .map(|job| job.join().unwrap())
            .collect::<Vec<_>>()
    });
    assert!(results.windows(2).all(|pair| pair[0] == pair[1]));
    assert_eq!(field.delta(), saved);
}

#[test]
fn concurrent_submission_and_drain_balance_jobs_and_tile_payload() {
    use voxel_core::destruction::publication::TileBacklog;
    let (base, _) = Templates::default()
        .prepare(fixture::cube(V::splat(1.)), 0.125, 0, false)
        .unwrap();
    let pool = Workers::new(4).unwrap();
    let backlog = TileBacklog::default();
    let start = Barrier::new(4);
    std::thread::scope(|scope| {
        for lane in 0..4 {
            let base = base.clone();
            let producer = backlog.clone();
            let pool = &pool;
            let start = &start;
            scope.spawn(move || {
                start.wait();
                for i in 0..6 {
                    let output = producer.clone();
                    let mut volume = base.instance(Mode::Smooth);
                    let handle = pool
                        .submit_sized(2 * base.sample_count(), move || {
                            volume.invalidate_all();
                            output.track(volume.rebuild().unwrap())
                        })
                        .unwrap();
                    let jobs = pool.stats();
                    assert_eq!(
                        jobs.submitted - jobs.completed,
                        (jobs.queued + jobs.running) as u64
                    );
                    let memory = producer.stats();
                    assert_eq!(
                        memory.published_bytes,
                        memory.pending_bytes + memory.taken_bytes + memory.discarded_bytes
                    );
                    if (lane + i) % 3 != 0 {
                        let mut tiles = handle.recv_timeout(Duration::from_secs(30)).unwrap();
                        while tiles.pop_front().is_some() {}
                    }
                }
            });
        }
    });
    drop(pool);
    let stats = backlog.stats();
    assert_eq!(stats.pending_bytes, 0);
    assert!(stats.taken_bytes > 0);
    assert_eq!(stats.taken_bytes, 2 * stats.discarded_bytes);
}
