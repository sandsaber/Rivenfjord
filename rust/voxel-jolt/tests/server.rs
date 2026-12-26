use voxel_core::destruction::rigid::{Body, Key, Point, Shape};
use voxel_jolt::{filter_mesh, Result, Server};

fn cube(id: u64) -> Body {
    Body::cuboid(Key { id, generation: 1 }, 0, [0., 3., 0.], [0.5; 3], 60.)
}

fn ground() -> Vec<Point> {
    vec![[-10., 0., -10.], [0., 0., 10.], [10., 0., -10.]]
}

#[test]
fn sleep_excavation_and_stale_revisions() -> Result<()> {
    for threads in [1, 4] {
        let mut server = Server::new(1, threads)?;
        server.replace_terrain(1, 1, [0.; 3], ground())?;
        server.replace(&[], vec![cube(1)])?;
        for _ in 0..180 {
            server.step()?;
        }
        let rest = &server.states()?[0];
        assert!((rest.position[1] - 0.5).abs() < 0.03 && rest.sleeping);
        assert!(server
            .replace_terrain(1, 2, [0.; 3], vec![[1.; 3]])
            .is_err());
        assert_eq!(server.collider_count(), 2);
        server.replace_terrain(1, 2, [0., -2., 0.], ground())?;
        for _ in 0..180 {
            server.step()?;
        }
        let rest = &server.states()?[0];
        assert!((rest.position[1] + 1.5).abs() < 0.03 && rest.sleeping);
        server.replace_terrain(1, 3, [0.; 3], vec![])?;
        assert!(server.replace_terrain(1, 2, [0.; 3], ground()).is_err());
        assert_eq!(server.collider_count(), 1);
    }
    Ok(())
}

#[test]
fn a_fast_body_does_not_pass_through_the_ground() -> Result<()> {
    for threads in [1, 4] {
        let mut server = Server::new(1, threads)?;
        server.replace_terrain(1, 1, [0.; 3], ground())?;
        let mut body = cube(1);
        // Over four metres a step, from two metres above a surface of no depth.
        body.position[1] = 2.;
        body.linear[1] = -250.;
        server.replace(&[], vec![body])?;
        for _ in 0..240 {
            server.step()?;
            assert!(server.states()?[0].position[1] > 0.);
        }
        let rest = &server.states()?[0];
        assert!((rest.position[1] - 0.5).abs() < 0.03 && rest.sleeping);
    }
    Ok(())
}

#[test]
fn replacement_is_atomic_at_capacity_even_on_native_rejection() -> Result<()> {
    let mut server = Server::new(2, 1)?;
    let parent = cube(1);
    let mut child = cube(2);
    child.members[0].offset = [1., 0., 0.];
    let mut group = parent.clone();
    group.members.extend(child.members.clone());
    server.replace(&[], vec![group])?;
    assert!(server.replace(&[], vec![cube(3)]).is_err());
    let mut invalid = cube(4);
    invalid.mass = f32::NAN;
    assert!(server
        .replace(&[parent.key], vec![cube(3), invalid])
        .is_err());
    assert_eq!(server.states()?[0].key, parent.key);
    assert_eq!(server.collider_count(), 2);
    let mut fresh = parent.clone();
    fresh.key.generation = 2;
    fresh.members[0].key = fresh.key;
    assert!(server
        .replace(&[parent.key], vec![fresh.clone(), child.clone()])
        .is_err());
    child.members[0].key.generation = 2;
    server.replace(&[parent.key], vec![fresh.clone(), child])?;
    assert_eq!(server.states()?.len(), 2);
    assert!(server.replace(&[parent.key], vec![]).is_err());
    server.step()?;
    assert!(server.replace(&[fresh.key], vec![cube(5)]).is_err());
    assert_eq!(server.tick(), 1);
    Ok(())
}

