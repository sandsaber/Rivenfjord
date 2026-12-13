//! Geometric edge pairing deliberately ignores material, UV and vertex indices.

use super::{cross, dot, finite, wide, SourceTriangle, MAX_SOURCE_TRIANGLES};
use crate::math::{vector3::math as v3, Vector3f};
use std::collections::HashMap;

pub(super) fn prepare(faces: &mut Vec<SourceTriangle>) -> Result<f64, &'static str> {
    if faces.len() > MAX_SOURCE_TRIANGLES {
        return Err("source triangle limit exceeded");
    }
    let mut second_uv = HashMap::new();
    for face in faces.iter() {
        if *second_uv.entry(face.surface).or_insert(face.uv2.is_some()) != face.uv2.is_some() {
            return Err("inconsistent secondary UV attributes within a surface");
        }
        if !face.vertices.into_iter().all(finite)
            || !face.uv.iter().flatten().all(|v| v.is_finite())
            || !face.uv2.iter().flatten().flatten().all(|v| v.is_finite())
            || !face.colors.iter().flatten().all(|v| v.is_finite())
        {
            return Err("non-finite source mesh attribute");
        }
    }
    faces.retain(has_area);
    if faces.is_empty() {
        return Err("source mesh has no non-degenerate triangles");
    }
    let mut lo = faces[0].vertices[0];
    let mut hi = lo;
    for v in faces.iter().flat_map(|t| t.vertices) {
        lo = v3::min(lo, v);
        hi = v3::max(hi, v);
    }
    let extent = hi - lo;
    if !finite(extent) || extent.x == 0.0 || extent.y == 0.0 || extent.z == 0.0 {
        return Err("source mesh has invalid or flat bounds");
    }
    if !closed(faces)? {
        weld(faces, lo, extent)?;
        faces.retain(has_area);
        if !closed(faces)? {
            return Err("source mesh has open, non-manifold or inconsistently wound edges");
        }
    }
    // A mirrored import reverses every normal. Keep corner attributes in
    // input order and apply this single orientation factor on projection.
    let origin = wide(lo);
    let volume6: f64 = faces
        .iter()
        .map(|t| {
            let [a, b, c] = t.vertices.map(|v| wide(v) - origin);
            dot(a, cross(c, b))
        })
        .sum();
    if volume6 == 0.0 {
        return Err("source mesh encloses no signed volume");
    }
    Ok(volume6.signum())
}

fn has_area(t: &SourceTriangle) -> bool {
    let [a, b, c] = t.vertices.map(wide);
    let n = cross(c - a, b - a);
    dot(n, n) > 0.0
}

fn closed(faces: &[SourceTriangle]) -> Result<bool, &'static str> {
    if faces.len() < 4 || !faces.len().is_multiple_of(2) {
        return Ok(false);
    }
    let mut edges = Vec::new();
    edges
        .try_reserve_exact(faces.len() * 3)
        .map_err(|_| "cannot allocate mesh edge list")?;
    for t in faces {
        // Canonicalize signed zero before comparing position bits.
        let [a, b, c] = t
            .vertices
            .map(|p| [p.x, p.y, p.z].map(|x| (x + 0.0).to_bits()));
        for (u, v) in [(a, b), (b, c), (c, a)] {
            edges.push((u.min(v), u.max(v), u > v));
        }
    }
    edges.sort_unstable();
    Ok(edges.chunks_exact(2).all(|pair| {
        let [(a, b, forward), (c, d, reverse)] = [pair[0], pair[1]];
        a == c && b == d && !forward && reverse
    }))
}

/// Retry only after exact pairing fails. Primitive generators often evaluate
/// both ends of a periodic curve and produce a small gap at TAU. Scaling
/// each axis separately avoids collapsing a thin wall into its opposite side.
fn weld(faces: &mut [SourceTriangle], lo: Vector3f, extent: Vector3f) -> Result<(), &'static str> {
    let tolerance = wide(extent) * (4.0 * f64::from(f32::EPSILON));
    let mut cells = HashMap::<[i32; 3], Vector3f>::new();
    for p in faces.iter_mut().flat_map(|t| &mut t.vertices) {
        let cell = (wide(*p) - wide(lo)) / tolerance;
        let [x, y, z] = [cell.x as i32, cell.y as i32, cell.z as i32];
        if let Some(&v) = cells.get(&[x, y, z]) {
            *p = v;
            continue;
        }
        let mut target = *p;
        'search: for i in x - 1..=x + 1 {
            for j in y - 1..=y + 1 {
                for k in z - 1..=z + 1 {
                    if let Some(&v) = cells.get(&[i, j, k]) {
                        let d = wide(v) - wide(*p);
                        if d.x.abs() <= tolerance.x
                            && d.y.abs() <= tolerance.y
                            && d.z.abs() <= tolerance.z
                        {
                            target = v;
                            break 'search;
                        }
                    }
                }
            }
        }
        cells
            .try_reserve(1)
            .map_err(|_| "cannot allocate mesh seam index")?;
        cells.insert([x, y, z], target);
        *p = target;
    }
    Ok(())
}
