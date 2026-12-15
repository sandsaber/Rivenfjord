//! Geometric edge pairing deliberately ignores material, UV and vertex indices.

use super::{cross, dot, finite, narrow, wide, SourceTriangle, MAX_SOURCE_TRIANGLES};
use crate::math::{vector3::math as v3, Vector3d, Vector3f};
use std::collections::HashMap;

/// What the closure check established about a mesh.
pub(super) struct Topology {
    /// Sign of the enclosed volume. A mirrored import reverses every normal.
    /// Keep corner attributes in input order and apply this factor on
    /// projection.
    pub orientation: f64,
    /// Per face: its shell meets another shell, which can then lie on the far
    /// side of it. Empty for a mesh that is one closed shell.
    pub overlapped: Box<[bool]>,
    /// Per face, whether it belongs to an open part of the mesh. Such a sheet
    /// has no inside of its own: only `thicken` gives it one.
    pub open: Box<[bool]>,
}

pub(super) fn prepare(faces: &mut Vec<SourceTriangle>) -> Result<Topology, &'static str> {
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
    if !finite(extent) {
        return Err("source mesh has invalid or flat bounds");
    }
    let shells = match closed(faces)? {
        Some(shells) => Some(shells),
        None => {
            weld(faces, lo, extent)?;
            faces.retain(has_area);
            match closed(faces)? {
                Some(shells) => Some(shells),
                None if split_t_junctions(faces, extent)? => {
                    faces.retain(has_area);
                    if faces.len() > MAX_SOURCE_TRIANGLES {
                        return Err("source triangle limit exceeded");
                    }
                    closed(faces)?
                }
                None => None,
            }
        }
    };
    let form = match shells {
        Some(shells) => Form::Closed(shells),
        None => match open_faces(faces)? {
            Some(open) => Form::Sheet(open),
            // Faces take edges the same way as the faces they share them with.
            // Give every part of the mesh the winding most of its faces came
            // with, then see what the mesh is.
            None if reorient(faces)? => match closed(faces)? {
                Some(shells) => Form::Closed(shells),
                None => open_faces(faces)?.map_or(Form::Torn, Form::Sheet),
            },
            None => Form::Torn,
        },
    };
    let shells = match form {
        Form::Torn => {
            return Err("source mesh has open, non-manifold or inconsistently wound edges");
        }
        Form::Sheet(open) => {
            return Ok(Topology {
                orientation: 1.0,
                overlapped: Box::from([]),
                open,
            });
        }
        Form::Closed(shells) => shells,
    };
    // A sheet that lies in one plane is thickened. A closed one encloses nothing.
    if extent.x == 0.0 || extent.y == 0.0 || extent.z == 0.0 {
        return Err("source mesh has invalid or flat bounds");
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
    Ok(Topology {
        orientation: volume6.signum(),
        overlapped: meet(faces, shells),
        open: Box::from([]),
    })
}

/// What a mesh is once its edges are paired.
enum Form {
    Closed(Shells),
    Sheet(Box<[bool]>),
    Torn,
}

fn has_area(t: &SourceTriangle) -> bool {
    let [a, b, c] = t.vertices.map(wide);
    let n = cross(c - a, b - a);
    dot(n, n) > 0.0
}

/// Every geometric edge carries as many uses in each direction. That makes
/// the winding number well defined, so shells that touch or overlap are the
/// union of their solids and a shell wound inward is a cavity. A lone closed
/// shell has exactly one use in each direction. Returns the shells of the
/// mesh, or `None` for an open or torn one.
fn closed(faces: &[SourceTriangle]) -> Result<Option<Shells>, &'static str> {
    if faces.len() < 4 || !faces.len().is_multiple_of(2) {
        return Ok(None);
    }
    let edges = edges(faces)?;
    let mut shells = Shells::new(faces.len());
    for group in groups(&edges) {
        let rising = rising(group);
        if rising != group.len() - rising {
            return Ok(None);
        }
        // Only shells that meet along an edge give an edge more than two faces.
        if rising > 1 {
            shells.shared.push(group[0].face);
        }
        for e in &group[1..] {
            shells.join(group[0].face, e.face);
        }
    }
    Ok(Some(shells))
}