#[test]
fn malformed_rigid_and_terrain_transforms_leave_the_world_unchanged() -> Result<()> {
    let mut server = Server::new(1, 1)?;
    let mutations: [fn(&mut Body); 6] = [
        |body| body.position[0] = f32::INFINITY,
        |body| body.rotation[3] = 2.,
        |body| body.inertia[0] = 0.,
        |body| body.members[0].rotation = [0.; 4],
        |body| body.members[0].offset[0] = f32::NAN,
        |body| body.center[0] = f32::INFINITY,
    ];
    for mutate in mutations {
        let mut body = cube(1);
        mutate(&mut body);
        assert!(server.replace(&[], vec![body]).is_err());
        assert_eq!(server.collider_count(), 0);
    }
    server.replace(&[], vec![cube(1)])?;
    server.replace_terrain(1, 1, [0.; 3], ground())?;
    assert!(server
        .replace_terrain(1, 2, [f32::NAN, 0., 0.], vec![])
        .is_err());
    assert_eq!(server.terrain_revision(1), Some(1));
    Ok(())
}

#[test]
fn rotated_member_box_supports_a_displaced_model_origin() -> Result<()> {
    let mut body = cube(1);
    let member = &mut body.members[0];
    member.rotation = glam::Quat::from_rotation_z(std::f32::consts::FRAC_PI_2).to_array();
    member.offset = [0., -0.25, 0.];
    member.shapes = vec![Shape::Box {
        center: [-1., 0., 0.],
        half: [0.5; 3],
    }];
    body.center = [0., -1.25, 0.];
    let mut server = Server::new(1, 1)?;
    server.replace_terrain(1, 1, [0.; 3], ground())?;
    server.replace(&[], vec![body])?;
    assert_eq!(server.states()?[0].position, [0., 3., 0.]);
    for _ in 0..180 {
        server.step()?;
    }
    assert!((server.states()?[0].position[1] - 1.75).abs() < 0.03);
    Ok(())
}

#[test]
fn filtering_retains_only_whole_triangles_and_rejects_bad_input() -> Result<()> {
    let mut faces = ground();
    faces.extend([[0.; 3]; 3]);
    assert_eq!(filter_mesh(&mut faces)?, 1);
    assert_eq!(faces, ground());
    assert_eq!(filter_mesh(&mut faces)?, 0);
    faces.pop();
    assert!(filter_mesh(&mut faces).is_err());
    Ok(())
}

#[test]
fn host_push_validates_generation_and_bounds_the_velocity_change() -> Result<()> {
    let mut server = Server::new(1, 1)?;
    let body = cube(1);
    let key = body.key;
    server.replace(&[], vec![body])?;
    assert!(!server.push_host(Key {
        id: 2,
        generation: 1
    })?);
    assert!(!server.push_host(Key {
        id: 1,
        generation: 2
    })?);
    assert_eq!(server.states()?[0].linear, [0.; 3]);
    assert!(server.push_host(key)?);
    let linear = server.states()?[0].linear;
    assert!((linear[0] - 0.75).abs() < 0.001);
    assert_eq!(linear[1..], [0., 0.]);
    Ok(())
}

#[test]
fn distant_drop_only_wakes_nearby_lots_and_retires_panels() -> Result<()> {
    use voxel_jolt::town::Town;
    // The ridge is on the other side of the map from the filmed impact.
    for (x, mass, expected) in [(400., 5000., 0), (-106., 1., 0), (-106., 5000., 1)] {
        let mut server = Server::new(1, 1)?;
        server.enable_damage();
        let mut town = Town::new()?;
        let mut body = cube(1);
        body.position = [x + 32., 54., -131.];
        body.members[0].offset = [-32., 0., 0.];
        body.center = [-32., 0., 0.];
        body.mass = mass;
        body.inertia = [mass / 6.; 3];
        let key = body.key;
        server.replace(&[], vec![body])?;
        let mut peak = 0;
        for _ in 0..110 {
            server.step_with_town(Some(&mut town))?;
            let frame = town.wire(server.tick());
            peak = peak.max(frame[4]);
            assert_eq!(frame[5], frame[6]);
        }
        assert_eq!(town.broken(), expected);
        if expected > 0 {
            assert_eq!(town.wire(server.tick())[7], 0);
        }
        assert_eq!(peak > 0, x < 0.);
        assert!(peak < 5);
        server.replace(&[key], vec![])?;
        for _ in 0..220 {
            server.step_with_town(Some(&mut town))?;
        }
        let last = town.wire(server.tick());
        assert_eq!(&last[4..7], &[0, 0, expected as u8]);
        server.step_with_town(Some(&mut town))?;
        assert_eq!(last[4..], town.wire(server.tick())[4..]);
    }
    Ok(())
}
