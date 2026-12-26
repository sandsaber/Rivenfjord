//! CPU queries on a closed, clockwise triangle mesh in object-local metres.
//!
//! The same immutable hierarchy serves distance queries, finish projection and
//! partial grid bakes. A column ray counts oriented crossings once for every
//! Y run. The nonzero winding rule preserves nested cavities and is independent
//! of the nearest triangle's normal at concave edges and vertices. Shells that
//! touch or overlap form the union of their solids: inside that union, a face
//! covered by another shell has material on both sides and measures no depth.
//!
//! An open sheet has no inside. It is accepted for what its visible side
//! shows, and `solid_for` closes it into a thin solid behind that side.
//!
//! A bake keeps a feature that is thinner than its pitch: the surface passes
//! through the cell of a sample that holds no material, and none lies a
//! pitch behind that point of it. Such a sample takes material, or the
//! feature would leave no sample at all.

use super::parallel::Helpers;
use crate::math::{Vector3d, Vector3f, Vector3i};
use std::collections::HashMap;
use std::sync::Arc;

mod bvh;
mod topology;

use bvh::{Bvh, Hit};
use topology::Topology;

/// Limits peak construction memory as well as indices in the hierarchy.
pub const MAX_SOURCE_TRIANGLES: usize = 1 << 20;
/// Maximum number of samples in a single tile. Larger objects can bake in tiles.
pub const MAX_GRID_SAMPLES: usize = 1 << 22;
/// How many pitches of its bake an open sheet is thick, behind its visible
/// side. More than one, so that a sample layer lies within it whatever the
/// grid's offset: the layer keeps the drawn side where it is.
pub const SHEET_THICKNESS: f32 = 1.25;

/// A source face. Each corner keeps its own attributes across UV or material seams.
#[derive(Clone, Debug)]
pub struct SourceTriangle {
    pub vertices: [Vector3f; 3],
    pub uv: [[f32; 2]; 3],
    pub uv2: Option<[[f32; 2]; 3]>,
    pub colors: [[f32; 4]; 3],
    pub surface: u16,
}

/// Attributes at the projected position. Distances are in local metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceSample {
    pub distance: f32,
    pub normal: Vector3f,
    pub uv: [f32; 2],
    pub uv2: Option<[f32; 2]>,
    pub color: [f32; 4],
    pub surface: u16,
}

#[derive(Debug)]
pub struct SourceMesh {
    triangles: Vec<SourceTriangle>,
    tree: Bvh,
    orientation: f64,
    /// Points of a verified small, convex, closed original mesh.
    convex_points: Option<Vec<Vector3f>>,
    uniform_color: bool,
    /// More than one shell, or an edge shared by more than two faces.
    covered: bool,
    /// Per face, whether its shell meets another.
    overlapped: Box<[bool]>,
    /// Per face, whether it lies on an open sheet, which has no inside. Its
    /// distances are unsigned until `solid_for` closes it.
    open: Option<Box<[bool]>>,
    /// Separates the two sides of a face in the winding test.
    epsilon: f32,
}

/// One tile, one immutable source. Cache the geometric hit only. Adjacent
/// faces may use different material slots, UV charts and colour seams.
pub(super) struct TileProjector<'a> {
    source: &'a SourceMesh,
    corners: HashMap<[u32; 3], Hit>,
}

const MAX_CORNERS: usize = 1024;

impl<'a> TileProjector<'a> {
    pub(super) fn new(source: &'a SourceMesh) -> Self {
        Self {
            source,
            corners: HashMap::new(),
        }
    }

    pub(super) fn project(
        &mut self,
        points: [Vector3f; 3],
        outward: Vector3f,
        pitch: f32,
    ) -> [SurfaceSample; 3] {
        let source = self.source;
        source.project_with(points, outward, pitch, |p| {
            let key = [p.x.to_bits(), p.y.to_bits(), p.z.to_bits()];
            // Keep scratch space bounded even on heavily split tiles.
            if self.corners.len() == MAX_CORNERS {
                self.corners.clear();
            }
            *self.corners.entry(key).or_insert_with(|| source.locate(p))
        })
    }
}