/// The uses of one edge at a time: every group holds the uses of one edge.
fn groups(edges: &[Edge]) -> impl Iterator<Item = &[Edge]> {
    let mut rest = edges;
    std::iter::from_fn(move || {
        let first = rest.first()?;
        let end = rest.partition_point(|e| (e.low, e.high) == (first.low, first.high));
        let (group, tail) = rest.split_at(end);
        rest = tail;
        Some(group)
    })
}

fn rising(group: &[Edge]) -> usize {
    group.iter().filter(|e| !e.falling).count()
}

/// Which faces of a mesh without closed shells lie on a sheet. Every edge is
/// then shared by as many faces in each direction, or belongs to one face
/// alone: the boundary of the sheet. An edge that a second face takes in the
/// same direction makes a torn or an inconsistently wound mesh. Returns
/// nothing for such a mesh, and for one that has no boundary after all.
/// `prepare` then has `reorient` turn the faces wound against their
/// neighbours.
fn open_faces(faces: &[SourceTriangle]) -> Result<Option<Box<[bool]>>, &'static str> {
    let edges = edges(faces)?;
    let mut parts = Shells::new(faces.len());
    let mut boundary = vec![false; faces.len()];
    let mut sheet = vec![false; faces.len()];
    for group in groups(&edges) {
        let rising = rising(group);
        if rising == group.len() - rising {
            for e in &group[1..] {
                parts.join(group[0].face, e.face);
            }
        } else if rising.min(group.len() - rising) == 0 {
            if group.len() != 1 {
                return Ok(None);
            }
            boundary[group[0].face as usize] = true;
        } else {
            return Ok(None);
        }
    }
    // A part of the mesh is a sheet where one of its faces reaches the boundary.
    for (face, edge) in boundary.into_iter().enumerate() {
        if edge {
            sheet[parts.root(face as u32) as usize] = true;
        }
    }
    if !sheet.iter().any(|&flag| flag) {
        return Ok(None);
    }
    Ok(Some(
        (0..faces.len() as u32)
            .map(|face| sheet[parts.root(face) as usize])
            .collect(),
    ))
}

/// Turn the faces that are wound against their neighbours, so that every part
/// of the mesh has the winding most of its faces came with: an export turns a
/// few triangles, and the mesh is otherwise sound. Two faces that share an
/// edge have to take it in opposite directions. Returns whether any face was
/// turned. None is, and the mesh is left as it is, for a part that cannot be
/// wound one way, such as a Möbius strip. An edge that three or more faces
/// share tells nothing.
fn reorient(faces: &mut [SourceTriangle]) -> Result<bool, &'static str> {
    let count = faces.len();
    // Per face and corner: the face that shares the edge the corner leaves,
    // and whether both take it the same way.
    let mut across = vec![[None; 3]; count];
    for group in groups(&edges(faces)?) {
        let [a, b] = group else {
            continue;
        };
        let same = a.falling == b.falling;
        across[a.face as usize][a.corner as usize] = Some((b.face, same));
        across[b.face as usize][b.corner as usize] = Some((a.face, same));
    }
    let mut turned = vec![false; count];
    let mut seen = vec![false; count];
    let mut stack = Vec::new();
    let mut any = false;
    for seed in 0..count as u32 {
        if seen[seed as usize] {
            continue;
        }
        seen[seed as usize] = true;
        stack.push(seed);
        let mut part = Vec::new();
        while let Some(face) = stack.pop() {
            part.push(face);
            for (next, same) in across[face as usize].into_iter().flatten() {
                // A neighbour that takes the edge the same way as this face
                // has to be turned the other way round from it.
                let turn = turned[face as usize] != same;
                if seen[next as usize] {
                    if turned[next as usize] != turn {
                        return Ok(false);
                    }
                } else {
                    seen[next as usize] = true;
                    turned[next as usize] = turn;
                    stack.push(next);
                }
            }
        }
        // Most of a part keeps the winding it came with.
        let flipped = part.iter().filter(|&&face| turned[face as usize]).count();
        let invert = flipped * 2 > part.len();
        any |= if invert {
            flipped < part.len()
        } else {
            flipped > 0
        };
        for face in part {
            turned[face as usize] ^= invert;
        }
    }
    for (face, turn) in faces.iter_mut().zip(turned) {
        if turn {
            face.vertices.swap(1, 2);
            face.uv.swap(1, 2);
            if let Some(uv2) = face.uv2.as_mut() {
                uv2.swap(1, 2);
            }
            face.colors.swap(1, 2);
        }
    }
    Ok(any)
}

