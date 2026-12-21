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