impl SourceMesh {
    /// Remove zero-area faces and check that every geometric edge has as many
    /// uses in each direction. If exact pairing fails, try welding roundoff at
    /// split seams. This checks closure, not triangle self-intersections.
    /// An open sheet is kept as it is: only the part of a mesh that is closed
    /// has an inside, and `solid_for` gives the rest one.
    pub fn new(mut triangles: Vec<SourceTriangle>) -> Result<Self, &'static str> {
        let Topology {
            orientation,
            overlapped,
            open,
        } = topology::prepare(&mut triangles)?;
        triangles.shrink_to_fit();
        let covered = overlapped.iter().any(|flag| *flag);
        let mut tree = Bvh::new(&triangles)?;
        if covered {
            tree.index_columns(&triangles);
        }
        let first = triangles[0].colors[0];
        let uniform_color = triangles.iter().all(|face| face.colors == [first; 3]);
        let (lo, hi) = tree.bounds();
        let extent = hi - lo;
        // Only a single closed shell with exactly two uses of every edge
        // leaves both topology lists empty.
        let convex_points = if overlapped.is_empty() && open.is_empty() {
            convex_points(&triangles, orientation, extent)
        } else {
            None
        };
        Ok(Self {
            triangles,
            tree,
            orientation,
            convex_points,
            uniform_color,
            covered,
            overlapped,
            open: open.iter().any(|flag| *flag).then_some(open),
            epsilon: (extent.x.max(extent.y).max(extent.z) * (1.0 / 1048576.0))
                .max(f32::MIN_POSITIVE),
        })
    }

    /// Cubic metres the faces enclose. Shells that overlap count twice where
    /// they do, so a mesh with covered faces can answer more than it holds.
    pub fn enclosed_volume(&self) -> f64 {
        let origin = wide(self.triangles[0].vertices[0]);
        let six = self
            .triangles
            .iter()
            .map(|t| {
                let [a, b, c] = t.vertices.map(|p| wide(p) - origin);
                dot(a, cross(c, b))
            })
            .sum::<f64>();
        six * self.orientation / 6.0
    }

    /// Part of the mesh is an open sheet. Its queries answer unsigned
    /// distances: it has no material until `solid_for` gives it a thickness.
    pub fn is_sheet(&self) -> bool {
        self.open.is_some()
    }

    /// The solid that a bake of `pitch` samples. A closed mesh is this one.
    /// An open sheet becomes [`SHEET_THICKNESS`] pitches thick, behind the side
    /// its winding shows, with a rim around its boundary.
    pub fn solid_for(self: &Arc<Self>, pitch: f32) -> Result<Arc<Self>, &'static str> {
        if !self.is_sheet() {
            return Ok(self.clone());
        }
        if !pitch.is_finite() || pitch <= 0.0 {
            return Err("invalid voxel pitch");
        }
        let open = self.open.as_deref().unwrap_or_default();
        let faces = topology::thicken(&self.triangles, open, f64::from(SHEET_THICKNESS * pitch))?;
        let mut solid = Self::new(faces)?;
        if solid.is_sheet() {
            return Err("sheet could not be closed into a solid");
        }
        // The extra material belongs to the bake, not the original mesh.
        solid.convex_points = None;
        Ok(Arc::new(solid))
    }

    pub fn bounds(&self) -> (Vector3f, Vector3f) {
        self.tree.bounds()
    }

    /// The validated mesh, in input order after removing degeneracies.
    pub fn triangles(&self) -> &[SourceTriangle] {
        &self.triangles
    }

    pub(super) fn convex_points(&self) -> Option<&[Vector3f]> {
        self.convex_points.as_deref()
    }

    /// Outward half-spaces of a certified convex original. The certification
    /// already checked every source point against each face. Allow the same
    /// model-scale roundoff when using these planes as collision limits.
    pub(super) fn convex_support_planes(&self) -> Option<Vec<(Vector3d, f64)>> {
        self.convex_points()?;
        Some(
            self.triangles
                .iter()
                .map(|triangle| {
                    let [a, b, c] = triangle.vertices.map(wide);
                    let n = cross(c - a, b - a) * self.orientation;
                    let n = n * (1.0 / dot(n, n).sqrt());
                    (n, dot(a, n) + f64::from(self.epsilon))
                })
                .collect(),
        )
    }

    /// Another shell can lie on the far side of a face, so a sample inside
    /// the union needs a winding test to find the boundary of the union.
    pub fn has_covered_faces(&self) -> bool {
        self.covered
    }

    /// Depth to the boundary of the union, negative in solid material. An
    /// open sheet has none, so every distance to it is unsigned.
    fn distance(&self, point: Vector3f, hit: Hit) -> f32 {
        let d = to_f32(hit.squared.sqrt());
        let (lo, hi) = self.bounds();
        if d == 0.0 || self.open.is_some() || point.y < lo.y || point.y > hi.y {
            return d;
        }
        if self.winding(point) == 0 {
            d
        } else {
            -d
        }
    }

    /// Oriented crossings of a downward ray from `point`. The edges of the
    /// mesh balance, so this is the winding number of the mesh around it.
    fn winding(&self, point: Vector3f) -> i32 {
        let mut winding = 0;
        self.tree.crossings(&self.triangles, point, |cross| {
            if cross.y <= f64::from(point.y) {
                winding += cross.direction;
            }
        });
        winding
    }

    /// The nearest face on the boundary of the union, ties in source order.
    fn locate(&self, point: Vector3f) -> Hit {
        if self.covered && self.winding(point) != 0 {
            self.tree
                .nearest_where(&self.triangles, point, f64::INFINITY, |index, weights| {
                    !self.is_covered(index, weights)
                })
        } else {
            self.tree.nearest(&self.triangles, point, f64::INFINITY)
        }
    }

    /// Whether the material of the union lies on both sides of face `index`
    /// at `weights`, the point of that face closest to a query inside it.
    fn is_covered(&self, index: u32, weights: [f64; 3]) -> bool {
        if !self.overlapped[index as usize] {
            return false;
        }
        let [a, b, c] = self.triangles[index as usize].vertices.map(wide);
        let q = a * weights[0] + b * weights[1] + c * weights[2];
        let n = cross(c - a, b - a);
        let n = n * (self.orientation / dot(n, n).sqrt());
        // Stay clear of the rounding of the stored single-precision positions.
        let reach = f64::from(self.epsilon)
            .max(q.x.abs().max(q.y.abs()).max(q.z.abs()) * (1.0 / 1048576.0));
        self.winding(narrow(q + n * reach)) != 0 && self.winding(narrow(q - n * reach)) != 0
    }

    /// Exact nearest-triangle distance, negative in solid material.
    /// Non-finite query positions are treated as infinitely far outside.
    pub fn signed_distance(&self, point: Vector3f) -> f32 {
        if !finite(point) {
            return f32::MAX;
        }
        self.distance(point, self.locate(point))
    }

    /// Closest point attributes, with ties resolved in source order.
    pub fn sample(&self, point: Vector3f) -> SurfaceSample {
        if !finite(point) {
            return self.triangles[0].attributes([1.0, 0.0, 0.0], self.orientation, f32::MAX);
        }
        let hit = self.locate(point);
        self.triangles[hit.index as usize].attributes(
            hit.weights,
            self.orientation,
            self.distance(point, hit),
        )
    }

    /// Project a remeshed face through one source UV chart. Selecting the
    /// source independently at each corner would interpolate across texture
    /// seams. UVs extend affinely beyond the selected face. Distance here
    /// is to that face's plane.
    pub fn project_face(&self, points: [Vector3f; 3]) -> [SurfaceSample; 3] {
        self.project_oriented(points, Vector3f::zero(), 0.0)
    }

    fn project_oriented(
        &self,
        points: [Vector3f; 3],
        outward: Vector3f,
        pitch: f32,
    ) -> [SurfaceSample; 3] {
        self.project_with(points, outward, pitch, |p| self.locate(p))
    }

    fn project_with(
        &self,
        points: [Vector3f; 3],
        outward: Vector3f,
        pitch: f32,
        mut locate_corner: impl FnMut(Vector3f) -> Hit,
    ) -> [SurfaceSample; 3] {
        if !points.into_iter().all(finite) {
            return points.map(|p| self.sample(p));
        }
        let [a, b, c] = points.map(wide);
        let center = narrow((a + b + c) / 3.0);
        // A remeshed exterior usually lies within one voxel of its source.
        // Use that as a first search radius only. Deep edits still need the
        // nearest chart, and overlapping shells need the full union test.
        let nearest = if pitch > 0.0 && !self.covered {
            let close = self
                .tree
                .nearest(&self.triangles, center, f64::from(pitch).powi(2));
            if close.index == u32::MAX {
                self.locate(center)
            } else {
                close
            }
        } else {
            self.locate(center)
        };
        let mut triangle = &self.triangles[nearest.index as usize];
        // At a box edge the closest source triangle can be perpendicular
        // to the emitted face. Look for its facing neighbour within one cell.
        if pitch > 0.0 {
            let facing = |t: &SourceTriangle| {
                let [a, b, c] = t.vertices.map(wide);
                let n = cross(c - a, b - a);
                dot(n, wide(outward)) * self.orientation > 0.15 * dot(n, n).sqrt()
            };
            if !facing(triangle) {
                let other = self.tree.nearest_where(
                    &self.triangles,
                    center,
                    f64::from(pitch).powi(2),
                    |index, _| facing(&self.triangles[index as usize]),
                );
                if let Some(t) = self.triangles.get(other.index as usize) {
                    triangle = t;
                }
            }
        }
        let [a, b, c] = triangle.vertices.map(wide);
        let n = cross(c - a, b - a);
        let n2 = dot(n, n);
        let normal = n * (self.orientation / n2.sqrt());
        let u = cross(n, c - a) / n2;
        let v = cross(b - a, n) / n2;
        points.map(|point| {
            let p = wide(point) - a;
            let (s, t) = (dot(p, u), dot(p, v));
            let weights = [1.0 - s - t, s, t];
            let uv = blend(triangle.uv, weights);
            let color = if self.uniform_color {
                triangle.colors[0]
            } else {
                // A bevel can join two different UV charts with one continuous
                // color gradient. Sample color at the geometric corner, unless
                // the source explicitly split its colors or materials there.
                let corner = locate_corner(point);
                let adjacent = &self.triangles[corner.index as usize];
                if std::ptr::eq(adjacent, triangle)
                    || (adjacent.surface == triangle.surface && !triangle.color_seam(adjacent))
                {
                    blend(adjacent.colors, corner.weights)
                } else {
                    blend(triangle.colors, bvh::closest(wide(point), [a, b, c]).1)
                }
            };
            SurfaceSample {
                distance: to_f32(dot(p, normal)),
                normal: narrow(normal),
                uv,
                uv2: triangle.uv2.map(|values| blend(values, weights)),
                color,
                surface: triangle.surface,
            }
        })
    }

    /// Sample a regular tile starting at `origin`, in ZXY order (Y fastest).
    /// Values encode signed distances in cells with eight fractional bits.
    /// Negative samples remain negative even within half a quantization step.
    pub fn sample_grid(
        &self,
        origin: Vector3f,
        pitch: f32,
        size: Vector3i,
    ) -> Result<Vec<i16>, &'static str> {
        self.grid_with_distances(origin, pitch, size, None)
    }

    /// Keep the CPU winding test for every GPU sample. Compare magnitudes
    /// on a deterministic subset and at ambiguous surface crossings.
    pub(super) fn grid_with_distances(
        &self,
        origin: Vector3f,
        pitch: f32,
        size: Vector3i,
        device: Option<&[f32]>,
    ) -> Result<Vec<i16>, &'static str> {
        let [sx, sy, sz] = [size.x, size.y, size.z];
        if sx <= 0 || sy <= 0 || sz <= 0 || !finite(origin) || !pitch.is_finite() || pitch <= 0.0 {
            return Err("invalid voxel grid dimensions, origin or pitch");
        }
        let count = (sx as usize)
            .checked_mul(sy as usize)
            .and_then(|n| n.checked_mul(sz as usize))
            .filter(|&n| n <= MAX_GRID_SAMPLES)
            .ok_or("voxel grid exceeds the tile sample limit")?;
        let last = Vector3f::new((sx - 1) as f32, (sy - 1) as f32, (sz - 1) as f32);
        let end = origin + last * pitch;
        if !finite(end) {
            return Err("voxel grid coordinates overflow");
        }
        // Neighbouring samples must stay apart in single precision. Far from
        // the origin the spacing of f32 exceeds a fine pitch, and a whole
        // axis of samples collapses onto one position.
        let quarter = pitch * 0.25;
        if (0..3).any(|a| origin[a] + quarter == origin[a] || end[a] + quarter == end[a]) {
            return Err("voxel grid pitch is below the precision of its coordinates");
        }

        let mut result = Vec::new();
        result
            .try_reserve_exact(count)
            .map_err(|_| "cannot allocate voxel grid")?;
        result.resize(count, 0);
        let columns = count / sy as usize;
        // A detailed source costs more per sample even on a small grid: about
        // 150 ns for each, 0.7 ns more per face up to a thousand and 0.05 ns
        // per face beyond that, as the hierarchy prunes better. Share the grid
        // once one thread would have more than two milliseconds of it.
        let faces = self.triangles.len();
        let per_sample =
            150 + faces.min(1024) as u64 * 7 / 10 + faces.saturating_sub(1024) as u64 / 20;
        let work = count as u64 * per_sample;
        let desired = work
            .div_ceil(2_000_000)
            .clamp(1, columns.div_ceil(8) as u64) as usize;
        let helpers = Helpers::reserve(desired, if faces >= 256 { 12 } else { 8 });
        if helpers.threads() == 1 {
            self.fill_columns(origin, pitch, size, 0, &mut result, device)?;
        } else {
            // BVH cost varies across the grid. Share small contiguous batches
            // and release the iterator lock before processing each batch.
            let stride = (columns / (helpers.threads() * 8)).max(8) * sy as usize;
            let chunks = std::sync::Mutex::new(result.chunks_mut(stride).enumerate());
            let run = || -> Result<(), &'static str> {
                loop {
                    let chunk = chunks.lock().unwrap_or_else(|e| e.into_inner()).next();
                    let Some((index, output)) = chunk else {
                        return Ok(());
                    };
                    self.fill_columns(origin, pitch, size, index * stride, output, device)?;
                }
            };
            helpers.run("RivenGrid", run)?;
        }
        Ok(result)
    }

    fn fill_columns(
        &self,
        origin: Vector3f,
        pitch: f32,
        size: Vector3i,
        offset: usize,
        output: &mut [i16],
        device: Option<&[f32]>,
    ) -> Result<(), &'static str> {
        let mut crossings = Vec::new();
        let scale = 256.0 / f64::from(pitch);
        // A bake of the CPU may stop at the farthest distance the grid
        // holds. A device bake searches as far for the samples it checks.
        let limit = if device.is_some() {
            f64::INFINITY
        } else {
            (32767.0 / scale).powi(2)
        };
        // The farthest a surface can be from a sample whose cell it passes through.
        let reach = f64::from(pitch).powi(2) * 0.75;
        let sy = size.y as usize;
        for (row, column) in output.chunks_exact_mut(sy).enumerate() {
            let global = offset / sy + row;
            let x = global % size.x as usize;
            let z = global / size.x as usize;
            let mut p = origin + Vector3f::new(x as f32, 0.0, z as f32) * pitch;
            crossings.clear();
            let mut failed = false;
            self.tree.crossings(&self.triangles, p, |hit| {
                if crossings.try_reserve(1).is_ok() {
                    crossings.push(hit);
                } else {
                    failed = true;
                }
            });
            if failed {
                return Err("cannot allocate mesh crossing list");
            }
            crossings.sort_unstable_by(|a, b| a.y.total_cmp(&b.y));
            let mut next = 0;
            let mut winding = 0;
            for (y, sample) in column.iter_mut().enumerate() {
                p.y = origin.y + y as f32 * pitch;
                while next < crossings.len() && crossings[next].y <= f64::from(p.y) {
                    winding += crossings[next].direction;
                    next += 1;
                }
                let i = global * sy + y;
                let d = device.map(|values| values[i]);
                if let Some(d) = d {
                    if !d.is_finite() || d.abs() > 2048.0 {
                        return Err("invalid device distance");
                    }
                    if d.abs() >= 1.0 / 256.0 && (d < 0.0) != (winding != 0) {
                        return Err("device and CPU disagree about mesh interior");
                    }
                    // No check asks for the exact distance, and the device has
                    // the surface beyond the reach of the rule for thin
                    // features, which stops short of nine tenths of a cell.
                    // That trusts an unchecked sample here with the device's
                    // error: one of more than 0.034 cells could hide a feature
                    // thinner than the pitch, and the magnitudes are checked
                    // at one sample in 257.
                    if !i.is_multiple_of(257) && d.abs() >= 0.9 {
                        *sample = quantized(d);
                        continue;
                    }
                }
                // The nearest face answers with its closest point, which the
                // rule for thin features asks for as well.
                let hit = if self.covered && winding != 0 {
                    self.tree
                        .nearest_where(&self.triangles, p, limit, |index, weights| {
                            !self.is_covered(index, weights)
                        })
                } else {
                    self.tree.nearest(&self.triangles, p, limit)
                };
                let squared = hit.squared;
                // A sample on the surface is material only where the
                // feature is thinner than a pitch, which the rule below decides.
                let solid = self.open.is_none() && winding != 0 && squared > 0.0;
                let magnitude = (squared.sqrt() * scale).round() as i16;
                let mut value = if solid { -magnitude.max(1) } else { magnitude };
                if let Some(d) = d {
                    if !i.is_multiple_of(257) && d.abs() >= 1.0 / 256.0 {
                        value = quantized(d);
                    } else if (squared.sqrt() / f64::from(pitch) - f64::from(d.abs())).abs()
                        > 1.0 / 256.0
                    {
                        return Err("device distance validation failed");
                    }
                }
                if !solid
                    && self.open.is_none()
                    && squared <= reach
                    && self.thin_behind(p, pitch, &hit)
                {
                    value = -magnitude.max(1);
                }
                *sample = value;
            }
        }
        Ok(())
    }

    /// Whether the sample `p` lies in a cell that the surface passes through
    /// where the material is thinner than `pitch`: the face of `hit`, the
    /// nearest one of the boundary, reaches into the cell of the sample. The
    /// face answers at its point closest to the sample.
    fn thin_behind(&self, p: Vector3f, pitch: f32, hit: &Hit) -> bool {
        let Some(face) = self.triangles.get(hit.index as usize) else {
            return false;
        };
        let face = face.vertices.map(wide);
        let [a, b, c] = face;
        let [u, v, w] = hit.weights;
        let q = a * u + b * v + c * w;
        (0..3).all(|k| (q[k] - f64::from(p[k])).abs() <= f64::from(pitch) * 0.5)
            && self.thin_at(face, q, f64::from(pitch))
    }

    /// Whether the material behind the point `q` of the face ends within one
    /// pitch: one pitch in, there is none.
    fn thin_at(&self, [a, b, c]: [Vector3d; 3], q: Vector3d, pitch: f64) -> bool {
        let n = cross(c - a, b - a);
        let n = n * (self.orientation / dot(n, n).sqrt());
        // A probe that sets out from an edge of the face can run along a face
        // of the model, land on one, and count as outside. Start inside the
        // face, and stop short of the pitch, so that material exactly one
        // pitch deep still counts as thick.
        let toward = (a + b + c) / 3.0 - q;
        let length = dot(toward, toward).sqrt();
        let step = (length * 0.25).min(pitch * 0.25);
        let q = if length > 0.0 {
            q + toward * (step / length)
        } else {
            q
        };
        self.winding(narrow(q - n * (pitch * (1.0 - 1.0 / 1024.0)))) == 0
    }

    /// The signed distance that a bake of `pitch` gives `point`: a feature
    /// thinner than the pitch has material in the cells it passes through.
    pub(super) fn baked_distance(&self, point: Vector3f, pitch: f32) -> f32 {
        let hit = self.locate(point);
        let d = self.distance(point, hit);
        if d >= 0.0
            && hit.squared <= 0.75 * f64::from(pitch).powi(2)
            && self.open.is_none()
            && self.thin_behind(point, pitch, &hit)
        {
            return -d.max(f32::MIN_POSITIVE);
        }
        d
    }
}