/// Close every open face into a solid behind its visible side. The back of a
/// face is its reversed copy, each corner moved along the mean of the normals
/// of the open faces around it, and the boundary of a sheet gets a rim. A back
/// or rim corner keeps the attributes of the front corner it moved from. The
/// closed faces of the mesh stay as they are.
pub(super) fn thicken(
    faces: &[SourceTriangle],
    open: &[bool],
    thickness: f64,
) -> Result<Vec<SourceTriangle>, &'static str> {
    #[derive(Clone, Copy)]
    struct Back {
        /// The unit normals of the faces around the vertex, each as long as
        /// the angle the face has at the vertex.
        normal: Vector3d,
        /// The angles they would have had summed to.
        weight: f64,
        /// The least that a face around the vertex agrees with `normal`.
        shallow: f64,
        position: Vector3f,
    }
    let key = |p: Vector3f| [p.x, p.y, p.z].map(|x| (x + 0.0).to_bits());
    let unit = |t: &SourceTriangle| {
        let [a, b, c] = t.vertices.map(wide);
        let n = cross(c - a, b - a);
        n / dot(n, n).sqrt()
    };
    let mut vertices: HashMap<[u32; 3], Back> = HashMap::new();
    for (t, &is_open) in faces.iter().zip(open) {
        if !is_open {
            continue;
        }
        let direction = unit(t);
        let [a, b, c] = t.vertices.map(wide);
        // A face counts for the angle it has at a corner, not for its area: a
        // small face folded against a large one has to count as much.
        for (p, [u, v]) in [
            (a, [b - a, c - a]),
            (b, [c - b, a - b]),
            (c, [a - c, b - c]),
        ] {
            let sine = cross(u, v);
            let angle = dot(sine, sine).sqrt().atan2(dot(u, v));
            let moved = direction * angle;
            let p = narrow(p);
            if let Some(back) = vertices.get_mut(&key(p)) {
                back.normal += moved;
                back.weight += angle;
                continue;
            }
            vertices
                .try_reserve(1)
                .map_err(|_| "cannot allocate sheet vertices")?;
            vertices.insert(
                key(p),
                Back {
                    normal: moved,
                    weight: angle,
                    shallow: f64::INFINITY,
                    position: p,
                },
            );
        }
    }
    for (t, &is_open) in faces.iter().zip(open) {
        if !is_open {
            continue;
        }
        let n = unit(t);
        for p in t.vertices {
            let Some(v) = vertices.get_mut(&key(p)) else {
                continue;
            };
            let length = dot(v.normal, v.normal).sqrt();
            if length <= v.weight * 1e-9 {
                return Err(FOLDED);
            }
            v.shallow = v.shallow.min(dot(v.normal, n) / length);
        }
    }
    for v in vertices.values_mut() {
        // A vertex where the faces leave no side to thicken towards.
        if v.shallow <= 0.0 {
            return Err(FOLDED);
        }
        // At a fold the vertex moves further, so that every face around it
        // keeps the whole thickness and the others gain. The move stops at
        // four thicknesses: past that, at a crease folded nearly back on
        // itself, the solid is thinner than the thickness, and the bake keeps
        // it as it keeps any feature thinner than its pitch.
        let scale = thickness / v.shallow.clamp(0.25, 1.0);
        v.position = narrow(wide(v.position) - v.normal * (scale / dot(v.normal, v.normal).sqrt()));
    }
    let back = |p: Vector3f| vertices[&key(p)].position;
    let face =
        |vertices: [Vector3f; 3], t: &SourceTriangle, [x, y, z]: [usize; 3]| SourceTriangle {
            vertices,
            uv: [t.uv[x], t.uv[y], t.uv[z]],
            uv2: t.uv2.map(|uv| [uv[x], uv[y], uv[z]]),
            colors: [t.colors[x], t.colors[y], t.colors[z]],
            surface: t.surface,
        };
    let mut out = Vec::new();
    let mut rim = vec![false; 3 * faces.len()];
    let mut total = 0usize;
    for group in groups(&edges(faces)?) {
        if group.len() == 1 {
            let e = &group[0];
            rim[e.face as usize * 3 + e.corner as usize] = true;
            total += 2;
        }
    }
    total += faces.len() + open.iter().filter(|&&flag| flag).count();
    if total > MAX_SOURCE_TRIANGLES {
        return Err("source triangle limit exceeded");
    }
    out.try_reserve_exact(total)
        .map_err(|_| "cannot allocate thickened faces")?;
    for (i, (t, &is_open)) in faces.iter().zip(open).enumerate() {
        out.push(t.clone());
        if !is_open {
            continue;
        }
        let [a, b, c] = t.vertices.map(back);
        out.push(face([c, b, a], t, [2, 1, 0]));
        // A boundary edge u -> w of the face meets its back copy in a quad.
        for u in 0..3 {
            if !rim[i * 3 + u] {
                continue;
            }
            let w = (u + 1) % 3;
            let (pu, pw) = (t.vertices[u], t.vertices[w]);
            let (bu, bw) = (back(pu), back(pw));
            out.push(face([pw, pu, bu], t, [w, u, u]));
            out.push(face([pw, bu, bw], t, [w, u, w]));
        }
    }
    Ok(out)
}

