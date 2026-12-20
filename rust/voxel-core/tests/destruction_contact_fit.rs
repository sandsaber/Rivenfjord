//! The authored convex envelope and the occupied cell union differ at a
//! sloping boundary. Check the additional shape clipping independently of
//! the voxel mass ledger, using exact planar polygon clipping as the oracle.
#[path = "destruction/fixture.rs"]
mod fixture;

use fixture::{cube, face, Y};
use std::time::Instant;
use voxel_core::destruction::{
    debris::MassBoxes,
    service::Templates,
    support::SupportConfig,
    volume::{Brush, Mode, Operation, Volume},
};
use voxel_core::math::{
    conv::vec3i_to_vec3f as float, vector3::math as v, Box3i, Vector3f as V, Vector3i as I,
};

const PITCH: f32 = 0.25;
const SKIN: f32 = 0.005;
const RADIUS: f32 = 3.5;
const HEIGHT: f32 = 8.0;
const EPS: f32 = 1e-5;
type Bounds = (V, V);
type Point = [f64; 2];

fn dodecagon() -> Volume {
    let ring = (0..12)
        .map(|i| {
            let angle = std::f32::consts::TAU * (i as f32 + 0.5) / 12.0;
            V::new(angle.cos(), 0.0, angle.sin()) * (RADIUS / (std::f32::consts::PI / 12.0).cos())
        })
        .collect::<Vec<_>>();
    let half = Y * (HEIGHT * 0.5);
    let mut triangles = Vec::new();
    for i in 0..12 {
        let a = ring[(i + 11) % 12] - half;
        let b = ring[i] - half;
        let c = ring[i] + half;
        let d = ring[(i + 11) % 12] + half;
        for vertices in [[a, b, c], [c, d, a], [half, d, c], [-half, b, a]] {
            triangles.push(face(vertices, [[0.0; 2]; 3], 0));
        }
    }
    Templates::default()
        .prepare(triangles, PITCH, 2, false)
        .unwrap()
        .0
        .instance(Mode::Smooth)
}

fn cropped() -> Volume {
    let mut original = dodecagon();
    assert!(original.intact_convex_hull().is_some());
    original
        .edit(-Y * 2.0, Brush::Box(V::new(5.0, 0.25, 5.0)), Operation::Cut)
        .unwrap();
    let mut parts = original.detach(&[], SupportConfig::default()).unwrap();
    assert_eq!(parts.len(), 1);
    assert!(original.solid_count() > 0);
    let volume = parts.remove(0);
    assert!(volume.intact_convex_hull().is_none());
    assert!(!volume.has_paint());
    volume
}

fn clip_polygon(polygon: &[Point], normal: Point, offset: f64) -> Vec<Point> {
    let distance = |p: Point| normal[0] * p[0] + normal[1] * p[1] - offset;
    let mut result = Vec::new();
    for (&a, &b) in polygon.iter().zip(polygon.iter().cycle().skip(1)) {
        let (da, db) = (distance(a), distance(b));
        if da <= 0.0 {
            result.push(a);
        }
        if (da <= 0.0) != (db <= 0.0) {
            let t = da / (da - db);
            result.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
        }
    }
    result
}

fn box_volume((lo, hi): Bounds) -> f64 {
    (0..3).map(|i| f64::from(hi[i] - lo[i])).product()
}

/// Exact vertical prism/box intersection by clipping the horizontal
/// rectangle against the twelve analytic supporting planes.
fn authored_overlap((lo, hi): Bounds) -> f64 {
    let (a, b, c, d) = (
        f64::from(lo.x),
        f64::from(lo.z),
        f64::from(hi.x),
        f64::from(hi.z),
    );
    let mut polygon = vec![[a, b], [c, b], [c, d], [a, d]];
    for i in 0..12 {
        let angle = std::f64::consts::TAU * i as f64 / 12.0;
        polygon = clip_polygon(&polygon, [angle.cos(), angle.sin()], f64::from(RADIUS));
    }
    let area = polygon
        .iter()
        .zip(polygon.iter().cycle().skip(1))
        .map(|(a, b)| a[0] * b[1] - a[1] * b[0])
        .sum::<f64>()
        .abs()
        * 0.5;
    let height = (hi.y.min(HEIGHT * 0.5) - lo.y.max(-HEIGHT * 0.5)).max(0.0);
    area * f64::from(height)
}

fn excess(props: &MassBoxes) -> (f64, f64) {
    let total = props.boxes.iter().copied().map(box_volume).sum::<f64>();
    let inside = props
        .boxes
        .iter()
        .copied()
        .map(authored_overlap)
        .sum::<f64>();
    (total - inside, inside)
}

