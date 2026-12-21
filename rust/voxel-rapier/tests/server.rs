#[path = "../../voxel-core/tests/destruction/fixture.rs"]
mod fixture;

use voxel_core::destruction::{catalogue::Catalogue, service::Templates, volume::Mode};
use voxel_core::math::Vector3f as V;
use voxel_rapier::{Body, Key, Owner, Server, Shape};

fn key(id: u64) -> Key {
    Key { id, generation: 1 }
}

fn cube(id: u64, x: f32) -> Body {
    Body::cuboid(key(id), 0, [x, 0., 0.], [0.5; 3], 100.)
}

#[test]
fn fractured_volume_preserves_sample_and_mass_ledgers_across_rollback_and_load() {
    let mut field = Templates::default()
        .prepare(fixture::cube(V::splat(1.)), 0.25, 3, false)
        .unwrap()
        .0
        .instance(Mode::Cubes);
    let at = [0., 5., 0.];
    let parent = Body::from_volume(key(1), 0, at, &field, 1, 2000., 64).unwrap();
    let mut parts = field
        .impact(V::new(0.9, 0., 0.), V::new(0.5, 0., 0.), 0.55, 3, 2)
        .unwrap();
    assert!(parts.len() > 1);
    parts.push(field);
    let mut server = Server::new(parts.len());
    server.replace(&[], vec![parent.clone()]).unwrap();
    let children: Vec<_> = parts
        .iter()
        .enumerate()
        .map(|(i, v)| Body::from_volume(key(i as u64 + 2), 0, at, v, 1, 2000., 64).unwrap())
        .collect();
    assert_eq!(
        children.iter().map(|b| b.members[0].samples).sum::<usize>(),
        parent.members[0].samples
    );
    assert!((children.iter().map(|b| b.mass).sum::<f32>() - parent.mass).abs() < 0.1);
    let mut invalid = children.clone();
    invalid.last_mut().unwrap().members[0].shapes = vec![Shape::Hull(vec![[0.; 3]; 3])];
    let before = server.collider_count();
    assert!(server.replace(&[key(1)], invalid).is_err());
    assert_eq!(server.collider_count(), before);
    assert!(server.state(key(1)).is_some());
    server.replace(&[key(1)], children).unwrap();
    assert!(server.state(key(1)).is_none());
    server.step();
    let saved = serde_json::to_vec(&server.checkpoint()).unwrap();
    let mut restored =
        Server::restore(parts.len(), serde_json::from_slice(&saved).unwrap()).unwrap();
    assert_eq!(server.collider_count(), restored.collider_count());
    assert_eq!(server.states().len(), parts.len());
    for state in server.states() {
        let copy = restored.state(state.key).unwrap();
        assert_eq!(
            (copy.tick, copy.position, copy.linear),
            (1, state.position, state.linear)
        );
    }
    let mut stale = parent;
    stale.activation_tick = 1;
    assert!(restored.replace(&[key(2)], vec![stale]).is_err());
    assert!(restored.state(key(2)).is_some());
}

#[test]
fn full_pool_reuses_slots_only_with_fresh_body_and_member_generations() {
    let mut server = Server::new(64);
    server
        .replace(&[], (1..=64).map(|id| cube(id, id as f32 * 2.)).collect())
        .unwrap();
    assert!(server.replace(&[], vec![cube(65, 0.)]).is_err());
    let mut next = cube(1, 0.);
    next.key.generation = 2;
    assert!(server.replace(&[key(1)], vec![next.clone()]).is_err());
    next.members[0].key.generation = 2;
    let mut duplicate = next.clone();
    duplicate.key = key(65);
    assert!(server
        .replace(&[key(1), key(2)], vec![next.clone(), duplicate])
        .is_err());
    server.replace(&[key(1)], vec![next.clone()]).unwrap();
    assert_eq!(server.collider_count(), 64);
    assert!(server.state(next.key).is_some());
    assert!(server.replace(&[key(1)], vec![]).is_err());
    server.step();
    assert!(server.replace(&[next.key], vec![cube(65, 0.)]).is_err());
}