/// An edge of one face: its ends as position bits in rising order, the face
/// and the corner the edge leaves, and whether it runs from the second end
/// to the first.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Edge {
    low: [u32; 3],
    high: [u32; 3],
    face: u32,
    corner: u8,
    falling: bool,
}

/// Every edge of every face, sorted so that the uses of one edge follow each
/// other.
fn edges(faces: &[SourceTriangle]) -> Result<Vec<Edge>, &'static str> {
    let mut edges = Vec::new();
    edges
        .try_reserve_exact(faces.len() * 3)
        .map_err(|_| "cannot allocate mesh edge list")?;
    for (i, t) in faces.iter().enumerate() {
        // Canonicalize signed zero before comparing position bits.
        let [a, b, c] = t
            .vertices
            .map(|p| [p.x, p.y, p.z].map(|x| (x + 0.0).to_bits()));
        for (corner, (u, v)) in [(a, b), (b, c), (c, a)].into_iter().enumerate() {
            edges.push(Edge {
                low: u.min(v),
                high: u.max(v),
                face: i as u32,
                corner: corner as u8,
                falling: u > v,
            });
        }
    }
    edges.sort_unstable();
    Ok(edges)
}

/// A leak in an otherwise closed part makes that whole part a sheet, and its
/// inside faces then face each other. Such a mesh cannot be thickened.
const FOLDED: &str = "an open part of the mesh folds onto its own front: close its holes";

/// The most candidates the search for a vertex on an edge examines.
const T_JUNCTION_TESTS: usize = 1 << 24;

/// Per face, the vertices on each of its edges, by distance from the corner
/// the edge leaves.
type Splits = [Vec<(f64, Vector3f)>; 3];

