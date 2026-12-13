//! CPU queries on a closed, clockwise triangle mesh in object-local metres.
//!
//! The same immutable hierarchy serves distance queries, finish projection and
//! partial grid bakes. A column ray counts oriented crossings once for every
//! Y run. The nonzero winding rule preserves nested cavities and is independent
//! of the nearest triangle's normal at concave edges and vertices.

use crate::math::{Vector3d, Vector3f, Vector3i};

mod bvh;
mod topology;

use bvh::{Bvh, Hit};

// A single large imported mesh should use spare CPU cores. Other bakes
// already running on the object pool never multiply the helper count.
static SLAB_HELPERS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
struct SlabPermit(usize);

impl SlabPermit {
    fn reserve(count: usize, columns: usize, complex: bool) -> Self {
        use std::sync::atomic::Ordering;
        let grain = if complex { 8_192 } else { 32_768 };
        if count <= grain * 2 || columns <= 8 || cfg!(target_arch = "wasm32") {
            return Self(0);
        }
        let cap = std::thread::available_parallelism()
            .map_or(1, usize::from)
            .div_ceil(2)
            .min(if complex { 12 } else { 8 })
            - 1;
        let wanted = count.div_ceil(grain).min(columns.div_ceil(8)) - 1;
        let mut added = 0;
        let _ = SLAB_HELPERS.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |used| {
            added = cap.saturating_sub(used).min(wanted);
            Some(used + added)
        });
        Self(added)
    }
}
impl Drop for SlabPermit {
    fn drop(&mut self) {
        if self.0 != 0 {
            SLAB_HELPERS.fetch_sub(self.0, std::sync::atomic::Ordering::Relaxed);
        }
    }
}

/// Limits peak construction memory as well as indices in the hierarchy.
pub const MAX_SOURCE_TRIANGLES: usize = 1 << 20;
/// Maximum number of samples in a single tile. Larger objects can bake in tiles.
pub const MAX_GRID_SAMPLES: usize = 1 << 22;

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
    uniform_color: bool,
}

impl SourceMesh {
    /// Remove zero-area faces and check that all geometric edges have exactly
    /// two opposite uses. If exact pairing fails, try welding roundoff at
    /// split seams. This checks closure, not triangle self-intersections.
    pub fn new(mut triangles: Vec<SourceTriangle>) -> Result<Self, &'static str> {
        let orientation = topology::prepare(&mut triangles)?;
        triangles.shrink_to_fit();
        let tree = Bvh::new(&triangles)?;
        let first = triangles[0].colors[0];
        let uniform_color = triangles.iter().all(|face| face.colors == [first; 3]);
        Ok(Self {
            triangles,
            tree,
            orientation,
            uniform_color,
        })
    }

    pub fn bounds(&self) -> (Vector3f, Vector3f) {
        self.tree.bounds()
    }

    /// The validated mesh, in input order after removing degeneracies.
    pub fn triangles(&self) -> &[SourceTriangle] {
        &self.triangles
    }

    fn distance(&self, point: Vector3f, hit: Hit) -> f32 {
        let d = to_f32(hit.squared.sqrt());
        let (lo, hi) = self.bounds();
        if d == 0.0 || point.y < lo.y || point.y > hi.y {
            return d;
        }
        let mut winding = 0;
        self.tree.crossings(&self.triangles, point, |cross| {
            if cross.y <= f64::from(point.y) {
                winding += cross.direction;
            }
        });
        if winding == 0 {
            d
        } else {
            -d
        }
    }

    /// Exact nearest-triangle distance, negative in solid material.
    /// Non-finite query positions are treated as infinitely far outside.
    pub fn signed_distance(&self, point: Vector3f) -> f32 {
        if !finite(point) {
            return f32::MAX;
        }
        let hit = self.tree.nearest(&self.triangles, point, f64::INFINITY);
        self.distance(point, hit)
    }

    /// Closest point attributes, with ties resolved in source order.
    pub fn sample(&self, point: Vector3f) -> SurfaceSample {
        if !finite(point) {
            return self.triangles[0].attributes([1.0, 0.0, 0.0], self.orientation, f32::MAX);
        }
        let hit = self.tree.nearest(&self.triangles, point, f64::INFINITY);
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

    pub(super) fn project_oriented(
        &self,
        points: [Vector3f; 3],
        outward: Vector3f,
        pitch: f32,
    ) -> [SurfaceSample; 3] {
        if !points.into_iter().all(finite) {
            return points.map(|p| self.sample(p));
        }
        let [a, b, c] = points.map(wide);
        let center = narrow((a + b + c) / 3.0);
        let hit = self.tree.nearest(&self.triangles, center, f64::INFINITY);
        let mut triangle = &self.triangles[hit.index as usize];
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
                    facing,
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
                let corner = self.tree.nearest(&self.triangles, point, f64::INFINITY);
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
        if !finite(origin + last * pitch) {
            return Err("voxel grid coordinates overflow");
        }

        let mut result = Vec::new();
        result
            .try_reserve_exact(count)
            .map_err(|_| "cannot allocate voxel grid")?;
        result.resize(count, 0);
        let columns = count / sy as usize;
        // A detailed source costs more per sample even on a small grid.
        // Device validation only needs occasional exact distances.
        let complex = self.triangles.len() >= 256 && device.is_none();
        let permits = SlabPermit::reserve(count, columns, complex);
        if permits.0 == 0 {
            self.fill_columns(origin, pitch, size, 0, &mut result, device)?;
        } else {
            // BVH cost varies across the grid. Share small contiguous batches
            // and release the iterator lock before processing each batch.
            let stride = (columns / ((permits.0 + 1) * 8)).max(8) * sy as usize;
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
            std::thread::scope(|scope| -> Result<(), &'static str> {
                let mut jobs = Vec::with_capacity(permits.0);
                for _ in 0..permits.0 {
                    jobs.push(
                        std::thread::Builder::new()
                            .name("RivenGrid".to_owned())
                            .spawn_scoped(scope, run)
                            .map_err(|_| "could not start a grid worker")?,
                    );
                }
                run()?;
                for job in jobs {
                    job.join().map_err(|_| "grid worker stopped")??;
                }
                Ok(())
            })?;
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
        let limit = (32767.0 / scale).powi(2);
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
                if let Some(values) = device {
                    let i = global * sy + y;
                    let d = values[i];
                    if !d.is_finite() || d.abs() > 2048.0 {
                        return Err("invalid device distance");
                    }
                    if d.abs() >= 1.0 / 256.0 && (d < 0.0) != (winding != 0) {
                        return Err("device and CPU disagree about mesh interior");
                    }
                    if !i.is_multiple_of(257) && d.abs() >= 1.0 / 256.0 {
                        *sample = (d * 256.0).round().clamp(-32767., 32767.) as i16;
                        continue;
                    }
                    let exact = self
                        .tree
                        .nearest(&self.triangles, p, f64::INFINITY)
                        .squared
                        .sqrt()
                        / f64::from(pitch);
                    if (exact - f64::from(d.abs())).abs() > 1.0 / 256.0 {
                        return Err("device distance validation failed");
                    }
                }
                let squared = self.tree.squared_distance(&self.triangles, p, limit);
                let magnitude = (squared.sqrt() * scale).round() as i16;
                *sample = if winding != 0 && squared > 0.0 {
                    -magnitude.max(1)
                } else {
                    magnitude
                };
            }
        }
        Ok(())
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

fn finite(v: Vector3f) -> bool {
    v.x.is_finite() && v.y.is_finite() && v.z.is_finite()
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
