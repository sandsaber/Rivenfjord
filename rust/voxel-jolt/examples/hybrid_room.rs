//! Headless server-side probe of the front collision proxy. Uses the same
//! local commands as the Godot comparison, up to the final seam release.
use oxijolt::prelude::*;
use std::sync::Arc;
use std::time::Instant;
use voxel_core::destruction::hybrid::{Assembly, Path, Template};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

const COMMANDS: &[&[i32]] = &[
    &[0, 1],
    &[0, 2],
    &[0, 3],
    &[4, -3, 12, 17, 4],
    &[1, -6, 0, 16, 6, 16, 19],
    &[2, -6, 0, 16, 6, 8, 19],
    &[1, -6, 0, 16, 6, 16, 19],
    &[1, 10, 19, 16, 16, 20, 19],
];

fn shape(room: &Assembly) -> Result<Shape> {
    let mut boxes = Vec::new();
    for r in room.boxes(0).ok_or("missing front")?.chunks_exact(6) {
        let half: [f32; 3] = std::array::from_fn(|i| (r[i + 3] - r[i]) as f32 / 16.);
        let center: [f32; 3] = std::array::from_fn(|i| (r[i + 3] + r[i]) as f32 / 16.);
        boxes.push((
            Shape::new_box_with_convex_radius(half.into(), 0.001)?,
            center,
        ));
    }
    let parts: Vec<_> = boxes
        .iter()
        .map(|(child, p)| CompoundChild {
            shape: child,
            position: (*p).into(),
            rotation: [0., 0., 0., 1.].into(),
            user_data: 0,
        })
        .collect();
    Ok(Shape::new_compound(&parts)?)
}

fn blocked(world: &PhysicsWorld, x: f32) -> Result<bool> {
    let ray = RayCast::new([x, 0.81, 3.8].into(), [0., 0., -2.8].into());
    Ok(world.cast_ray(&ray, &QueryFilter::new())?.is_some())
}

fn run(asset: Arc<Template>, path: Path) -> Result<Vec<u128>> {
    let mut world = PhysicsWorld::new(WorldSettings::default().single_threaded())?;
    let mut room = Assembly::new(asset, path);
    let id = world.create_body(&shape(&room)?, &BodySettings::new_static())?;
    let mut times = Vec::new();
    for (i, &cmd) in COMMANDS.iter().enumerate() {
        let start = Instant::now();
        let row = room.apply(i as i64, cmd).ok_or("bad command")?;
        let prepared = (row[2] != 0).then(|| shape(&room)).transpose()?;
        assert!(room.accept(row[0]));
        if let Some(next) = prepared {
            world
                .body_mut(id)?
                .set_shape(&next, None, Activation::DontActivate)?;
        }
        let closed = blocked(&world, 0.)?;
        let pier = blocked(&world, 1.47)?;
        times.push(start.elapsed().as_nanos());
        assert_eq!(closed, path == Path::Authored || !matches!(i, 4 | 6 | 7));
        assert!(pier);
    }
    Ok(times)
}

fn main() -> Result<()> {
    let asset = Template::bake(&[
        -16, 0, 16, 16, 20, 19, 20, 0, -12, 23, 20, 12, -16, 0, -19, 16, 20, -16, -23, 0, -12, -20,
        20, 12, -24, 20, -20, 24, 22, 20, -24, 22, 18, 24, 40, 20, 22, 22, -18, 24, 40, 18, -24,
        22, -20, 24, 40, -18, -24, 22, -18, -22, 40, 18, -24, 40, -20, 24, 42, 20,
    ])
    .ok_or("invalid stock")?;
    let arms = [
        ("authored", Path::Authored),
        ("voxel", Path::Voxel),
        ("hybrid", Path::Hybrid),
    ];
    for (_, path) in arms {
        run(asset.clone(), path)?;
    }
    println!("group,path,three_seams_ns,first_hole_ns,door_ns,all_eight_ns");
    for group in 0..12 {
        for k in 0..3 {
            let (name, path) = arms[(group + if group % 2 == 0 { k } else { 2 - k }) % 3];
            let t = run(asset.clone(), path)?;
            let common = t[..3].iter().sum::<u128>();
            if path == Path::Authored {
                println!("{group},{name},{common},,,");
            } else {
                println!(
                    "{group},{name},{common},{},{},{}",
                    t[3],
                    t[4],
                    t.iter().sum::<u128>()
                );
            }
        }
    }
    Ok(())
}
