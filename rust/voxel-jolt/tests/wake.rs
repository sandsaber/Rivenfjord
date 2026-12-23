//! Compare ordinary Jolt sleep with the district's static replacement policy.
use oxijolt::prelude::*;
use voxel_jolt::{Result, HZ};

fn stack(fixed: bool) -> Result<[f32; 3]> {
    let mut world = PhysicsWorld::new(
        WorldSettings::default()
            .single_threaded()
            .gravity([0., -9.8, 0.].into()),
    )?;
    let shape = Shape::new_box([0.5; 3].into())?;
    let support = world.create_body(&shape, &BodySettings::new_static())?;
    let mut blocks = Vec::new();
    for y in [1.01, 2.02] {
        blocks.push(world.create_body(
            &shape,
            &BodySettings::new_dynamic().position([0., y, 0.].into()),
        )?);
    }
    world.create_body(
        &shape,
        &BodySettings::new_static().position([10., 0., 0.].into()),
    )?;
    let control = world.create_body(
        &shape,
        &BodySettings::new_dynamic().position([10., 1.01, 0.].into()),
    )?;
    for _ in 0..180 {
        assert!(world.step(1. / HZ as f32)?.is_complete());
    }
    assert!(world.body(control)?.is_sleeping());
    for id in &blocks {
        assert!(world.body(*id)?.is_sleeping());
    }
    if fixed {
        for id in &mut blocks {
            let body = world.body(*id)?;
            let settings = BodySettings::new_static()
                .position(body.position())
                .rotation(body.rotation());
            world.remove_body(*id)?;
            *id = world.create_body(&shape, &settings)?;
        }
    }
    let ids = [blocks[0], blocks[1], control];
    let heights = |world: &PhysicsWorld| -> Result<[f32; 3]> {
        let mut y = [0.; 3];
        for (index, id) in ids.iter().enumerate() {
            let p: [f32; 3] = world.body(*id)?.position().into();
            y[index] = p[1];
        }
        Ok(y)
    };
    let start = heights(&world)?;
    world.remove_body(support)?;
    for _ in 0..30 {
        assert!(world.step(1. / HZ as f32)?.is_complete());
    }
    let end = heights(&world)?;
    assert!(world.body(control)?.is_sleeping());
    Ok(std::array::from_fn(|i| start[i] - end[i]))
}

#[test]
fn removing_a_pier_wakes_the_dynamic_stack_but_cannot_move_a_static_proxy() -> Result<()> {
    let sleeping = stack(false)?;
    let fixed = stack(true)?;
    println!(
        "Drop after 30 steps (m), lower, upper, control. Sleeping {sleeping:?}, fixed {fixed:?}"
    );
    assert!(sleeping[0] > 1. && sleeping[1] > 1.);
    assert_eq!(sleeping[2], 0.);
    assert_eq!(fixed, [0.; 3]);
    Ok(())
}
