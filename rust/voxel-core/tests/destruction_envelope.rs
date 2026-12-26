//! Geometric envelope fixtures, independent of the rigid-body solver.
//! Every negative sample owns a pitch-sized cube. Positive halo is air.
#[path = "destruction/fixture.rs"]
mod fixture;

use voxel_core::destruction::{
    damage::MaterialMass,
    debris::MassBoxes,
    service::Templates,
    support::SupportConfig,
    volume::{Brush, Mode, Operation, Volume},
};
use voxel_core::math::{
    conv::{round_to_int, vec3i_to_vec3f as float},
    vector3::math as v,
    Box3i, Vector3f as V, Vector3i as I,
};

const PITCH: f32 = 0.25;
const SKIN: f32 = 0.08;
const BUDGETS: [usize; 6] = [1, 4, 8, 32, 128, 256];
const SUBDIVISIONS: usize = 4;
const EPS: f32 = 1e-5;
type Bounds = (V, V);

fn occupied(volume: &Volume, p: I) -> bool {
    volume.signed_sample(p).is_some_and(|d| d < 0)
}

fn cells(volume: &Volume) -> Vec<I> {
    Box3i::new(I::zero(), volume.size())
        .iter_cells_zxy()
        .filter(|&p| occupied(volume, p))
        .collect()
}

fn sample(volume: &Volume, p: I) -> V {
    volume.origin() + float(p) * PITCH
}

fn cube(extent: V) -> Volume {
    Templates::default()
        .prepare(fixture::cube(extent), PITCH, 3, false)
        .unwrap()
        .0
        .instance(Mode::Cubes)
}

