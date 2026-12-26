//! A cut beam stands on its lintels only as long as its weight does.
#[path = "destruction/fixture.rs"]
mod fixture;
use fixture::cube;
use std::sync::Arc;
use voxel_core::destruction::{
    balance::{overhang, overhangs, Part},
    source::SourceMesh,
    stress::{Bearing, Load},
    volume::{Blueprint, Brush, Mode, Operation, Volume},
};
use voxel_core::math::{Box3i, Vector3f as V, Vector3i};

const PITCH: f32 = 0.125;

/// Four metres along X, half a metre high and wide.
fn beam() -> Volume {
    let source = Arc::new(SourceMesh::new(cube(V::new(2.0, 0.25, 0.25))).unwrap());
    Arc::new(Blueprint::prepare(source, PITCH, 2, false, 1).unwrap()).instance(Mode::Smooth)
}

/// The cells of a beam above a lintel under `x`.
fn lintel(beam: &Volume, x: f32) -> Box3i {
    let at = (V::new(x, -0.25, 0.0) - beam.origin()) / PITCH;
    Box3i::new(
        Vector3i::new(at.x as i32 - 1, at.y as i32 - 1, at.z as i32 - 2),
        Vector3i::new(3, 3, 5),
    )
}

fn seat(x: f32) -> (V, V) {
    (
        V::new(x - 0.125, -0.25, -0.25),
        V::new(x + 0.125, -0.25, 0.25),
    )
}

fn cut(volume: &mut Volume, position: V, extent: V) {
    volume
        .edit(position, Brush::Box(extent), Operation::Cut)
        .unwrap();
}

fn saw(beam: &mut Volume, x: f32) {
    cut(beam, V::new(x, 0.0, 0.0), V::new(0.2, 1.0, 1.0));
}

#[test]
fn each_half_of_a_cut_beam_has_its_own_weight_and_lintel() {
    let mut beam = beam();
    let ends = [lintel(&beam, -1.9), lintel(&beam, 1.9)];
    let whole = beam.parts(1, &ends).unwrap();
    assert_eq!(whole.len(), 1);
    assert_eq!(whole[0].touches, [0, 1]);
    assert_eq!(whole[0].samples, beam.solid_count());
    assert!((whole[0].mass - beam.relative_mass(1).unwrap()).abs() < 1e-4);
    assert!(whole[0].center.x.abs() < 0.01);

    saw(&mut beam, 0.5);
    let mut halves = beam.parts(1, &ends).unwrap();
    halves.sort_by(|a, b| a.center.x.total_cmp(&b.center.x));
    let [left, right]: [Part; 2] = halves.try_into().unwrap();
    assert_eq!(
        (left.touches.as_slice(), right.touches.as_slice()),
        (&[0][..], &[1][..])
    );
    assert_eq!(left.samples + right.samples, beam.solid_count());
    assert!(left.mass > right.mass && left.center.x < -0.7 && right.center.x > 1.2);
    // A box of the cell holds this part alone.
    let held = beam.loose_samples(&[Box3i::new(left.cell, Vector3i::splat(1))]);
    assert_eq!(held, Ok(right.samples));
}

#[test]
fn an_ornament_is_told_from_a_part_that_was_cut_off() {
    let mut faces = cube(V::new(2.0, 0.25, 0.25));
    for mut knob in cube(V::splat(0.15)) {
        knob.vertices = knob.vertices.map(|p| p + V::new(1.0, 0.52, 0.0));
        faces.push(knob);
    }
    let source = Arc::new(SourceMesh::new(faces).unwrap());
    let base = Arc::new(Blueprint::prepare(source, PITCH, 2, false, 1).unwrap());
    let mut beam = base.instance(Mode::Smooth);
    let details = |beam: &Volume| {
        let mut parts = beam.parts(1, &[]).unwrap();
        parts.sort_by_key(|part| part.samples);
        parts.iter().map(|part| part.detail).collect::<Vec<_>>()
    };
    assert_eq!(details(&beam), [true, false]);
    saw(&mut beam, -0.5);
    assert_eq!(details(&beam), [true, false, false]);
}

#[test]
fn the_seats_span_an_area_together() {
    let two = [seat(-1.9), seat(1.9)];
    assert_eq!(overhang(V::zero(), &two), Some(0.0));
    assert!((overhang(V::new(2.525, 0.0, 0.0), &two).unwrap() - 0.5).abs() < 1e-5);
    assert!((overhang(V::zero(), &two[1..]).unwrap() - 1.775).abs() < 1e-5);
    assert_eq!(overhang(V::zero(), &[]), None);
    // A row of cells, and a single point.
    let row = (V::new(-1.0, 0.0, 0.0), V::new(1.0, 0.0, 0.0));
    assert_eq!(overhang(V::new(0.0, 0.0, 0.3), &[row]), Some(0.3));
    let point = (V::zero(), V::zero());
    assert_eq!(overhang(V::new(0.3, 5.0, 0.4), &[point]), Some(0.5));
    // Three legs carry what lies between them, not what lies beside.
    let legs =
        [(0.0, 0.0), (4.0, 0.0), (0.0, 4.0)].map(|(x, z)| (V::new(x, 0.0, z), V::new(x, 0.0, z)));
    assert_eq!(overhang(V::new(1.0, 0.0, 1.0), &legs), Some(0.0));
    let beside = overhang(V::new(3.0, 0.0, 3.0), &legs).unwrap();
    assert!((beside - 2f32.sqrt()).abs() < 1e-5);
}

#[test]
fn a_weight_over_the_lintel_holds_the_free_end() {
    // Lintel, half of a beam, a block of wall on its end.
    let at = |x: f32, kg: f32| Load {
        kg,
        point: V::new(x, 0.0, 0.0),
    };
    let rest = |support: usize, member: usize| Bearing {
        support,
        member,
        point: V::new(-1.9, 0.0, 0.0),
        area: 0.125,
    };
    let seats = [seat(-1.9), seat(-1.9)];
    let out = |wall: f32| {
        overhangs(
            &[at(-1.9, 1000.0), at(-1.0, 100.0), at(-1.9, wall)],
            &[rest(0, 1), rest(1, 2)],
            &seats,
            &[f32::INFINITY; 3],
        )
        .unwrap()
    };
    let free = out(0.0);
    assert_eq!((free[0], free[2]), (None, None));
    assert!((free[1].unwrap() - 0.775).abs() < 1e-4);
    assert_eq!(out(900.0)[1], Some(0.0));
}

/// A span has lost its other pier. Its whole weight now lies on the edge of
/// the capital under this end, but the span falls and the capital stays.
#[test]
fn what_falls_does_not_pull_its_support_down() {
    let at = |x: f32, kg: f32| Load {
        kg,
        point: V::new(x, 0.0, 0.0),
    };
    let rest = |support: usize, member: usize, x: f32| Bearing {
        support,
        member,
        point: V::new(x, 0.0, 0.0),
        area: 1.0,
    };
    let bodies = [at(0.0, 9000.0), at(0.0, 100.0), at(4.0, 5000.0)];
    let contacts = [rest(0, 1, 0.0), rest(1, 2, 1.0)];
    let seats = [seat(0.0), seat(1.0)];
    let out = |limit: f32| overhangs(&bodies, &contacts, &seats, &[limit; 3]).unwrap();
    let held = out(f32::INFINITY);
    assert!(held[1].unwrap() > 0.7 && held[2].unwrap() > 2.8);
    let falls = out(0.25);
    assert_eq!((falls[1], falls[2]), (Some(0.0), held[2]));
}