fn assert_limits(original: &MassBoxes, inset: &MassBoxes, fitted: &MassBoxes) {
    assert_eq!(original.boxes.len(), fitted.boxes.len());
    for (i, (&(a, b), &(lo, hi))) in original.boxes.iter().zip(&fitted.boxes).enumerate() {
        let (skin_lo, skin_hi) = inset.boxes[i];
        for axis in 0..3 {
            assert!(lo[axis] >= skin_lo[axis] - EPS && hi[axis] <= skin_hi[axis] + EPS);
            assert!(
                lo[axis] - a[axis] <= PITCH * 0.5 + EPS && b[axis] - hi[axis] <= PITCH * 0.5 + EPS
            );
            assert!(hi[axis] - lo[axis] >= (b[axis] - a[axis]).min(PITCH) * 0.5 - EPS);
        }
        for (j, &(c, d)) in original.boxes[..i].iter().enumerate() {
            let (lo2, hi2) = fitted.boxes[j];
            let (skin_lo2, skin_hi2) = inset.boxes[j];
            let shared = v::min(b, d) - v::max(a, c);
            for axis in 0..3 {
                let tangents = [(axis + 1) % 3, (axis + 2) % 3];
                if tangents.iter().any(|&t| shared[t] <= 0.0) {
                    continue;
                }
                if a[axis] == d[axis] || b[axis] == c[axis] {
                    if a[axis] == d[axis] {
                        assert_eq!(lo[axis], a[axis]);
                        assert_eq!(hi2[axis], d[axis]);
                    } else {
                        assert_eq!(hi[axis], b[axis]);
                        assert_eq!(lo2[axis], c[axis]);
                    }
                    for t in tangents {
                        let before = skin_hi[t].min(skin_hi2[t]) - skin_lo[t].max(skin_lo2[t]);
                        let after = hi[t].min(hi2[t]) - lo[t].max(lo2[t]);
                        assert!(after > 0.0 && after + EPS >= before * 0.5);
                    }
                }
            }
        }
    }
    assert_eq!(original.center, fitted.center);
    assert_eq!(original.inertia, fitted.inertia);
}

#[test]
fn fit_reduces_the_authored_excess_of_a_cropped_dodecagon() {
    let volume = cropped();
    let delta = volume.delta();
    for budget in [128, 256] {
        let original = volume.mass_boxes(budget);
        let mut inset = volume.mass_boxes(budget);
        inset.inset_contacts(&mut [], SKIN);
        let mut fitted = volume.mass_boxes(budget);
        let start = Instant::now();
        volume.fit_contact_boxes(&mut fitted, SKIN);
        let fit_us = start.elapsed().as_micros();
        assert_limits(&original, &inset, &fitted);
        let (before, before_inside) = excess(&inset);
        let (after, after_inside) = excess(&fitted);
        eprintln!("cropped dodecagon budget={budget} samples={} boxes={} excess={before:.6}->{after:.6} m³ interior_loss={:.6} m³ fit_us={fit_us}",volume.size().volume_u64(),fitted.boxes.len(),before_inside-after_inside);
        assert!(after < before * 0.8, "excess {before} -> {after}");
        assert!(before_inside - after_inside < before_inside * 0.03);
        let mut again = volume.mass_boxes(budget);
        volume.fit_contact_boxes(&mut again, SKIN);
        assert_eq!(again.boxes, fitted.boxes);
        let before_mass = volume.body_mass(&original, 1, 1600.0).unwrap();
        let after_mass = volume.body_mass(&fitted, 1, 1600.0).unwrap();
        assert_eq!(before_mass.mass_kg, after_mass.mass_kg);
        assert_eq!(before_mass.center, after_mass.center);
        assert_eq!(before_mass.inertia, after_mass.inertia);
    }
    assert_eq!(volume.delta(), delta);
}

fn assert_bypass(volume: &Volume) {
    let mut expected = volume.mass_boxes(128);
    expected.inset_contacts(&mut [], SKIN);
    let mut actual = volume.mass_boxes(128);
    volume.fit_contact_boxes(&mut actual, SKIN);
    assert_eq!(actual.boxes, expected.boxes);
    assert_eq!(actual.center, expected.center);
    assert_eq!(actual.inertia, expected.inertia);
}

#[test]
fn painted_repair_bypasses_the_original_envelope() {
    let mut volume = cropped();
    volume
        .edit(V::zero(), Brush::Sphere(0.5), Operation::Cut)
        .unwrap();
    volume
        .edit(V::zero(), Brush::Sphere(0.3), Operation::Build(5))
        .unwrap();
    assert!(volume.has_paint());
    assert_bypass(&volume);
}

#[test]
fn unpainted_constructed_distance_also_bypasses_the_original_envelope() {
    let mut volume = cropped();
    let cell = Box3i::new(I::zero(), volume.size())
        .iter_cells_zxy()
        .find(|&p| {
            let point = volume.origin() + float(p) * PITCH;
            point.y > -1.5
                && point.y < HEIGHT * 0.5 - PITCH
                && volume.signed_sample(p).is_some_and(|d| d < 0 && d > -64)
        })
        .unwrap();
    let point = volume.origin() + float(cell) * PITCH;
    let old = volume.solid_count();
    assert!(
        volume
            .edit(point, Brush::Sphere(PITCH * 0.3), Operation::Build(1))
            .unwrap()
            > 0
    );
    assert_eq!(volume.solid_count(), old);
    assert!(!volume.has_paint());
    assert_bypass(&volume);
}

#[test]
fn a_thin_cut_plate_retains_positive_shape_extents() {
    let mut plate = Templates::default()
        .prepare(cube(V::new(1.5, 0.125, 0.75)), PITCH, 2, false)
        .unwrap()
        .0
        .instance(Mode::Cubes);
    plate
        .edit(
            V::new(1.5, 0.0, 0.75),
            Brush::Box(V::new(0.5, 1.0, 0.5)),
            Operation::Cut,
        )
        .unwrap();
    let original = plate.mass_boxes(128);
    let mut inset = plate.mass_boxes(128);
    inset.inset_contacts(&mut [], SKIN);
    let mut fitted = plate.mass_boxes(128);
    plate.fit_contact_boxes(&mut fitted, SKIN);
    assert_limits(&original, &inset, &fitted);
}