#[test]
fn offset_member_owns_the_strike_once_even_after_resume() {
    let mut server = Server::new(3);
    let mut target = cube(1, 0.);
    let mut part = cube(2, 0.).members.remove(0);
    part.offset = [-2., 0., 0.];
    target.members.push(part);
    target.mass = 200.;
    target.center = [-1., 0., 0.];
    target.inertia = [100. / 3., 700. / 3., 700. / 3.];
    let mut striker = cube(3, -5.);
    striker.linear[0] = 15.;
    server.replace(&[], vec![target, striker]).unwrap();
    let hit = (0..20)
        .find_map(|_| server.step().into_iter().next())
        .unwrap();
    assert_eq!(
        (hit.a, hit.b),
        (Owner::Member(key(2)), Owner::Member(key(3)))
    );
    assert!(hit.closing_speed > 10. && hit.normal[0] < -0.99 && hit.impulse > 0.);
    assert!((hit.point[0] + 2.5).abs() < 0.3);
    assert!(hit.response(&Catalogue::legacy(), 6, 100., 0.5).is_some());
    let mut resumed = Server::restore(3, server.checkpoint()).unwrap();
    assert!(resumed.step().is_empty());
    assert!(resumed.state(key(1)).unwrap().linear[0] > 1.);
}

#[test]
fn stale_and_malformed_terrain_cannot_replace_the_accepted_surface() {
    let mut server = Server::new(1);
    let faces = vec![[-5., 0., -5.], [0., 0., 5.], [5., 0., -5.]];
    server
        .replace_terrain(5, 2, [0.; 3], faces.clone())
        .unwrap();
    assert!(server
        .replace_terrain(5, 3, [0.; 3], vec![[1.; 3]])
        .is_err());
    assert_eq!(server.collider_count(), 1);
    server.replace_terrain(5, 3, [0.; 3], vec![]).unwrap();
    assert!(server
        .replace_terrain(5, 2, [0.; 3], faces.clone())
        .is_err());
    assert_eq!(server.collider_count(), 0);
    server.replace_terrain(5, 4, [0.; 3], faces).unwrap();
    let mut body = cube(1, 0.);
    body.position[1] = 2.;
    body.mask = 8;
    server.replace(&[], vec![body]).unwrap();
    for _ in 0..60 {
        assert!(server.step().is_empty());
    }
    assert!(server.state(key(1)).unwrap().position[1] < -1.);
}

#[test]
fn continuous_collision_stops_a_fast_body_and_restore_does_not_repeat_the_impact() {
    let mut server = Server::new(1);
    let faces = vec![[-25., 0., -25.], [0., 0., 25.], [25., 0., -25.]];
    server
        .replace_terrain(5, 1, [0.; 3], faces.clone())
        .unwrap();
    let mut body = cube(1, 0.);
    body.position[1] = 2.;
    body.linear[1] = -250.;
    server.replace(&[], vec![body]).unwrap();
    let mut struck = false;
    for _ in 0..360 {
        struck |= server
            .step()
            .iter()
            .any(|h| h.closing_speed > 100. && h.impulse > 0.);
        assert!(
            server.state(key(1)).unwrap().position[1] > 0.,
            "{:?}",
            server.state(key(1))
        );
    }
    assert!(struck);
    assert!(server.state(key(1)).unwrap().sleeping);
    let mut resumed = Server::restore(1, server.checkpoint()).unwrap();
    assert!(resumed.state(key(1)).unwrap().sleeping, "before terrain");
    resumed.replace_terrain(5, 1, [0.; 3], faces).unwrap();
    // Repopulating the world can wake the island to rebuild contact
    // manifolds. The saved strike must not fire again as it settles.
    for _ in 0..240 {
        assert!(resumed.step().iter().all(|hit| hit.closing_speed < 0.5));
    }
    let rest = resumed.state(key(1)).unwrap();
    assert!(rest.sleeping && (rest.position[1] - 0.5).abs() < 0.02);
}