impl SourceTriangle {
    fn color_seam(&self, other: &Self) -> bool {
        (0..3).any(|i| {
            (0..3)
                .any(|j| self.vertices[i] == other.vertices[j] && self.colors[i] != other.colors[j])
        })
    }

    fn attributes(&self, weights: [f64; 3], orientation: f64, distance: f32) -> SurfaceSample {
        let [a, b, c] = self.vertices.map(wide);
        let n = cross(c - a, b - a);
        SurfaceSample {
            normal: narrow(n * (orientation / dot(n, n).sqrt())),
            uv: blend(self.uv, weights),
            uv2: self.uv2.map(|values| blend(values, weights)),
            color: blend(self.colors, weights),
            surface: self.surface,
            distance,
        }
    }
}

fn blend<const N: usize>([a, b, c]: [[f32; N]; 3], [u, v, w]: [f64; 3]) -> [f32; N] {
    std::array::from_fn(|i| to_f32(u * f64::from(a[i]) + v * f64::from(b[i]) + w * f64::from(c[i])))
}

fn to_f32(x: f64) -> f32 {
    x.clamp(-f64::from(f32::MAX), f64::from(f32::MAX)) as f32
}

/// A device distance in cells as the grid stores it: signed, in 1/256 cell.
fn quantized(d: f32) -> i16 {
    (d * 256.0).round().clamp(-32767., 32767.) as i16
}