/// Pairing found no shells. A face may still meet its neighbours along an
/// edge that they divided: a vertex in the middle of the face's edge leaves
/// that edge and both halves of it with no use in the other direction,
/// although the surface is closed. A seam or a finer mesh that ends on a
/// coarser triangle leaves such a T-junction. Split every face at the
/// vertices that lie on its edges, so that the edges pair. Returns whether
/// a face was split.
fn split_t_junctions(
    faces: &mut Vec<SourceTriangle>,
    extent: Vector3f,
) -> Result<bool, &'static str> {
    let edges = edges(faces)?;
    // Only an end of an unpaired edge can lie on another one.
    let mut loose: Vec<&Edge> = Vec::new();
    let mut points: Vec<Vector3f> = Vec::new();
    for group in groups(&edges) {
        let rising = rising(group);
        if rising != group.len() - rising {
            for e in group {
                loose.push(e);
                for p in [e.low, e.high] {
                    points.push(Vector3f::new(
                        f32::from_bits(p[0]),
                        f32::from_bits(p[1]),
                        f32::from_bits(p[2]),
                    ));
                }
            }
        }
    }
    points.sort_unstable_by(|a, b| {
        a.x.total_cmp(&b.x)
            .then(a.y.total_cmp(&b.y))
            .then(a.z.total_cmp(&b.z))
    });
    points.dedup();
    // The welding pass leaves no two vertices closer than this.
    let reach = f64::from(extent.x.max(extent.y).max(extent.z)) * (4.0 * f64::from(f32::EPSILON));
    let reach2 = reach * reach;
    let mut splits: HashMap<u32, Splits> = HashMap::new();
    let mut tests = 0usize;
    'search: for e in &loose {
        let end = |p: &[u32; 3]| {
            wide(Vector3f::new(
                f32::from_bits(p[0]),
                f32::from_bits(p[1]),
                f32::from_bits(p[2]),
            ))
        };
        let (low, high) = (end(&e.low), end(&e.high));
        let along = high - low;
        let length2 = dot(along, along);
        // Candidates lie in the slab the edge spans along X, within reach.
        let first = points.partition_point(|p| (p.x as f64) < low.x.min(high.x) - reach);
        let last = points.partition_point(|p| (p.x as f64) <= low.x.max(high.x) + reach);
        for p in &points[first..last] {
            tests += 1;
            if tests > T_JUNCTION_TESTS {
                break 'search;
            }
            let p = wide(*p);
            let offset = p - low;
            let t = dot(offset, along) / length2;
            let aside = cross(along, offset);
            let to_high = p - high;
            if t <= 0.0
                || t >= 1.0
                || dot(aside, aside) > reach2 * length2
                || dot(offset, offset) <= reach2
                || dot(to_high, to_high) <= reach2
            {
                continue;
            }
            // Along the face's own edge, from the corner it leaves.
            let t = if e.falling { 1.0 - t } else { t };
            let narrow = Vector3f::new(p.x as f32, p.y as f32, p.z as f32);
            splits.entry(e.face).or_default()[e.corner as usize].push((t, narrow));
        }
    }
    let extra: usize = splits.values().flat_map(|s| s.iter()).map(Vec::len).sum();
    if extra == 0 {
        return Ok(false);
    }
    let mut out = Vec::new();
    out.try_reserve_exact(faces.len() + extra * 2)
        .map_err(|_| "cannot allocate split faces")?;
    for (i, face) in faces.drain(..).enumerate() {
        match splits.remove(&(i as u32)) {
            Some(mut edges) => {
                for list in &mut edges {
                    list.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
                }
                split_face(face, &edges, &mut out);
            }
            None => out.push(face),
        }
    }
    *faces = out;
    Ok(true)
}

/// Replace `face` by triangles that meet the faces beyond its edges along the
/// whole of each one. A vertex on an edge takes attributes interpolated
/// between the ends, which keeps the mapping of the face.
fn split_face(face: SourceTriangle, edges: &Splits, out: &mut Vec<SourceTriangle>) {
    #[derive(Clone, Copy)]
    struct Corner {
        position: Vector3f,
        uv: [f32; 2],
        uv2: [f32; 2],
        color: [f32; 4],
    }
    let mix = |a: f32, b: f32, t: f64| (f64::from(a) + (f64::from(b) - f64::from(a)) * t) as f32;
    let mean = |a: f32, b: f32, c: f32| ((f64::from(a) + f64::from(b) + f64::from(c)) / 3.0) as f32;
    let between = |a: [f32; 2], b: [f32; 2], t: f64| [mix(a[0], b[0], t), mix(a[1], b[1], t)];
    let corner = |k: usize| Corner {
        position: face.vertices[k],
        uv: face.uv[k],
        uv2: face.uv2.map_or([0.; 2], |uv| uv[k]),
        color: face.colors[k],
    };
    let on_edge = |k: usize, t: f64, position: Vector3f| {
        let next = (k + 1) % 3;
        let (c, d) = (face.colors[k], face.colors[next]);
        Corner {
            position,
            uv: between(face.uv[k], face.uv[next], t),
            uv2: face.uv2.map_or([0.; 2], |uv| between(uv[k], uv[next], t)),
            color: [
                mix(c[0], d[0], t),
                mix(c[1], d[1], t),
                mix(c[2], d[2], t),
                mix(c[3], d[3], t),
            ],
        }
    };
    let emit = |out: &mut Vec<SourceTriangle>, t: [&Corner; 3]| {
        out.push(SourceTriangle {
            vertices: t.map(|c| c.position),
            uv: t.map(|c| c.uv),
            uv2: face.uv2.map(|_| t.map(|c| c.uv2)),
            colors: t.map(|c| c.color),
            surface: face.surface,
        });
    };
    let divided: Vec<usize> = (0..3).filter(|k| !edges[*k].is_empty()).collect();
    match divided[..] {
        // One edge carries the vertices: a fan from the corner across from it.
        [k] => {
            let (next, across) = ((k + 1) % 3, (k + 2) % 3);
            let mut from = corner(k);
            for &(t, position) in &edges[k] {
                let to = on_edge(k, t, position);
                emit(out, [&from, &to, &corner(across)]);
                from = to;
            }
            emit(out, [&from, &corner(next), &corner(across)]);
        }
        // Two or three do: every piece of the outline meets the center.
        _ => {
            let [a, b, c] = face.vertices.map(wide);
            let (uv, colors) = (face.uv, face.colors);
            let center = Corner {
                position: Vector3f::new(
                    ((a.x + b.x + c.x) / 3.0) as f32,
                    ((a.y + b.y + c.y) / 3.0) as f32,
                    ((a.z + b.z + c.z) / 3.0) as f32,
                ),
                uv: [
                    mean(uv[0][0], uv[1][0], uv[2][0]),
                    mean(uv[0][1], uv[1][1], uv[2][1]),
                ],
                uv2: face.uv2.map_or([0.; 2], |second| {
                    [
                        mean(second[0][0], second[1][0], second[2][0]),
                        mean(second[0][1], second[1][1], second[2][1]),
                    ]
                }),
                color: [
                    mean(colors[0][0], colors[1][0], colors[2][0]),
                    mean(colors[0][1], colors[1][1], colors[2][1]),
                    mean(colors[0][2], colors[1][2], colors[2][2]),
                    mean(colors[0][3], colors[1][3], colors[2][3]),
                ],
            };
            let mut outline = Vec::with_capacity(6 + edges.iter().map(Vec::len).sum::<usize>());
            for (k, list) in edges.iter().enumerate() {
                outline.push(corner(k));
                for &(t, position) in list {
                    outline.push(on_edge(k, t, position));
                }
            }
            let count = outline.len();
            for (i, start) in outline.iter().enumerate() {
                emit(out, [start, &outline[(i + 1) % count], &center]);
            }
        }
    }
}