fn detach(mut volume: Volume) -> Volume {
    let count = volume.solid_count();
    let mut pieces = volume
        .detach(
            &[],
            SupportConfig {
                faces: 0,
                min_samples: 1,
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(pieces.len(), 1);
    assert_eq!(volume.solid_count(), 0);
    assert_eq!(pieces[0].solid_count(), count);
    pieces.remove(0)
}

fn contains(boxes: &[Bounds], point: V) -> bool {
    boxes
        .iter()
        .any(|(lo, hi)| (0..3).all(|a| point[a] >= lo[a] - EPS && point[a] <= hi[a] + EPS))
}

fn intersection(a: Bounds, b: Bounds) -> f64 {
    (0..3)
        .map(|axis| f64::from((a.1[axis].min(b.1[axis]) - a.0[axis].max(b.0[axis])).max(0.0)))
        .product()
}

fn bounds(boxes: &[Bounds]) -> Bounds {
    boxes
        .iter()
        .copied()
        .reduce(|a, b| (v::min(a.0, b.0), v::max(a.1, b.1)))
        .unwrap()
}

/// The greedy boxes have disjoint interiors, so their intersection volumes
/// with voxel cells sum exactly even after the global contact inset.
fn box_volume_error(volume: &Volume, boxes: &[Bounds]) -> (f64, f64) {
    let mut total = 0.0;
    for (i, &a) in boxes.iter().enumerate() {
        total += intersection(a, a);
        assert!(boxes[..i].iter().all(|&b| intersection(a, b) < 1e-9));
    }
    let mut overlap = 0.0;
    let half = V::splat(PITCH * 0.5);
    for p in cells(volume) {
        let c = sample(volume, p);
        for &b in boxes {
            overlap += intersection((c - half, c + half), b);
        }
    }
    let occupied_volume = volume.solid_count() as f64 * f64::from(PITCH).powi(3);
    (
        (total - overlap).max(0.0),
        (occupied_volume - overlap).max(0.0),
    )
}

/// Approximate exposed voxel-face area lacking a correctly oriented contact
/// within 8 cm. Each face has 4x4 equal-area probes. A probe requires solid
/// on the inward side and air on the outward side of its normal segment.
/// Buried faces and faces with lost support both contribute to missing area.
fn contact_area_error(volume: &Volume, covers: impl Fn(V) -> bool) -> (f64, f64) {
    let mut probes = 0;
    let mut missing = 0;
    for p in cells(volume) {
        for axis in 0..3 {
            for sign in [-1, 1] {
                let mut step = I::zero();
                step[axis] = sign;
                if occupied(volume, p + step) {
                    continue;
                }
                let normal = float(step);
                let face = sample(volume, p) + normal * (PITCH * 0.5);
                for i in 0..SUBDIVISIONS {
                    for j in 0..SUBDIVISIONS {
                        let offset =
                            |n: usize| PITCH * ((n as f32 + 0.5) / SUBDIVISIONS as f32 - 0.5);
                        let mut q = face;
                        q[(axis + 1) % 3] += offset(i);
                        q[(axis + 2) % 3] += offset(j);
                        probes += 1;
                        if !covers(q - normal * (SKIN + EPS)) || covers(q + normal * (SKIN + EPS)) {
                            missing += 1;
                        }
                    }
                }
            }
        }
    }
    let probe_area = f64::from(PITCH / SUBDIVISIONS as f32).powi(2);
    (missing as f64 * probe_area, probes as f64 * probe_area)
}

fn assert_mass(actual: &MaterialMass, expected: &MaterialMass) {
    let tolerance = 2e-5;
    assert!((actual.mass_kg - expected.mass_kg).abs() <= expected.mass_kg * tolerance);
    assert!(v::length(actual.center - expected.center) <= tolerance);
    for axis in 0..3 {
        assert!(
            (actual.inertia[axis] - expected.inertia[axis]).abs()
                <= expected.inertia[axis] * tolerance
        );
    }
}

/// Independent two-pass calculation from occupied cells. The repair stroke
/// builds metal only in air previously cut from the stone source.
fn reference_mass(volume: &Volume, before_repair: Option<&Volume>) -> MaterialMass {
    let mut weighted = [0.0; 3];
    let mut mass = 0.0;
    let mut samples = Vec::new();
    for p in cells(volume) {
        let position = sample(volume, p);
        let metal = before_repair
            .is_some_and(|old| !occupied(old, round_to_int((position - old.origin()) / PITCH)));
        let kg = if metal { 5500.0 } else { 1600.0 } * f64::from(PITCH).powi(3);
        mass += kg;
        for axis in 0..3 {
            weighted[axis] += f64::from(position[axis]) * kg;
        }
        samples.push((position, kg));
    }
    let center = weighted.map(|weight| weight / mass);
    let mut diagonal = [0.0; 3];
    for (position, kg) in samples {
        for axis in 0..3 {
            let distance = f64::from(position[axis]) - center[axis];
            let moment = kg * (distance.powi(2) + f64::from(PITCH).powi(2) / 12.0);
            diagonal[(axis + 1) % 3] += moment;
            diagonal[(axis + 2) % 3] += moment;
        }
    }
    MaterialMass {
        mass_kg: mass as f32,
        center: V::new(center[0] as f32, center[1] as f32, center[2] as f32),
        inertia: V::new(diagonal[0] as f32, diagonal[1] as f32, diagonal[2] as f32),
    }
}

fn inset(props: &mut MassBoxes, hull: &mut [V]) {
    let old = bounds(&props.boxes);
    let old_boxes = props.boxes.clone();
    let old_hull = hull.to_vec();
    let center = props.center;
    let inertia = props.inertia;
    props.inset_contacts(hull, SKIN);
    let new = bounds(&props.boxes);
    for axis in 0..3 {
        assert!((-EPS..=SKIN + EPS).contains(&(new.0[axis] - old.0[axis])));
        assert!((-EPS..=SKIN + EPS).contains(&(old.1[axis] - new.1[axis])));
        assert!(new.1[axis] - new.0[axis] >= 0.65 * (old.1[axis] - old.0[axis]) - EPS);
    }
    for (&(a, b), &(c, d)) in old_boxes.iter().zip(&props.boxes) {
        assert!((0..3).all(|axis| (a[axis] - c[axis]).abs() <= SKIN + EPS
            && (b[axis] - d[axis]).abs() <= SKIN + EPS));
    }
    for (&a, &b) in old_hull.iter().zip(hull.iter()) {
        assert!((0..3).all(|axis| (a[axis] - b[axis]).abs() <= SKIN + EPS));
    }
    assert_eq!(props.center, center);
    assert_eq!(props.inertia, inertia);
}

/// Report all budgets, including deliberately under-resolved controls. Exact
/// decomposition at the full budget must preserve all occupied cell volume
/// and provide contact on every exposed voxel face before inset.
fn measure_compound(
    name: &str,
    volume: &Volume,
    expected: &MaterialMass,
    check: impl Fn(usize, bool, &MassBoxes),
) {
    let state = volume.delta();
    let occupied_volume = volume.solid_count() as f64 * f64::from(PITCH).powi(3);
    for budget in BUDGETS {
        let mut props = volume.mass_boxes(budget);
        assert!((1..=budget).contains(&props.boxes.len()));
        for skin in [false, true] {
            if skin {
                inset(&mut props, &mut []);
            }
            let (excess, missing) = box_volume_error(volume, &props.boxes);
            let (missing_area, area) = contact_area_error(volume, |p| contains(&props.boxes, p));
            eprintln!("{name} budget={budget} skin={skin} shapes={} occupied={occupied_volume:.4}m³ excess={excess:.4}m³ missing={missing:.4}m³ contact_missing={missing_area:.4}/{area:.4}m²", props.boxes.len());
            assert_mass(&volume.body_mass(&props, 1, 1600.).unwrap(), expected);
            if !skin {
                assert!(
                    missing < 1e-8,
                    "{name} dropped occupied volume at budget {budget}"
                );
                if budget == 256 {
                    assert!(excess < 1e-8 && missing_area == 0.0);
                }
            }
            check(budget, skin, &props);
        }
    }
    assert_eq!(volume.delta(), state);
}

/// Central doorway rectangle, independently defined by the cut. Split it
/// at the projected box boundaries and add the area of each clear patch.
fn doorway_area(boxes: &[Bounds]) -> f64 {
    let breakpoints = |axis, min, max| {
        let mut edges = vec![min, max];
        for &(lo, hi) in boxes {
            edges.extend([lo[axis].clamp(min, max), hi[axis].clamp(min, max)]);
        }
        edges.sort_by(f32::total_cmp);
        edges.dedup();
        edges
    };
    let mut clear = 0.0;
    let xs = breakpoints(0, -0.5, 0.5);
    let ys = breakpoints(1, -1.25, 0.25);
    for x in xs.windows(2) {
        for y in ys.windows(2) {
            let p = V::new((x[0] + x[1]) * 0.5, (y[0] + y[1]) * 0.5, 0.0);
            if !boxes
                .iter()
                .any(|&(lo, hi)| p.x >= lo.x && p.x < hi.x && p.y >= lo.y && p.y < hi.y)
            {
                clear += f64::from(x[1] - x[0]) * f64::from(y[1] - y[0]);
            }
        }
    }
    clear
}

#[test]
fn doorway_opening_and_contact_area_at_each_budget() {
    // Closed authored mesh: five rectangular cells, sharing edges everywhere.
    // Omit faces to neighbouring solid cells so there are no internal shells.
    let solid = |x, y| (0..3).contains(&x) && (0..2).contains(&y) && (x != 1 || y != 0);
    let xs = [-1.5, -0.5, 0.5, 1.5];
    let ys = [-1.25, 0.25, 1.25];
    let mut faces = Vec::new();
    for x in 0..3i32 {
        for y in 0..2i32 {
            if !solid(x, y) {
                continue;
            }
            let (lo, hi) = (
                V::new(xs[x as usize], ys[y as usize], -0.5),
                V::new(xs[x as usize + 1], ys[y as usize + 1], 0.5),
            );
            for mut face in fixture::cube((hi - lo) * 0.5) {
                let shared = match face.surface {
                    0 => solid(x + 1, y),
                    1 => solid(x - 1, y),
                    2 => solid(x, y + 1),
                    3 => solid(x, y - 1),
                    _ => false,
                };
                if !shared {
                    face.vertices = face.vertices.map(|p| p + (lo + hi) * 0.5);
                    faces.push(face);
                }
            }
        }
    }
    let arch = detach(
        Templates::default()
            .prepare(faces, PITCH, 3, false)
            .unwrap()
            .0
            .instance(Mode::Cubes),
    );
    assert!(arch.matches_source());
    assert!(arch.intact_convex_hull().is_none());
    let expected = reference_mass(&arch, None);
    measure_compound("doorway", &arch, &expected, |budget, skin, props| {
        let area = doorway_area(&props.boxes);
        eprintln!("doorway budget={budget} skin={skin} clear_opening={area:.4}m² (original=1.5m²)");
        if budget == 1 {
            assert!(
                area < 0.15,
                "one-box control unexpectedly preserved the opening"
            );
            assert!(contains(&props.boxes, V::new(0.0, -0.5, 0.0)));
        } else {
            assert!(area >= if skin { 1.2 } else { 1.5 });
            assert!(!contains(&props.boxes, V::new(0.0, -0.5, 0.0)));
        }
        if !skin {
            assert!(arch.impact_hull(props).is_empty());
        }
    });
}

#[test]
fn thin_cut_support_retains_contact_thickness() {
    let mut plate = cube(V::new(1.5, 0.125, 0.75));
    plate
        .edit(
            V::new(1.5, 0.0, 0.75),
            Brush::Box(V::new(0.5, 1.0, 0.5)),
            Operation::Cut,
        )
        .unwrap();
    let plate = detach(plate);
    assert!(plate.intact_convex_hull().is_none());
    assert_eq!(
        bounds(&plate.mass_boxes(256).boxes).1.y - bounds(&plate.mass_boxes(256).boxes).0.y,
        PITCH
    );
    let expected = reference_mass(&plate, None);
    measure_compound("thin", &plate, &expected, |_, skin, props| {
        let thickness = bounds(&props.boxes).1.y - bounds(&props.boxes).0.y;
        assert!((thickness - PITCH * if skin { 0.65 } else { 1.0 }).abs() < EPS);
        if !skin {
            assert!(plate.impact_hull(props).is_empty());
        }
    });
}

#[test]
fn angled_cut_and_metal_repair_keep_mass_independent_of_contact_geometry() {
    let mut footing = cube(V::new(1.5, 1.0, 1.0));
    footing
        .edit(
            V::new(-1.5, 0.7, -0.8),
            Brush::Capsule {
                end: V::new(0.8, 0.85, 0.9),
                radius: 0.55,
            },
            Operation::Cut,
        )
        .unwrap();
    footing
        .edit(V::new(1.35, -0.3, 0.1), Brush::Sphere(0.8), Operation::Cut)
        .unwrap();
    let before_repair = footing.clone();
    footing
        .edit(
            V::new(0.7, -0.3, 0.1),
            Brush::Sphere(0.4),
            Operation::Build(5),
        )
        .unwrap();
    assert!(footing.has_paint() && footing.solid_count() > before_repair.solid_count());
    let expected = reference_mass(&footing, Some(&before_repair));
    let footing = detach(footing);
    assert!(footing.intact_convex_hull().is_none());
    measure_compound("cut footing", &footing, &expected, |budget, skin, props| {
        if !skin && budget == 1 {
            assert!(box_volume_error(&footing, &props.boxes).0 > 0.5);
        }
    });
    let restored = footing.fork_delta(&footing.delta()).unwrap();
    assert_mass(
        &restored.material_mass_properties(1, 1600.).unwrap(),
        &expected,
    );
}

/// The eight triangles of a triangular prism, with a steep oblique face.
fn prism() -> Volume {
    use fixture::{face, X, Y, Z};
    let (a, b, c) = (V::zero(), X * 2.0, X * 2.0 + Y * 1.5);
    let (d, e, f) = (a + Z, b + Z, c + Z);
    let faces = [
        [a, d, e],
        [a, e, b],
        [b, e, f],
        [b, f, c],
        [a, c, f],
        [a, f, d],
        [a, b, c],
        [d, f, e],
    ]
    .into_iter()
    .map(|vertices| face(vertices, [[0.; 2]; 3], 0))
    .collect();
    Templates::default()
        .prepare(faces, PITCH, 3, false)
        .unwrap()
        .0
        .instance(Mode::Cubes)
}

/// Recover the supporting planes directly from the six source hull points.
/// No production hull or SDF query enters the geometric measurement.
fn hull_planes(points: &[V]) -> Vec<(V, V)> {
    let mut planes = Vec::new();
    for (i, &a) in points.iter().enumerate() {
        for (j, &b) in points.iter().enumerate().skip(i + 1) {
            for &c in &points[j + 1..] {
                let normal = v::cross(b - a, c - a);
                if v::length(normal) < EPS {
                    continue;
                }
                let n = v::normalized(normal);
                if points.iter().all(|&p| v::dot(p - a, n) <= EPS) {
                    planes.push((a, n));
                } else if points.iter().all(|&p| v::dot(p - a, n) >= -EPS) {
                    planes.push((a, -n));
                }
            }
        }
    }
    assert!(planes.len() >= 5);
    planes
}

/// Rasterize the hull at 4x4x4 points per voxel cell to estimate overlap with
/// the occupied cell union. The guard cells catch extension into air.
fn sampled_volume_error(volume: &Volume, covers: impl Fn(V) -> bool) -> (f64, f64) {
    let step = PITCH / SUBDIVISIONS as f32;
    let offset = |n: usize| (n as f32 + 0.5) * step - PITCH * 0.5;
    let mut excess = 0;
    let mut missing = 0;
    for p in Box3i::new(I::zero(), volume.size()).iter_cells_zxy() {
        let solid = occupied(volume, p);
        let center = sample(volume, p);
        for x in 0..SUBDIVISIONS {
            for y in 0..SUBDIVISIONS {
                for z in 0..SUBDIVISIONS {
                    let hit = covers(center + V::new(offset(x), offset(y), offset(z)));
                    excess += usize::from(hit && !solid);
                    missing += usize::from(!hit && solid);
                }
            }
        }
    }
    let subcell_volume = f64::from(step).powi(3);
    (
        excess as f64 * subcell_volume,
        missing as f64 * subcell_volume,
    )
}

#[test]
fn intact_convex_prism_uses_authored_hull_at_every_box_budget() {
    let prism = detach(prism());
    let hull = prism.intact_convex_hull().unwrap();
    assert_eq!(hull.len(), 6);
    let restored = prism.fork_delta(&prism.delta()).unwrap();
    assert_eq!(restored.intact_convex_hull().unwrap(), hull);
    // The slope cuts through cells, so the samples hold more than the wedge
    // does. The body weighs what the wedge does.
    let mut expected = reference_mass(&prism, None);
    let extent =
        hull.iter().copied().reduce(v::max).unwrap() - hull.iter().copied().reduce(v::min).unwrap();
    let wedge = extent.x * extent.y * extent.z * 0.5;
    let sampled = prism.solid_count() as f32 * PITCH.powi(3);
    assert!(wedge < sampled, "wedge {wedge}, samples {sampled}");
    expected.mass_kg *= wedge / sampled;
    expected.inertia = expected.inertia * (wedge / sampled);
    measure_compound("prism boxes", &prism, &expected, |_, _, _| {});
    let mut coarse = prism.mass_boxes(1);
    let coarse_excess = box_volume_error(&prism, &coarse.boxes).0;
    let coarse_missing_area = contact_area_error(&prism, |p| contains(&coarse.boxes, p)).0;
    inset(&mut coarse, &mut []);
    let coarse_inset_missing_area = contact_area_error(&prism, |p| contains(&coarse.boxes, p)).0;
    for budget in BUDGETS {
        let mut props = prism.mass_boxes(budget);
        let mut points = prism.intact_convex_hull().unwrap();
        assert_eq!(points, hull);
        for skin in [false, true] {
            if skin {
                inset(&mut props, &mut points);
            }
            let planes = hull_planes(&points);
            let covers = |p: V| planes.iter().all(|&(a, n)| v::dot(p - a, n) <= EPS);
            let (excess, missing) = sampled_volume_error(&prism, covers);
            let (missing_area, area) = contact_area_error(&prism, covers);
            eprintln!("prism hull budget={budget} skin={skin} shapes=1 excess={excess:.4}m³ missing={missing:.4}m³ contact_missing={missing_area:.4}/{area:.4}m²");
            assert_mass(&prism.body_mass(&props, 1, 1600.).unwrap(), &expected);
            assert!(excess < coarse_excess * 0.25);
            // The authored surface must improve the contact coverage of a
            // one-shape body, even though its slope differs from voxel stairs.
            assert!(
                missing_area
                    < if skin {
                        coarse_inset_missing_area
                    } else {
                        coarse_missing_area
                    }
            );
            let extent = points.iter().copied().reduce(v::max).unwrap()
                - points.iter().copied().reduce(v::min).unwrap();
            let analytic = f64::from(extent.x * extent.y * extent.z) * 0.5;
            let sampled = prism.solid_count() as f64 * f64::from(PITCH).powi(3) + excess - missing;
            assert!(
                (sampled - analytic).abs() < 0.05,
                "sampled {sampled}, analytic {analytic}"
            );
        }
    }
}
