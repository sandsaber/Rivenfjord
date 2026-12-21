#[path = "../../voxel-core/tests/destruction/fixture.rs"]
mod fixture;

use serde_json::{json, Value};
use voxel_core::destruction::{
    rigid::{Body, Key, Owner},
    service::Templates,
    volume::Mode,
};
use voxel_core::math::Vector3f;
use voxel_jolt::{Result, Server};

#[test]
fn restored_impact_fractures_once_and_every_crop_survives_reload() -> Result<()> {
    let source = Templates::default()
        .prepare(fixture::cube(Vector3f::splat(1.)), 0.125, 3, false)?
        .0
        .instance(Mode::Cubes);
    let key = Key {
        id: 1,
        generation: 1,
    };
    let spec = Body::from_volume(key, 0, [0., 6., 0.], &source, 1, 1600., 64).unwrap();
    let mut server = Server::new(32, 1)?;
    server.enable_damage();
    server.replace(&[], vec![spec.clone()])?;
    server.replace_terrain(
        7,
        1,
        [0.; 3],
        vec![[-10., 0., -10.], [0., 0., 10.], [10., 0., -10.]],
    )?;
    for _ in 0..120 {
        server.step()?;
        if server.damage().next().is_some() {
            break;
        }
    }
    let hit = server.damage().next().unwrap();
    assert_eq!(hit.strikes, 1);
    assert_eq!(hit.last.a, Owner::Member(key));
    assert!(hit.last.closing_speed > 5. && hit.last.impulse > 0.);
    let dir = tempfile::tempdir()?;
    let save = dir.path().join("world");
    server.save(&save, &Value::Null)?;
    drop(server);
    let (mut restored, _) = Server::load(&save, 1)?;
    restored.step()?;
    assert_eq!(restored.damage().next().unwrap().strikes, 1);
    assert!(restored.fracture(key, &source, 1600., 1).is_err());
    let crops = restored.fracture(key, &source, 1600., 2)?;
    assert!(crops.len() > 1);
    assert!(restored.fracture(key, &source, 1600., 20).is_err());
    let deltas: Vec<_> = crops.iter().map(|(key, v)| (*key, v.delta())).collect();
    restored.save(&save, &json!(deltas))?;
    drop(restored);
    let (mut final_world, payload) = Server::load(&save, 1)?;
    let records: Vec<(Key, Vec<u8>)> = serde_json::from_value(payload)?;
    let bodies = final_world.snapshot_bodies()?;
    assert_eq!(bodies.len(), records.len());
    let mut total = 0;
    for (body, (id, delta)) in bodies.iter().zip(records) {
        assert_eq!(body.key, id);
        let crop = source.fork_delta(&delta)?;
        assert_eq!(crop.solid_count(), body.members[0].samples);
        total += crop.solid_count();
    }
    assert_eq!(total, source.solid_count());
    assert!((bodies.iter().map(|b| b.mass).sum::<f32>() - spec.mass).abs() < 0.1);
    let mut stale = spec;
    stale.activation_tick = final_world.tick();
    assert!(final_world.replace(&[], vec![stale]).is_err());
    Ok(())
}

#[test]
fn compound_contact_is_charged_to_the_offset_member() -> Result<()> {
    let mut server = Server::new(3, 1)?;
    server.enable_damage();
    let mut target = Body::cuboid(
        Key {
            id: 1,
            generation: 1,
        },
        0,
        [0.; 3],
        [0.5; 3],
        200.,
    );
    let mut child = target.members[0].clone();
    child.key.id = 2;
    child.offset = [-2., 0., 0.];
    child.material = 6;
    target.members.push(child);
    target.center = [-1., 0., 0.];
    target.inertia = [100. / 3., 700. / 3., 700. / 3.];
    let mut striker = Body::cuboid(
        Key {
            id: 3,
            generation: 1,
        },
        0,
        [-5., 0., 0.],
        [0.5; 3],
        100.,
    );
    striker.linear[0] = 15.;
    server.replace(&[], vec![target, striker])?;
    for _ in 0..15 {
        server.step()?;
    }
    assert!(!server.damage().any(|d| d.member.id == 1));
    let hit = server.damage().find(|d| d.member.id == 2).unwrap();
    assert_eq!(hit.strikes, 1);
    assert!(hit.local_point[0] < -0.3 && hit.local_point[0] > -0.7);
    Ok(())
}