/// A face can only be covered where another shell comes to its far side:
/// a shell whose extent meets its own, or one that meets it along an edge.
/// Returns a flag per face, or nothing for a mesh that is one closed shell.
fn meet(faces: &[SourceTriangle], mut shells: Shells) -> Box<[bool]> {
    if shells.count == 1 && shells.shared.is_empty() {
        return Box::from([]);
    }
    // Indexed by the face that roots a shell; other entries stay empty.
    const EMPTY: (Vector3f, Vector3f) = (
        Vector3f::new(f32::INFINITY, f32::INFINITY, f32::INFINITY),
        Vector3f::new(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY),
    );
    let mut bounds = vec![EMPTY; faces.len()];
    let roots: Vec<usize> = faces
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let root = shells.root(i as u32) as usize;
            let bounds = &mut bounds[root];
            for p in t.vertices {
                bounds.0 = v3::min(bounds.0, p);
                bounds.1 = v3::max(bounds.1, p);
            }
            root
        })
        .collect();
    // The extent of every shell and the face that roots it, by rising X.
    let mut boxes: Vec<(Vector3f, Vector3f, usize)> = (0..faces.len())
        .filter(|&i| bounds[i].1.x.is_finite())
        .map(|i| (bounds[i].0, bounds[i].1, i))
        .collect();
    boxes.sort_unstable_by(|a, b| a.0.x.total_cmp(&b.0.x));
    let mut met = vec![false; faces.len()];
    let matched = if boxes.len() <= SWEPT_SHELLS {
        sweep(&boxes, &mut met);
        true
    } else {
        grid(&boxes, &mut met)
    };
    // A budget that ran out says nothing about which shells meet: they all might.
    if !matched {
        met.fill(true);
    }
    for face in std::mem::take(&mut shells.shared) {
        met[shells.root(face) as usize] = true;
    }
    roots.into_iter().map(|root| met[root]).collect()
}

/// Up to this many shells are matched by pairs.
const SWEPT_SHELLS: usize = 64;
/// Pair tests the grid may make before every shell counts as meeting another.
const PAIR_BUDGET: usize = 1 << 22;
/// Cells a shell may cover before the grid holds it as large, to be matched
/// against every shell by pairs.
const LARGE_SHELL_CELLS: u64 = 64;

fn meets(a: (Vector3f, Vector3f), b: (Vector3f, Vector3f)) -> bool {
    (0..3).all(|axis| b.0[axis] <= a.1[axis] && a.0[axis] <= b.1[axis])
}