fn finite(v: Vector3f) -> bool {
    v.x.is_finite() && v.y.is_finite() && v.z.is_finite()
}

/// Certify a single closed shell as convex. The bounded face/point test is
/// done once per mesh; debris publication only needs to copy the point set.
fn convex_points(
    triangles: &[SourceTriangle],
    orientation: f64,
    extent: Vector3f,
) -> Option<Vec<Vector3f>> {
    const MAX_FACES: usize = 512;
    const MAX_POINTS: usize = 128;
    if triangles.len() > MAX_FACES {
        return None;
    }
    let mut points: Vec<_> = triangles
        .iter()
        .flat_map(|t| t.vertices)
        // Canonicalize signed zero at split seams.
        .map(|p| p + Vector3f::zero())
        .collect();
    points.sort_unstable_by(|a, b| {
        a.x.total_cmp(&b.x)
            .then(a.y.total_cmp(&b.y))
            .then(a.z.total_cmp(&b.z))
    });
    points.dedup();
    if !(4..=MAX_POINTS).contains(&points.len()) {
        return None;
    }
    let vertices: Vec<_> = points.iter().copied().map(wide).collect();
    let center = vertices.iter().fold(Vector3d::zero(), |sum, &p| sum + p) / vertices.len() as f64;
    // Allow only coordinate roundoff on flat faces, including tapered prisms
    // produced with single-precision vertices. Use model scale, not voxel pitch.
    let tolerance =
        f64::from(extent.x.max(extent.y).max(extent.z)) * (2.0 * f64::from(f32::EPSILON));
    let mut angle = 0.0;
    for triangle in triangles {
        let [a, b, c] = triangle.vertices.map(wide);
        let n = cross(c - a, b - a) * orientation;
        let slack = tolerance * dot(n, n).sqrt();
        if dot(center - a, n) >= -slack || vertices.iter().any(|&p| dot(p - a, n) > slack) {
            return None;
        }
        // A valid closed convex surface surrounds the interior point exactly
        // once. Edge closure alone can admit overlapping triangulations of
        // the same surface. All faces here point outward, so their positive
        // solid angles must add up to one sphere.
        let (a, b, c) = (a - center, b - center, c - center);
        let (la, lb, lc) = (dot(a, a).sqrt(), dot(b, b).sqrt(), dot(c, c).sqrt());
        let numerator = dot(a, cross(c, b)) * orientation;
        let denominator = la * lb * lc + dot(a, b) * lc + dot(b, c) * la + dot(c, a) * lb;
        angle += 2.0 * numerator.atan2(denominator);
    }
    ((angle - 4.0 * std::f64::consts::PI).abs() <= 1e-7).then_some(points)
}

// f64 intermediates keep products, including squared areas, in range for
// finite f32 inputs and retain signs near shared edges on thin geometry.
fn wide(v: Vector3f) -> Vector3d {
    Vector3d::new(v.x.into(), v.y.into(), v.z.into())
}

fn narrow(v: Vector3d) -> Vector3f {
    Vector3f::new(v.x as f32, v.y as f32, v.z as f32)
}

fn dot(a: Vector3d, b: Vector3d) -> f64 {
    a.x * b.x + a.y * b.y + a.z * b.z
}

fn cross(a: Vector3d, b: Vector3d) -> Vector3d {
    Vector3d::new(
        a.y * b.z - a.z * b.y,
        a.z * b.x - a.x * b.z,
        a.x * b.y - a.y * b.x,
    )
}
