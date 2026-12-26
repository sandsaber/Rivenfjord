use glam::{Quat, Vec3};
use serde_json::Value;
use voxel_core::destruction::rigid::{Body, Key};
use voxel_jolt::{Result, Server};

fn key(id: u64, generation: u32) -> Key {
    Key { id, generation }
}

fn stack() -> Body {
    let mut body = Body::cuboid(key(1, 1), 0, [0., 4., 0.], [0.5; 3], 300.);
    for (id, y) in [(2, 1.), (3, 2.)] {
        let mut member = body.members[0].clone();
        member.key.id = id;
        member.offset[1] = y;
        body.members.push(member);
    }
    body.center = [0., 1., 0.];
    body.inertia = [250., 50., 250.];
    body
}

fn near(actual: [f32; 3], expected: Vec3) {
    assert!(
        (Vec3::from(actual) - expected).length() < 0.0001,
        "{actual:?} != {expected:?}"
    );
}

#[test]
fn split_preserves_member_poses_and_mass_and_child_can_split_again() -> Result<()> {
    let mut server = Server::new(3, 1)?;
    let mut body = stack();
    let rotation = Quat::from_rotation_y(0.7);
    body.rotation = rotation.to_array();
    body.linear = [0.4, 0.6, 0.8];
    body.angular = [0., 0., 1.];
    server.replace(&[], vec![body.clone()])?;
    assert!(!server.split_host(key(1, 2), 2)?);
    assert!(!server.split_host(key(1, 1), 9)?);
    assert!(server.split_host(key(1, 1), 2)?);
    assert!(!server.split_host(key(1, 1), 2)?);
    let mut pieces = server.snapshot_bodies()?;
    pieces.sort_by_key(|b| b.key);
    assert_eq!(pieces.len(), 2);
    let (lower, upper) = (&pieces[0], &pieces[1]);
    assert_eq!(lower.key, key(1, 2));
    assert_eq!(upper.key, key(4, 1));
    assert_eq!(
        lower.members.iter().map(|m| m.key).collect::<Vec<_>>(),
        vec![key(1, 2)]
    );
    assert_eq!(
        upper.members.iter().map(|m| m.key).collect::<Vec<_>>(),
        vec![key(2, 2), key(3, 2)]
    );
    assert_eq!(lower.mass + upper.mass, body.mass);
    for piece in &pieces {
        assert_eq!(piece.activation_tick, server.tick());
        near(piece.position, Vec3::from(body.position));
        near(
            piece.rotation[..3].try_into()?,
            Vec3::from_slice(&body.rotation[..3]),
        );
        near(piece.angular, Vec3::from(body.angular));
        for member in &piece.members {
            let original = body
                .members
                .iter()
                .find(|m| m.key.id == member.key.id)
                .unwrap();
            assert_eq!(member.offset, original.offset);
            assert_eq!(member.rotation, original.rotation);
        }
        let arm = rotation * (Vec3::from(piece.center) - Vec3::from(body.center));
        let kick = if piece.key == upper.key {
            Vec3::X * 5.
        } else {
            Vec3::ZERO
        };
        near(
            piece.linear,
            Vec3::from(body.linear) + Vec3::from(body.angular).cross(arm) + kick,
        );
    }
    assert!(!server.split_host(lower.key, 1)?);
    assert!(!server.split_host(upper.key, 1)?);
    assert!(server.split_host(upper.key, 3)?);
    assert!(!server.split_host(upper.key, 3)?);
    server.step()?;
    let pieces = server.snapshot_bodies()?;
    assert_eq!(pieces.len(), 3);
    assert!(pieces.iter().all(|b| b.members.len() == 1));
    assert!(pieces.iter().any(|b| b.members[0].key == key(3, 3)));
    assert_eq!(pieces.iter().map(|b| b.mass).sum::<f32>(), body.mass);
    Ok(())
}

#[test]
fn split_weighs_members_by_volume_not_by_samples() -> Result<()> {
    let mut server = Server::new(3, 1)?;
    let mut body = stack();
    // The same solid as the other two, on a grid five times as fine.
    body.members[0].samples = 125;
    body.members[0].pitch = body.members[1].pitch / 5.;
    server.replace(&[], vec![body])?;
    assert!(server.split_host(key(1, 1), 2)?);
    let mut pieces = server.snapshot_bodies()?;
    pieces.sort_by_key(|b| b.key);
    assert!((pieces[0].mass - 100.).abs() < 0.01, "{}", pieces[0].mass);
    assert!((pieces[1].mass - 200.).abs() < 0.01, "{}", pieces[1].mass);
    Ok(())
}

#[test]
fn equal_height_split_preserves_damage_through_restart() -> Result<()> {
    let mut server = Server::new(3, 1)?;
    server.enable_damage();
    let mut body = Body::cuboid(key(1, 1), 0, [0., 0., 0.], [0.5; 3], 200.);
    let mut child = body.members[0].clone();
    child.key.id = 2;
    child.offset[0] = -2.;
    child.material = 6;
    body.members.push(child);
    body.center = [-1., 0., 0.];
    body.inertia = [100. / 3., 700. / 3., 700. / 3.];
    let mut striker = Body::cuboid(key(3, 1), 0, [-5., 0., 0.], [0.5; 3], 100.);
    striker.linear[0] = 15.;
    server.replace(&[], vec![body, striker])?;
    for _ in 0..15 {
        server.step()?;
    }
    let damage = server.damage().find(|d| d.member.id == 2).unwrap().clone();
    assert!(server.split_host(key(1, 1), 2)?);
    let hit = server.damage().find(|d| d.member.id == 2).unwrap();
    assert_eq!(hit.member, key(2, 2));
    assert_eq!(hit.strikes, damage.strikes);
    assert_eq!(hit.energy_j, damage.energy_j);
    assert_eq!(hit.local_point, damage.local_point);
    let dir = tempfile::tempdir()?;
    let checkpoint = dir.path().join("split");
    server.save(&checkpoint, &Value::Null)?;
    drop(server);
    let (mut restored, _) = Server::load(&checkpoint, 1)?;
    let hit = restored.damage().find(|d| d.member.id == 2).unwrap();
    assert_eq!(hit.member, key(2, 2));
    assert_eq!(hit.strikes, damage.strikes);
    // Both resulting single-shape compounds still map contact member IDs.
    restored.step()?;
    Ok(())
}