/// Every pair of shells whose extents meet, by a sweep along X.
fn sweep(boxes: &[(Vector3f, Vector3f, usize)], met: &mut [bool]) {
    for (n, &(alo, ahi, a)) in boxes.iter().enumerate() {
        for &(blo, bhi, b) in &boxes[n + 1..] {
            // Later shells start further along X.
            if blo.x > ahi.x {
                break;
            }
            if meets((alo, ahi), (blo, bhi)) {
                met[a] = true;
                met[b] = true;
            }
        }
    }
}

/// Every pair of shells whose extents meet, through cells as wide as the
/// median shell. Returns false when the pairs to test passed the budget.
fn grid(boxes: &[(Vector3f, Vector3f, usize)], met: &mut [bool]) -> bool {
    let mut widths: Vec<f32> = boxes
        .iter()
        .map(|&(lo, hi, _)| {
            let extent = hi - lo;
            extent.x.max(extent.y).max(extent.z)
        })
        .collect();
    widths.sort_unstable_by(f32::total_cmp);
    let Some(&cell) = widths.get(widths.len() / 2) else {
        return true;
    };
    let base = boxes
        .iter()
        .fold(Vector3f::splat(f32::INFINITY), |low, &(lo, _, _)| {
            v3::min(low, lo)
        });
    if cell <= 0.0 || cell.is_nan() || !finite(base) {
        return false;
    }
    // The first and the last cell each axis of a shell reaches.
    let cells = |lo: Vector3f, hi: Vector3f| -> Option<([i64; 3], [i64; 3])> {
        let mut first = [0i64; 3];
        let mut last = [0i64; 3];
        let mut count = 1u64;
        for axis in 0..3 {
            let span =
                |value: f32| ((f64::from(value) - f64::from(base[axis])) / f64::from(cell)) as i64;
            first[axis] = span(lo[axis]).max(0);
            // Shells that only touch still meet. An extent that ends on the
            // line between two cells reaches into both.
            last[axis] = span(hi[axis]).max(first[axis]);
            count = count.saturating_mul((last[axis] - first[axis] + 1) as u64);
        }
        (count <= LARGE_SHELL_CELLS).then_some((first, last))
    };
    let key = |x: i64, y: i64, z: i64| {
        (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ (y as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
            ^ (z as u64).wrapping_mul(0x1656_67B1_9E37_79F9)
    };
    let mut index: HashMap<u64, Vec<u32>> = HashMap::new();
    let mut large = Vec::new();
    let extents: Vec<Option<([i64; 3], [i64; 3])>> =
        boxes.iter().map(|&(lo, hi, _)| cells(lo, hi)).collect();
    for (shell, extent) in extents.iter().enumerate() {
        let Some((first, last)) = extent else {
            large.push(shell);
            continue;
        };
        for x in first[0]..=last[0] {
            for y in first[1]..=last[1] {
                for z in first[2]..=last[2] {
                    index.entry(key(x, y, z)).or_default().push(shell as u32);
                }
            }
        }
    }
    // A shell shares a cell with a shell of another size more than once.
    let mut seen = vec![usize::MAX; boxes.len()];
    let mut tests = 0usize;
    let mut pair = |a: usize, b: usize, met: &mut [bool], seen: &mut [usize]| -> bool {
        if seen[b] != a {
            seen[b] = a;
            tests += 1;
            if tests > PAIR_BUDGET {
                return false;
            }
            if meets((boxes[a].0, boxes[a].1), (boxes[b].0, boxes[b].1)) {
                met[boxes[a].2] = true;
                met[boxes[b].2] = true;
            }
        }
        true
    };
    for (shell, extent) in extents.iter().enumerate() {
        let Some((first, last)) = extent else {
            continue;
        };
        for x in first[0]..=last[0] {
            for y in first[1]..=last[1] {
                for z in first[2]..=last[2] {
                    if let Some(others) = index.get(&key(x, y, z)) {
                        for &other in others {
                            if other as usize != shell
                                && !pair(shell, other as usize, met, &mut seen)
                            {
                                return false;
                            }
                        }
                    }
                }
            }
        }
    }
    // A large shell reaches into too many cells to look up. Two of them
    // are compared when the first of the pair comes up.
    let mut is_large = vec![false; boxes.len()];
    for &shell in &large {
        is_large[shell] = true;
    }
    for a in large {
        for (b, &(b_lo, b_hi, b_root)) in boxes.iter().enumerate() {
            if b == a || (is_large[b] && b < a) {
                continue;
            }
            tests += 1;
            if tests > PAIR_BUDGET {
                return false;
            }
            if meets((boxes[a].0, boxes[a].1), (b_lo, b_hi)) {
                met[boxes[a].2] = true;
                met[b_root] = true;
            }
        }
    }
    true
}

/// Faces joined by a shared edge. Each set is one shell of the mesh.
struct Shells {
    parent: Vec<u32>,
    size: Vec<u32>,
    count: usize,
    /// A face of each edge that more than two faces share.
    shared: Vec<u32>,
}

impl Shells {
    fn new(count: usize) -> Self {
        Self {
            parent: (0..count as u32).collect(),
            size: vec![1; count],
            count,
            shared: Vec::new(),
        }
    }

    fn root(&mut self, mut i: u32) -> u32 {
        while self.parent[i as usize] != i {
            let up = self.parent[i as usize];
            self.parent[i as usize] = self.parent[up as usize];
            i = self.parent[i as usize];
        }
        i
    }

    fn join(&mut self, a: u32, b: u32) {
        let (a, b) = (self.root(a), self.root(b));
        if a == b {
            return;
        }
        if self.size[a as usize] < self.size[b as usize] {
            self.parent[a as usize] = b;
            self.size[b as usize] += self.size[a as usize];
        } else {
            self.parent[b as usize] = a;
            self.size[a as usize] += self.size[b as usize];
        }
        self.count -= 1;
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    /// One shell of one triangle for every box `(low, low + size)`.
    fn shells(boxes: &[(Vector3f, Vector3f)]) -> (Vec<SourceTriangle>, Shells) {
        let faces = boxes
            .iter()
            .map(|&(lo, size)| SourceTriangle {
                vertices: [
                    lo,
                    lo + Vector3f::new(size.x, 0., 0.),
                    lo + Vector3f::new(0., size.y, size.z),
                ],
                uv: [[0.; 2]; 3],
                uv2: None,
                colors: [[1.; 4]; 3],
                surface: 0,
            })
            .collect();
        (faces, Shells::new(boxes.len()))
    }

    fn met(boxes: &[(Vector3f, Vector3f)]) -> Vec<bool> {
        let (faces, shells) = shells(boxes);
        meet(&faces, shells).into_vec()
    }

    #[test]
    fn many_shells_are_matched_like_few() {
        // A wall of tiles that touch, and tiles that stand apart.
        let mut tiles = Vec::new();
        for y in 0..100 {
            for x in 0..100 {
                tiles.push((Vector3f::new(x as f32, y as f32, 0.), Vector3f::splat(1.)));
            }
        }
        let apart: Vec<_> = (0..100)
            .map(|i| (Vector3f::new(3. * i as f32, -50., 0.), Vector3f::splat(1.)))
            .collect();
        let mut mixed = tiles.clone();
        mixed.extend(&apart);
        assert!(met(&tiles).iter().all(|&flag| flag));
        assert!(met(&apart).iter().all(|&flag| !flag));
        let flags = met(&mixed);
        assert!(flags[..10_000].iter().all(|&flag| flag));
        assert!(flags[10_000..].iter().all(|&flag| !flag));
        // Fewer shells take the sweep, and give the same answer.
        let few: Vec<_> = tiles[..9]
            .iter()
            .copied()
            .chain(apart[..9].iter().copied())
            .collect();
        assert_eq!(met(&few), [vec![true; 9], vec![false; 9]].concat());
    }

    #[test]
    fn a_large_shell_meets_what_lies_in_its_extent() {
        let mut boxes = vec![(Vector3f::splat(-1.), Vector3f::new(6000., 2., 1.))];
        for i in 0..2000 {
            boxes.push((Vector3f::new(3. * i as f32, 0., 0.), Vector3f::splat(1.)));
        }
        assert!(met(&boxes).iter().all(|&flag| flag));
    }

    #[test]
    fn a_budget_that_runs_out_counts_every_shell_as_meeting() {
        // 5000 shells in one place: 12 million pairs, three times the budget.
        let same = vec![(Vector3f::zero(), Vector3f::splat(1.)); 5000];
        assert!(met(&same).iter().all(|&flag| flag));
    }
}
