use std::sync::Arc;
use voxel_core::{
    destruction::{
        archive::{delta_mode, delta_mode_with_catalogue},
        catalogue::Catalogue,
        source::SourceMesh,
        support::SupportConfig,
        volume::{Blueprint, Brush, Exposure, Mode, Operation, Volume},
    },
    math::Vector3f as V,
};

#[path = "destruction/fixture.rs"]
mod fixture;

const PACK: &str = include_str!("../src/destruction/coast.json");
fn template() -> Arc<Blueprint> {
    let source = Arc::new(SourceMesh::new(fixture::cube(V::splat(0.75))).unwrap());
    Arc::new(Blueprint::prepare(source, 0.5, 2, false, 31).unwrap())
}
fn fresh() -> Volume {
    template().instance_with_catalogue(Mode::Smooth, Catalogue::coast().unwrap())
}
fn pulse(v: &mut Volume, p: V, event: Exposure) -> usize {
    v.expose(p, Brush::Sphere(0.1), 2, event).unwrap()
}
fn release(v: &mut Volume) -> Volume {
    let mut parts = v
        .detach(
            &[],
            SupportConfig {
                faces: 0,
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(parts.len(), 1);
    parts.remove(0)
}

#[test]
fn normalization_rejects_bad_schema_units_gaps_conflicts_and_missing_keys() {
    let mut pack: serde_json::Value = serde_json::from_str(PACK).unwrap();
    let mut extra = pack["materials"][0].clone();
    extra["id"] = 8.into();
    extra["key"] = "test:other".into();
    pack["materials"].as_array_mut().unwrap().push(extra);
    let first = Catalogue::compile(&pack.to_string()).unwrap();
    pack["materials"].as_array_mut().unwrap().reverse();
    let second = Catalogue::compile(&pack.to_string()).unwrap();
    assert_eq!(first.manifest(), second.manifest());
    assert_eq!(second.id("test:other"), Some(8));
    for (before, after) in [
        ("\"schema\": 1", "\"schema\": 2"),
        ("380", "0"),
        ("380", "100001"),
        ("density_kg_m3", "density"),
        ("160000", "-1"),
        ("7,", "8,"),
        ("core:wood", "core:missing"),
        ("coast:charred_wood", "core:wood"),
        ("threshold\": 2", "threshold\": 0"),
    ] {
        let invalid = PACK.replace(before, after);
        assert!(Catalogue::compile(&invalid).is_err(), "{before} => {after}");
    }
    let rule = pack["reactions"][0].clone();
    pack["reactions"].as_array_mut().unwrap().push(rule);
    assert!(Catalogue::compile(&pack.to_string()).is_err());
    pack["reactions"].as_array_mut().unwrap().pop();
    pack["materials"][0]["id"] = 7.into();
    assert!(Catalogue::compile(&pack.to_string()).is_err());
}

#[test]
fn dry_and_wet_timber_keep_damage_until_repair_and_do_no_idle_work() {
    let mut dry = fresh();
    let p = V::zero();
    assert_eq!(dry.element_count(), 0);
    let revision = dry.revision();
    assert_eq!(
        dry.expose(p, Brush::Sphere(0.1), 1, Exposure::Heat)
            .unwrap(),
        0
    );
    assert_eq!(dry.revision(), revision);
    let mut wet = dry.clone();
    assert_eq!(pulse(&mut wet, p, Exposure::Water), 1);
    assert_eq!(pulse(&mut wet, p, Exposure::Water), 0);
    for _ in 0..2 {
        assert_eq!(pulse(&mut dry, p, Exposure::Heat), 1);
        assert_eq!(pulse(&mut wet, p, Exposure::Heat), 1);
    }
    assert_eq!(dry.material_at(p, 2), Some(7));
    assert_eq!(dry.element_count(), 0);
    assert_eq!(wet.material_at(p, 2), Some(2));
    assert_eq!(wet.element_count(), 1);
    assert!(wet.material_load_ratio(2, 650., 100.).unwrap() > 0.);
    let mut restored = fresh().fork_delta(&wet.delta()).unwrap();
    assert_eq!(pulse(&mut restored, p, Exposure::Heat), 1);
    assert_eq!(dry.delta(), restored.delta());
    assert_eq!(pulse(&mut wet, p, Exposure::Water), 1);
    wet.edit(p, Brush::Sphere(0.1), Operation::Restore).unwrap();
    assert_eq!(wet.element_count(), 0);
    assert_eq!(wet.delta(), fresh().delta());
    dry.edit(p, Brush::Sphere(0.1), Operation::Restore).unwrap();
    assert_eq!(dry.delta(), wet.delta());
}

#[test]
fn migration_peer_replay_and_rigid_handoff_preserve_all_materials() {
    let mut old = template().instance(Mode::Smooth);
    let p = V::new(0.5, 0., 0.);
    assert!(old
        .edit(p, Brush::Sphere(0.1), Operation::Build(7))
        .is_err());
    old.edit(p, Brush::Sphere(0.1), Operation::Cut).unwrap();
    let v1 = old.delta();
    assert_eq!(delta_mode(&v1, false), Ok(Mode::Smooth));
    let mut host = fresh().fork_delta(&v1).unwrap();
    host.edit(p, Brush::Sphere(0.1), Operation::Build(5))
        .unwrap();
    assert_eq!(host.material_at(p, 2), Some(5));
    let intact = fresh().relative_mass(2).unwrap() * 1600.;
    let metal = host.relative_mass(2).unwrap() * 1600.;
    assert!((metal - intact - 0.125 * (5500. - 650.)).abs() < 0.01);
    let wing = V::new(1., 0., 0.);
    host.edit(wing, Brush::Sphere(0.1), Operation::Build(7))
        .unwrap();
    assert_eq!(host.material_at(wing, 2), Some(7));
    assert_eq!(pulse(&mut host, V::zero(), Exposure::Heat), 1);
    let packet = host.delta();
    assert!(delta_mode(&packet, false).is_err());
    let peer_catalogue = Catalogue::compile(PACK).unwrap();
    assert_eq!(
        delta_mode_with_catalogue(&packet, false, &peer_catalogue),
        Ok(Mode::Smooth)
    );
    let peer = template().instance_with_catalogue(Mode::Smooth, peer_catalogue);
    let mut client = peer.fork_delta(&packet).unwrap();
    assert_eq!(client.delta(), packet);
    let other = Catalogue::compile(&PACK.replace("380", "381")).unwrap();
    assert!(delta_mode_with_catalogue(&packet, false, &other).is_err());
    assert!(template()
        .instance_with_catalogue(Mode::Smooth, other)
        .fork_delta(&packet)
        .is_err());
    assert!(old.fork_delta(&packet).is_err());
    for end in [0, 4, 16, packet.len() - 1] {
        assert!(peer.fork_delta(&packet[..end]).is_err());
    }
    let mass = host.relative_mass(2).unwrap() * 1600.;
    let chip = release(&mut host);
    let peer_chip = release(&mut client);
    assert_eq!(host.element_count(), 0);
    assert_eq!(chip.element_count(), 1);
    assert_eq!(chip.delta(), peer_chip.delta());
    let mut back = peer.fork_delta(&chip.delta()).unwrap();
    assert_eq!(back.material_at(wing, 2), Some(7));
    assert_eq!(back.material_at(p, 2), Some(5));
    let a = back.body_shape(1, false, 2, 1600., 0.04).mass.unwrap();
    let b = chip.body_shape(128, false, 2, 1600., 0.04).mass.unwrap();
    assert!((a.mass_kg - mass).abs() < 0.01);
    assert_eq!((a.center, a.inertia), (b.center, b.inertia));
    assert!(a.center.x > 0.);
    assert_eq!(pulse(&mut back, V::zero(), Exposure::Heat), 1);
    assert_eq!(back.material_at(V::zero(), 2), Some(7));
    let charred = back.catalogue().material(7).unwrap();
    assert!(charred.response(200., 1., 1.).is_some());
    assert!(back
        .catalogue()
        .material(2)
        .unwrap()
        .response(200., 1., 1.)
        .is_none());
}

#[test]
fn mixed_section_is_weaker_after_charring_and_stronger_after_a_metal_repair() {
    let mut wall = fresh();
    let p = V::zero();
    let shape = || Brush::Box(V::new(0.1, 0.1, 1.0));
    wall.edit(p, shape(), Operation::Cut).unwrap();
    let ratio = |v: &Volume| v.material_load_ratio(2, 650., 100000.).unwrap();
    let cut = ratio(&wall);
    assert!(cut > 0.);
    let repair = V::new(0., 0., 0.5);
    wall.edit(repair, Brush::Sphere(0.1), Operation::Build(5))
        .unwrap();
    assert!(ratio(&wall) < cut);
    wall.edit(repair, Brush::Sphere(0.1), Operation::Cut)
        .unwrap();
    assert_eq!(ratio(&wall), cut);
    wall.edit(p, shape(), Operation::Restore).unwrap();
    assert_eq!(ratio(&wall), 0.);
    for _ in 0..2 {
        wall.expose(p, shape(), 2, Exposure::Heat).unwrap();
    }
    assert!(ratio(&wall) > 0.);
    assert_eq!(
        ratio(&fresh().fork_delta(&wall.delta()).unwrap()),
        ratio(&wall)
    );
    assert!(!wall
        .crush_material_with_ground(2, 650., 1e7, 1, None)
        .unwrap()
        .is_empty());
}

#[test]
fn burn_front_respects_wet_wood_and_metal_patches() {
    let mut wall = fresh();
    let metal = V::new(0.5, 0., 0.);
    let wet = V::new(-0.5, 0., 0.);
    wall.edit(metal, Brush::Sphere(0.1), Operation::Cut)
        .unwrap();
    wall.edit(metal, Brush::Sphere(0.1), Operation::Build(5))
        .unwrap();
    assert_eq!(pulse(&mut wall, wet, Exposure::Water), 1);
    let initial = wall.solid_count();
    for _ in 0..2 {
        wall.expose(V::zero(), Brush::Sphere(0.55), 2, Exposure::Heat)
            .unwrap();
    }
    assert_eq!(wall.material_at(wet, 2), Some(2));
    assert_eq!(wall.material_at(V::zero(), 2), Some(7));
    let mut resumed = fresh().fork_delta(&wall.delta()).unwrap();
    let removed = resumed
        .edit(V::zero(), Brush::Sphere(0.55), Operation::BurnChar(2))
        .unwrap();
    assert_eq!(removed, 5);
    assert_eq!(initial - resumed.solid_count(), removed);
    assert_eq!(resumed.material_at(metal, 2), Some(5));
    assert_eq!(resumed.material_at(wet, 2), Some(2));
    assert_eq!(
        resumed
            .edit(V::zero(), Brush::Sphere(0.55), Operation::BurnChar(2))
            .unwrap(),
        0
    );
    assert!(fresh().fork_delta(&resumed.delta()).is_ok());
}
