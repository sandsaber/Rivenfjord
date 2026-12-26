//! CPU-only volume snapshots cross the worker boundary. Poll and publish
//! results on Godot's main thread, including all ArrayMesh construction.
mod geometry;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use geometry::{core, extract, gd, upload};
use godot::builtin::Encoding;
use godot::classes::Mesh;
use godot::prelude::*;
use std::sync::{
    mpsc::{Receiver, RecvTimeoutError},
    Arc, Mutex,
};
use std::time::{Duration, Instant};
use voxel_core::destruction::{
    archive::fingerprint,
    balance::overhangs,
    catalogue::Catalogue,
    contact::{contact_patches, ContactGeometry, ContactPose, ContactSolid},
    damage::carried_masses,
    debris::BodyShape,
    ground::{GroundContact, GroundRevision},
    publication::{CutBatch, PendingTiles, TileBacklog},
    service::{BakeSource, Templates, Workers},
    source::SourceMesh,
    stress::{bearing_loads, span_response, Bearing, Load, Seat},
    support::{
        contact_change, joint_components, SupportConfig, SupportLayout, MAX_SUPPORT_LINKS,
        MAX_SUPPORT_NODES,
    },
    volume::{BakePlan, Blueprint, Brush, Exposure, Mode, Operation, Volume},
};
use voxel_core::math::{
    conv::{ceil_to_int, floor_to_int},
    Box3i, Vector3f,
};

static BACKLOG: std::sync::LazyLock<TileBacklog> = std::sync::LazyLock::new(Default::default);
static WORKERS: Mutex<Option<Workers>> = Mutex::new(None);
static TEMPLATES: std::sync::LazyLock<Arc<Templates>> = std::sync::LazyLock::new(Default::default);
pub(crate) fn shutdown() {
    let pool = WORKERS.lock().unwrap_or_else(|e| e.into_inner()).take();
    drop(pool);
    TEMPLATES.clear();
}

enum Impact {
    Slice {
        points: Vec<Vector3f>,
        half_depth: f32,
        pieces: usize,
        seed: Option<u32>,
    },
    Contact {
        center: Vector3f,
        end: Vector3f,
        radius: f32,
        pieces: usize,
        pattern: Option<(u32, u8)>,
    },
    Overload {
        density: f32,
        material: i32,
        carried_kg: f32,
        section: Option<(Vector3f, u32)>,
    },
}

#[derive(Clone, Copy, PartialEq)]
struct MassRequest {
    budget: usize,
    prefer_hull: bool,
    substrate: i32,
    density: f32,
    skin: f32,
}

impl MassRequest {
    fn derive(self, volume: &Volume) -> BodyShape {
        volume.body_shape(
            self.budget,
            self.prefer_hull,
            self.substrate,
            self.density,
            self.skin,
        )
    }
}

/// The owner's settings for the next structural publication only.
struct PublicationRequest {
    revision: u64,
    authored_release: bool,
    budget: usize,
    substrate: i32,
    density: f32,
    skin: f64,
}

impl PublicationRequest {
    fn body_request(
        &self,
        volume: &Volume,
        prefer_hull: bool,
        matches_source: bool,
    ) -> MassRequest {
        let pitch = f64::from(volume.blueprint().pitch());
        // Match the installer, including its double-precision skin arithmetic
        // before conversion to the f32 collision API.
        let mut skin = self.skin.min(pitch * 0.32);
        if matches_source {
            skin = skin.min(pitch * 0.20);
        }
        MassRequest {
            budget: self.budget,
            prefer_hull,
            substrate: self.substrate,
            density: self.density,
            skin: skin as f32,
        }
    }
}

fn snapshot_text(encoded: &str) -> GString {
    // The Base64 alphabet needs no UTF-8 conversion.
    GString::try_from_bytes(encoded.as_bytes(), Encoding::Latin1)
        .unwrap_or_else(|_| GString::from(encoded))
}

struct Derivatives {
    revision: u64,
    mode: Mode,
    delta: Vec<u8>,
    encoded: Option<String>,
    matches_source: bool,
    body: Option<(MassRequest, BodyShape)>,
}

impl Derivatives {
    fn new(volume: &Volume, body: Option<(&PublicationRequest, bool)>) -> Self {
        let matches_source = volume.matches_source();
        let body = body.map(|(publication, prefer_hull)| {
            let request = publication.body_request(volume, prefer_hull, matches_source);
            (request, request.derive(volume))
        });
        let delta = volume.delta();
        Self {
            revision: volume.revision(),
            mode: volume.mode(),
            encoded: Some(STANDARD.encode(&delta)),
            delta,
            matches_source,
            body,
        }
    }
}

fn submit<T: Send + 'static>(
    bytes: usize,
    job: impl FnOnce() -> T + Send + 'static,
) -> Result<Receiver<T>, &'static str> {
    with_workers(|pool| pool.submit_sized(bytes, job))
}

fn with_workers<T>(f: impl FnOnce(&Workers) -> Result<T, &'static str>) -> Result<T, &'static str> {
    let mut pool = WORKERS.lock().unwrap_or_else(|e| e.into_inner());
    if pool.is_none() {
        *pool = Some(Workers::new(
            voxel_core::engine::thread_count().clamp(1, 4) as usize,
        )?);
    }
    f(pool.as_ref().ok_or("workers unavailable")?)
}

// The output owns the ticket. A replacement drops it even if a restored
// volume happens to have the same revision. In-place edits change revision.
struct Reduction {
    revision: u64,
    batch: CutBatch,
    pending: Option<Receiver<(PendingTiles, i64)>>,
    ready: PendingTiles,
    worker_us: i64,
}

impl Reduction {
    fn dispatch(&mut self, pool: &Workers) -> Result<(), &'static str> {
        let input = std::mem::take(&mut self.batch);
        match pool.submit_owned(input.bytes(), input, |batch| {
            let start = Instant::now();
            let reduced = BACKLOG.track(batch.reduce());
            (reduced, start.elapsed().as_micros() as i64)
        }) {
            Ok(ticket) => {
                self.pending = Some(ticket);
                Ok(())
            }
            Err((error, input)) => {
                self.batch = input;
                Err(error)
            }
        }
    }
}

struct Output {
    reduction: Option<Box<Reduction>>,
    volume: Volume,
    derivatives: Option<Arc<Derivatives>>,
    tiles: PendingTiles,
    fragments: Vec<Output>,
    impact_pieces: usize,
    impact_samples: usize,
    embedded_samples: usize,
    support_ns: i64,
    ground_lod: Option<usize>,
    elapsed_us: i64,
    wait_us: i64,
    prepared: bool,
    cache_hit: bool,
}

impl Output {
    fn new(volume: Volume) -> Self {
        Self {
            volume,
            derivatives: None,
            reduction: None,
            tiles: PendingTiles::default(),
            fragments: Vec::new(),
            impact_pieces: 0,
            impact_samples: 0,
            embedded_samples: 0,
            support_ns: 0,
            ground_lod: None,
            elapsed_us: 0,
            wait_us: 0,
            prepared: false,
            cache_hit: false,
        }
    }
    fn remesh(
        mut volume: Volume,
        remaining: &mut usize,
        indexed: bool,
    ) -> Result<Self, &'static str> {
        let tiles = volume.rebuild_with_budget(remaining)?;
        let tiles = if indexed {
            BACKLOG.track_indexed(tiles)
        } else {
            BACKLOG.track(tiles)
        };
        Ok(Self {
            tiles,
            ..Self::new(volume)
        })
    }
    fn cached(&self) -> Option<&Derivatives> {
        self.derivatives.as_deref().filter(|cache| {
            cache.revision == self.volume.revision() && cache.mode == self.volume.mode()
        })
    }
}
type Reply = Result<Output, &'static str>;

#[derive(GodotClass)]
#[class(base=RefCounted, tool, rename = RivenVolume)]
pub struct RivenVolumeGD {
    base: Base<RefCounted>,
    current: Option<Output>,
    contact_mesh: Option<Arc<SourceMesh>>,
    bake_source: Option<BakeSource>,
    plan: Option<BakePlan>,
    ground: Option<(GroundContact, GroundRevision)>,
    pending_ground: Option<GroundRevision>,
    staged_publication: Option<PublicationRequest>,
    pending: Option<Receiver<Reply>>,
    error: String,
    prepare_us: i64,
    prepare_wait_us: i64,
    mesh_us: i64,
    mesh_wait_us: i64,
    cache_hit: bool,
}

#[godot_api]
impl IRefCounted for RivenVolumeGD {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            base,
            current: None,
            contact_mesh: None,
            bake_source: None,
            plan: None,
            ground: None,
            pending_ground: None,
            staged_publication: None,
            pending: None,
            error: String::new(),
            prepare_us: 0,
            prepare_wait_us: 0,
            mesh_us: 0,
            mesh_wait_us: 0,
            cache_hit: false,
        }
    }
}

/// Boxes in the space of the mesh as cells of its field, every cell they
/// reach included.
fn anchor_boxes(volume: &Volume, anchors: &[Aabb]) -> Result<Vec<Box3i>, &'static str> {
    if anchors.len() > 256 {
        return Err("invalid structure settings");
    }
    let mut boxes = Vec::with_capacity(anchors.len());
    for a in anchors {
        let lo = (core(a.position) - volume.origin()) / volume.blueprint().pitch();
        let hi = lo + core(a.size) / volume.blueprint().pitch();
        if (0..3).any(|i| {
            !lo[i].is_finite()
                || !hi[i].is_finite()
                || lo[i] >= hi[i]
                || lo[i].abs() > 1e8
                || hi[i].abs() > 1e8
        }) {
            return Err("invalid anchor bounds");
        }
        boxes.push(Box3i::from_min_max(floor_to_int(lo), ceil_to_int(hi)));
    }
    Ok(boxes)
}

/// Cells in the space of the mesh. The box ends inside the outer ones, so
/// that `anchor_boxes` gives the same cells back.
fn cells(volume: &Volume, area: Box3i) -> Aabb {
    let point = |p: voxel_core::math::Vector3i, inset: f32| {
        let p = Vector3f::new(p.x as f32, p.y as f32, p.z as f32);
        gd(volume.origin() + (p + Vector3f::splat(inset)) * volume.blueprint().pitch())
    };
    let lo = point(area.position, 0.25);
    Aabb::new(lo, point(area.position + area.size, -0.25) - lo)
}

/// Bodies with their weight and the contacts between them.
fn bearings(
    members: &PackedVector4Array,
    links: &PackedInt32Array,
    patches: &PackedVector4Array,
) -> Option<(Vec<Load>, Vec<Bearing>)> {
    if members.len() > MAX_SUPPORT_NODES
        || patches.len() > MAX_SUPPORT_LINKS
        || links.len() != 2 * patches.len()
    {
        return None;
    }
    let bodies = members
        .as_slice()
        .iter()
        .map(|p| Load {
            kg: p.w,
            point: Vector3f::new(p.x, p.y, p.z),
        })
        .collect();
    let bed = links
        .as_slice()
        .chunks_exact(2)
        .zip(patches.as_slice())
        .map(|(edge, p)| Bearing {
            support: edge[0] as usize,
            member: edge[1] as usize,
            point: Vector3f::new(p.x, p.y, p.z),
            area: p.w,
        })
        .collect();
    Some((bodies, bed))
}

impl RivenVolumeGD {
    fn write_boxes(
        mut out: VarDictionary,
        props: &voxel_core::destruction::debris::MassBoxes,
    ) -> VarDictionary {
        let mut boxes = VarArray::new();
        for &(lo, hi) in &props.boxes {
            boxes.push(&Aabb::new(gd(lo), gd(hi - lo)).to_variant());
        }
        out.set("boxes", &boxes);
        out.set("center", gd(props.center));
        out.set("inertia", gd(props.inertia));
        out
    }

    fn from_output(current: Output) -> Gd<Self> {
        Gd::from_init_fn(|base| Self {
            current: Some(current),
            ..Self::init(base)
        })
    }
    fn fail(&mut self, reason: &str) -> bool {
        self.error = reason.to_owned();
        false
    }
    fn publish(&mut self, reply: Reply) -> bool {
        self.staged_publication = None;
        match reply {
            Ok(output) => {
                if output.prepared {
                    self.prepare_us = output.elapsed_us;
                    self.prepare_wait_us = output.wait_us;
                    self.mesh_wait_us = 0;
                    self.mesh_us = 0;
                    self.cache_hit = output.cache_hit;
                } else {
                    self.mesh_us = output.elapsed_us;
                    self.mesh_wait_us = output.wait_us;
                }
                self.ground = None;
                self.current = Some(output);
                self.error.clear();
                true
            }
            Err(reason) => self.fail(reason),
        }
    }
    fn dispatch(
        &mut self,
        threaded: bool,
        bytes: usize,
        job: impl FnOnce() -> Reply + Send + 'static,
    ) -> bool {
        self.staged_publication = None;
        if self.pending.is_some() {
            return self.fail("volume already busy");
        }
        if self.has_pending_output() {
            return self.fail("drain tiles and fragments first");
        }
        self.error.clear();
        let start = Instant::now();
        let timed = move || {
            let wait_us = if threaded {
                start.elapsed().as_micros() as i64
            } else {
                0
            };
            let mut out = job()?;
            out.wait_us = wait_us;
            out.elapsed_us = start.elapsed().as_micros() as i64;
            Ok(out)
        };
        if !threaded {
            return self.publish(timed());
        }
        match submit(bytes, timed) {
            Ok(rx) => {
                self.pending = Some(rx);
                true
            }
            Err(message) => self.fail(message),
        }
    }
    fn rebuild_field(
        &mut self,
        threaded: bool,
        support_faces: i32,
        max_fragments: i32,
        min_samples: i32,
        anchors: VarArray,
        impact: Option<Impact>,
    ) -> bool {
        let publication = self.staged_publication.take();
        let Some(mut volume) = self.volume().cloned() else {
            return self.fail("missing field");
        };
        if !(-1..=64).contains(&support_faces)
            || !(0..=256).contains(&max_fragments)
            || min_samples < 0
        {
            return self.fail("invalid structure settings");
        }
        let anchors: Result<Vec<Aabb>, _> = anchors.iter_shared().map(|a| a.try_to()).collect();
        let Ok(anchors) = anchors else {
            return self.fail("anchor must be AABB");
        };
        let boxes = match anchor_boxes(&volume, &anchors) {
            Ok(boxes) => boxes,
            Err(message) => return self.fail(message),
        };
        if self.pending.is_some() {
            return self.fail("volume already busy");
        }
        let (ground, revision) = self.ground.take().unzip();
        if revision.as_ref().is_some_and(|stamp| !stamp.is_current()) {
            return self.fail("terrain changed before structural rebuild");
        }
        let bytes =
            volume.blueprint().sample_count() * 3 + ground.as_ref().map_or(0, GroundContact::bytes);
        let publication = publication.filter(|request| request.revision == volume.revision());
        let dispatched = self.dispatch(threaded, bytes, move || {
            let mut parts = Vec::new();
            let mut embedded_samples = 0;
            let mut support_ns = 0;
            let hit = impact.is_some();
            if let Some(request) = impact {
                parts = match request {
                    Impact::Slice {
                        points,
                        half_depth,
                        pieces,
                        seed,
                    } => volume.slice_profile(
                        &points,
                        half_depth,
                        pieces,
                        min_samples as usize,
                        seed,
                        ground.as_ref(),
                    )?,
                    Impact::Contact {
                        center,
                        end,
                        radius,
                        pieces,
                        pattern,
                    } => volume.patterned_impact(
                        center,
                        end,
                        radius,
                        pieces,
                        min_samples as usize,
                        ground.as_ref(),
                        pattern,
                    )?,
                    Impact::Overload {
                        density,
                        material,
                        carried_kg,
                        section,
                    } => match section {
                        Some((point, seed)) => volume.fracture_section(
                            material,
                            density,
                            Load {
                                kg: carried_kg,
                                point,
                            },
                            seed,
                            min_samples as usize,
                            ground.as_ref(),
                        )?,
                        None => volume.crush_material_with_ground(
                            material,
                            density,
                            carried_kg,
                            min_samples as usize,
                            ground.as_ref(),
                        )?,
                    },
                };
            }
            let impact_pieces = parts.len();
            let impact_samples = parts.iter().map(Volume::solid_count).sum();
            // A hit that took nothing may still free what an earlier
            // rebuild had to leave attached, for want of fragments.
            if support_faces >= 0 && max_fragments > 0 {
                let begin = Instant::now();
                let (released, retained) = volume.detach_with_ground(
                    &boxes,
                    SupportConfig {
                        faces: (support_faces as u8) & 63,
                        keep_largest: support_faces == 64,
                        min_samples: min_samples as usize,
                        max_fragments: max_fragments as usize,
                        ..Default::default()
                    },
                    ground.as_ref(),
                )?;
                support_ns = begin.elapsed().as_nanos() as i64;
                parts.extend(released);
                embedded_samples = retained;
            }
            // A hit that took nothing and freed nothing changes nothing.
            if hit && parts.is_empty() {
                return Ok(Output::new(volume));
            }
            let mut remaining = 3_000_000;
            let mut out = Output::remesh(volume, &mut remaining, publication.is_some())?;
            if let Some(request) = &publication {
                // Mode 64 keeps the largest island on the moving body. Its
                // collider needs the same work as the separated children.
                let moving = support_faces == 64 && out.volume.solid_count() > 0;
                out.derivatives = Some(Arc::new(Derivatives::new(
                    &out.volume,
                    moving.then_some((request, false)),
                )));
            }
            out.impact_pieces = impact_pieces;
            out.impact_samples = impact_samples;
            out.embedded_samples = embedded_samples;
            out.support_ns = support_ns;
            out.ground_lod = ground.as_ref().map(GroundContact::lod);
            let authored_release = publication
                .as_ref()
                .is_some_and(|request| request.authored_release)
                && !hit
                && parts.len() == 1
                && out.volume.solid_count() == 0;
            for (index, part) in parts.into_iter().enumerate() {
                let derivatives = publication.as_ref().map(|request| {
                    Arc::new(Derivatives::new(
                        &part,
                        Some((request, index < impact_pieces)),
                    ))
                });
                let mut fragment = if authored_release
                    && derivatives
                        .as_ref()
                        .is_some_and(|cache| cache.matches_source)
                {
                    // The owner's authored mesh replaces this fragment's
                    // generated geometry. Leave every tile dirty for its first edit.
                    Output::new(part)
                } else {
                    Output::remesh(part, &mut remaining, publication.is_some())?
                };
                fragment.derivatives = derivatives;
                out.fragments.push(fragment);
            }
            Ok(out)
        });
        if dispatched {
            self.pending_ground = revision;
        }
        dispatched
    }

    fn has_pending_output(&self) -> bool {
        self.current
            .as_ref()
            .is_some_and(|o| !o.tiles.is_empty() || !o.fragments.is_empty())
    }
    fn volume(&self) -> Option<&Volume> {
        self.current.as_ref().map(|o| &o.volume)
    }
    pub(crate) fn stock_blueprint(&self) -> Option<Arc<Blueprint>> {
        let v = self.volume()?;
        (self.is_ready() && !v.is_fragment() && v.matches_source() && v.element_count() == 0)
            .then(|| v.blueprint().clone())
    }
    fn contact_geometry(&self) -> Option<ContactGeometry<'_>> {
        self.volume()
            .map(ContactGeometry::Voxels)
            .or_else(|| self.contact_mesh.as_deref().map(ContactGeometry::Source))
    }
}

#[godot_api]
impl RivenVolumeGD {
    /// Dense, single-thread reference for a standalone cube in Y-X-Z order.
    #[func]
    fn cube_face_masks(materials: PackedInt32Array, side: i32) -> PackedInt32Array {
        use voxel_core::destruction::surface;
        let mut masks = PackedInt32Array::new();
        let n = side as usize;
        if (1..=surface::MAX_SIDE).contains(&n) && materials.len() == n.pow(3) {
            masks.resize(materials.len());
            surface::face_masks(materials.as_slice(), n, masks.as_mut_slice());
        }
        masks
    }

    /// Unit quad transforms and custom data for a 3D MultiMesh.
    #[func]
    fn cube_face_instances(materials: PackedInt32Array, side: i32) -> PackedFloat32Array {
        voxel_core::destruction::surface::face_instances(materials.as_slice(), side as usize)
            .map(|instances| PackedFloat32Array::from(instances.as_slice()))
            .unwrap_or_default()
    }

    /// Ordered rigid components including single members. Invalid input
    /// returns an empty array, never a partial partition.
    #[func]
    fn joint_components(count: i32, bonds: PackedInt32Array, broken: PackedInt32Array) -> VarArray {
        let mut out = VarArray::new();
        if count as usize > MAX_SUPPORT_NODES
            || broken.len() > count as usize
            || bonds.len() > MAX_SUPPORT_LINKS * 2
            || !bonds.len().is_multiple_of(2)
        {
            return out;
        }
        let pairs = bonds
            .as_slice()
            .chunks_exact(2)
            .map(|pair| (pair[0] as usize, pair[1] as usize))
            .collect::<Vec<_>>();
        let detached = broken
            .as_slice()
            .iter()
            .map(|&i| i as usize)
            .collect::<Vec<_>>();
        if let Ok(groups) = joint_components(count as usize, &pairs, &detached) {
            for members in groups {
                let ids: PackedInt32Array = members.into_iter().map(|i| i as i32).collect();
                out.push(&ids.to_variant());
            }
        }
        out
    }

    #[func]
    #[allow(clippy::too_many_arguments)]
    fn prepare(
        &mut self,
        mesh: Option<Gd<Mesh>>,
        scale: Vector3,
        pitch: f32,
        margin: i32,
        adaptive: bool,
        threaded: bool,
        #[opt(default = true)] compact: bool,
    ) -> bool {
        let Some(mesh) = mesh else {
            return self.fail("missing mesh");
        };
        let faces = match extract(&mesh, scale) {
            Ok(faces) => faces,
            Err(msg) => return self.fail(msg),
        };
        let cache = Arc::clone(&TEMPLATES);
        self.dispatch(
            threaded,
            std::mem::size_of_val(faces.as_slice()),
            move || {
                let (base, hit) =
                    cache.prepare_with_storage(faces, pitch, margin, adaptive, compact)?;
                Ok(Output {
                    prepared: true,
                    cache_hit: hit,
                    ..Output::new(base.instance_with_catalogue(Mode::Smooth, Catalogue::coast()?))
                })
            },
        )
    }

    #[func]
    fn plan_gpu(
        &mut self,
        mesh: Option<Gd<Mesh>>,
        scale: Vector3,
        pitch: f32,
        margin: i32,
        adaptive: bool,
    ) -> VarDictionary {
        let mut out = VarDictionary::new();
        if self.pending.is_some() || self.current.is_some() {
            self.fail("use an empty volume to plan a device bake");
            return out;
        }
        self.plan = None;
        let plan = (|| {
            let faces = extract(&mesh.ok_or("missing mesh")?, scale)?;
            let id = fingerprint(&faces);
            let plan = BakePlan::prepare(
                Arc::new(SourceMesh::new(faces)?),
                pitch,
                margin,
                adaptive,
                id,
            )?;
            if !plan.fits_device() {
                return Err("model exceeds bounded compute workload");
            }
            Ok(plan)
        })();
        match plan {
            Ok(plan) => {
                let vertices: PackedVector3Array = plan
                    .source()
                    .triangles()
                    .iter()
                    .flat_map(|t| t.vertices.map(gd))
                    .collect();
                let size = plan.size();
                out.set("positions", &vertices);
                out.set("origin", gd(plan.origin()));
                out.set("size", Vector3i::new(size.x, size.y, size.z));
                out.set("pitch", plan.pitch());
                self.plan = Some(plan);
                self.error.clear();
            }
            Err(msg) => {
                self.fail(msg);
            }
        }
        out
    }

    #[func]
    fn finish_gpu(&mut self, values: PackedFloat32Array) -> bool {
        let Some(plan) = self.plan.take() else {
            return self.fail("no pending GPU bake plan");
        };
        if self.pending.is_some() || self.current.is_some() {
            return self.fail("volume changed after GPU planning");
        }
        self.publish(plan.finish(Some(values.as_slice())).and_then(|b| {
            Ok(Output {
                prepared: true,
                ..Output::new(
                    Arc::new(b).instance_with_catalogue(Mode::Smooth, Catalogue::coast()?),
                )
            })
        }))
    }

    #[func]
    fn load_prepared(
        &mut self,
        mesh: Option<Gd<Mesh>>,
        scale: Vector3,
        bytes: PackedByteArray,
    ) -> bool {
        let Some(mesh) = mesh else {
            return self.fail("missing mesh");
        };
        let faces = match extract(&mesh, scale) {
            Ok(faces) => faces,
            Err(msg) => return self.fail(msg),
        };
        let data = bytes.as_slice().to_vec();
        self.dispatch(false, 0, move || {
            let hash = fingerprint(&faces);
            let source = Arc::new(SourceMesh::new(faces)?);
            let base = Arc::new(Blueprint::load_prepared(source, hash, &data)?);
            Ok(Output {
                prepared: true,
                ..Output::new(base.instance_with_catalogue(Mode::Smooth, Catalogue::coast()?))
            })
        })
    }

    #[func]
    fn poll(&mut self) -> i32 {
        self.poll_wait(0)
    }
    /// Answers as `poll()` does after waiting up to the given microseconds
    /// for the job, for a caller with time to spare in its frame. The wait
    /// is cut at a tenth of a second.
    #[func]
    fn poll_wait(&mut self, timeout_us: i64) -> i32 {
        if let Some(rx) = self.pending.as_ref() {
            let reply =
                match rx.recv_timeout(Duration::from_micros(timeout_us.clamp(0, 100_000) as u64)) {
                    Ok(reply) => reply,
                    Err(RecvTimeoutError::Timeout) => return 0,
                    // A job that failed leaves the same disconnect as a stopped pool.
                    Err(RecvTimeoutError::Disconnected) => {
                        Err("destruction job did not finish: its worker stopped or it failed")
                    }
                };
            self.pending = None;
            if self
                .pending_ground
                .as_ref()
                .is_some_and(|stamp| !stamp.is_current())
            {
                self.fail("terrain changed during structural rebuild");
                return -1;
            }
            self.publish(reply);
        }
        if self.current.is_some() && self.error.is_empty() {
            1
        } else {
            -1
        }
    }
    #[func]
    fn is_ready(&self) -> bool {
        self.current.is_some() && self.pending.is_none()
    }
    #[func]
    fn error_message(&self) -> GString {
        self.error.as_str().into()
    }
    #[func]
    fn actual_pitch(&self) -> f32 {
        self.volume().map_or(0.0, |v| v.blueprint().pitch())
    }
    #[func]
    fn revision(&self) -> i64 {
        self.volume().map_or(0, |v| v.revision() as i64)
    }
    #[func]
    fn solid_count(&self) -> i64 {
        self.volume().map_or(0, |v| v.solid_count() as i64)
    }
    /// The original solid of an untouched structural actor, with no field bake.
    #[func]
    fn contact_source(mesh: Gd<Mesh>, scale: Vector3, pitch: f32) -> Option<Gd<Self>> {
        let source = extract(&mesh, scale)
            .and_then(BakeSource::new)
            .and_then(|source| Ok((source.solid_for(pitch)?, source)));
        match source {
            Ok((solid, source)) => Some(Gd::from_init_fn(|base| Self {
                contact_mesh: Some(solid),
                bake_source: Some(source),
                ..Self::init(base)
            })),
            Err(reason) => {
                godot_error!("Invalid structural contact source: {reason}");
                None
            }
        }
    }

    /// Prepare a new independent field from an immutable contact_source.
    /// The caller retains the original snapshot for contact measurements.
    #[func]
    fn fork_preparation(
        &self,
        pitch: f32,
        margin: i32,
        adaptive: bool,
        threaded: bool,
    ) -> Option<Gd<Self>> {
        let source = self.bake_source.clone()?;
        let mut field = Gd::from_init_fn(Self::init);
        let cache = Arc::clone(&TEMPLATES);
        let accepted = field
            .bind_mut()
            .dispatch(threaded, source.input_bytes(), move || {
                let (base, hit) = cache.prepare_source(source, pitch, margin, adaptive)?;
                Ok(Output {
                    prepared: true,
                    cache_hit: hit,
                    ..Output::new(base.instance_with_catalogue(Mode::Smooth, Catalogue::coast()?))
                })
            });
        accepted.then_some(field)
    }
    /// Immutable copy-on-write field reference for committed graph state.
    #[func]
    fn contact_snapshot(&self) -> Option<Gd<Self>> {
        self.volume()
            .cloned()
            .map(|volume| Self::from_output(Output::new(volume)))
    }
    /// Measure this link against both current solids. Returns null on invalid
    /// input; an empty array means that no solid interface survives.
    #[func]
    fn measure_contact(
        &self,
        other: Gd<Self>,
        transform: Transform3D,
        other_transform: Transform3D,
        materials: Vector2i,
        area: Aabb,
        pitch: f32,
    ) -> Variant {
        let pose = |transform: Transform3D| ContactPose {
            origin: core(transform.origin),
            axes: [
                core(transform.basis.col_a()),
                core(transform.basis.col_b()),
                core(transform.basis.col_c()),
            ],
        };
        let other = other.bind();
        let (Some(first), Some(second)) = (self.contact_geometry(), other.contact_geometry())
        else {
            return Variant::nil();
        };
        let make_solid = |geometry, transform, substrate| ContactSolid {
            geometry,
            pose: pose(transform),
            substrate,
        };
        let (Ok(first_material), Ok(second_material)) =
            (u8::try_from(materials.x), u8::try_from(materials.y))
        else {
            return Variant::nil();
        };
        let result = contact_patches(
            make_solid(first, transform, first_material),
            make_solid(second, other_transform, second_material),
            core(area.position),
            core(area.position + area.size),
            pitch,
        );
        match result {
            Ok(patches) => {
                let mut out = Array::<VarDictionary>::new();
                for patch in patches {
                    let mut entry = VarDictionary::new();
                    entry.set("centroid", gd(patch.centroid));
                    entry.set("normal", gd(patch.normal));
                    entry.set("area", patch.area);
                    entry.set(
                        "bounds",
                        Aabb::new(gd(patch.lo), gd(patch.hi) - gd(patch.lo)),
                    );
                    entry.set("from_material", i32::from(patch.materials[0]));
                    entry.set("to_material", i32::from(patch.materials[1]));
                    out.push(&entry);
                }
                out.to_variant()
            }
            Err(reason) => {
                godot_error!("Invalid structural contact: {reason}");
                Variant::nil()
            }
        }
    }
    #[func]
    fn matches_source_in(&self, area: Aabb) -> bool {
        self.volume().is_some_and(|v| {
            v.matches_source_in(core(area.position), core(area.position + area.size))
        })
    }
    /// Solid samples in the parts of the field that touch none of `seats`,
    /// boxes in the space of the mesh. Zero when no part touches one, and -1
    /// for boxes that are not valid.
    #[func]
    fn loose_samples(&self, seats: Array<Aabb>) -> i64 {
        let Some(volume) = self.volume() else {
            return -1;
        };
        let seats: Vec<_> = seats.iter_shared().collect();
        anchor_boxes(volume, &seats)
            .and_then(|boxes| volume.loose_samples(&boxes))
            .map_or_else(
                |message| {
                    godot_error!("RivenVolume.loose_samples: {message}");
                    -1
                },
                |count| count as i64,
            )
    }
    /// The connected parts of the field. Each gives its `samples`, its relative
    /// `mass` with the centre in the space of the mesh, the `seats` it touches
    /// by their place in the array, and `cell`, a box that holds it alone. A
    /// `detail` was apart from the main body in the intact field already.
    #[func]
    fn parts(&self, material: i32, seats: Array<Aabb>) -> Array<VarDictionary> {
        let Some(volume) = self.volume() else {
            return Array::new();
        };
        let seats: Vec<_> = seats.iter_shared().collect();
        let parts = anchor_boxes(volume, &seats).and_then(|boxes| volume.parts(material, &boxes));
        match parts {
            Ok(parts) => parts
                .into_iter()
                .map(|part| {
                    let mut out = VarDictionary::new();
                    let c = part.center;
                    let touches: PackedInt32Array =
                        part.touches.iter().map(|&i| i as i32).collect();
                    let cell = Box3i::new(part.cell, voxel_core::math::Vector3i::splat(1));
                    out.set("samples", part.samples as i64);
                    out.set("mass", Vector4::new(c.x, c.y, c.z, part.mass));
                    out.set("seats", &touches);
                    out.set("cell", cells(volume, cell));
                    out.set("detail", part.detail);
                    out
                })
                .collect(),
            Err(message) => {
                godot_error!("RivenVolume.parts: {message}");
                Array::new()
            }
        }
    }
    /// Boxes in the space of the mesh of the parts that the intact field held
    /// apart from what rests on `seats`, while they have a solid next to them.
    /// They belong to it, though no sample joins the two.
    #[func]
    fn unjoined(&self, seats: Array<Aabb>) -> Array<Aabb> {
        let Some(volume) = self.volume() else {
            return Array::new();
        };
        let seats: Vec<_> = seats.iter_shared().collect();
        let boxes = anchor_boxes(volume, &seats).and_then(|boxes| volume.unjoined(&boxes));
        match boxes {
            Ok(boxes) => boxes.iter().map(|&b| cells(volume, b)).collect(),
            Err(message) => {
                godot_error!("RivenVolume.unjoined: {message}");
                Array::new()
            }
        }
    }
    #[func]
    fn contact_lost(&self, area: Aabb) -> bool {
        self.volume()
            .is_some_and(|v| v.contact_lost(core(area.position), core(area.position + area.size)))
    }
    #[func]
    fn get_mode(&self) -> i32 {
        self.volume()
            .map_or(0, |v| i32::from(v.mode() == Mode::Cubes))
    }
    #[func]
    fn set_mode(&mut self, mode: i32) -> bool {
        if !self.is_ready() {
            return self.fail("volume unavailable");
        }
        let mode = match mode {
            0 => Mode::Smooth,
            1 => Mode::Cubes,
            _ => return self.fail("invalid mesh mode"),
        };
        if let Some(current) = &mut self.current {
            if current.volume.mode() != mode {
                current.derivatives = None;
                self.staged_publication = None;
            }
            current.volume.set_mode(mode);
        }
        true
    }
    #[func]
    fn invalidate_all(&mut self) {
        if self.pending.is_none() {
            if let Some(out) = &mut self.current {
                out.volume.invalidate_all();
            }
        }
    }
    /// Pool counters include asynchronous requests. The mesh payload also
    /// covers synchronous remeshes and survives take_fragments ownership moves.
    #[func]
    fn worker_stats() -> VarDictionary {
        let jobs = WORKERS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .map(Workers::stats)
            .unwrap_or_default();
        let mesh = BACKLOG.stats();
        let mut out = VarDictionary::new();
        out.set("threads", jobs.threads as i64);
        out.set("queued", jobs.queued as i64);
        out.set("running", jobs.running as i64);
        out.set("input_bytes", jobs.input_bytes as i64);
        out.set("peak_queued", jobs.peak_queued as i64);
        out.set("peak_running", jobs.peak_running as i64);
        out.set("peak_input_bytes", jobs.peak_input_bytes as i64);
        out.set("submitted", jobs.submitted as i64);
        out.set("completed", jobs.completed as i64);
        out.set("panicked", jobs.panicked as i64);
        out.set("delivery_panics", jobs.delivery_panics as i64);
        out.set("rejected_full", jobs.rejected_full as i64);
        out.set("rejected_bytes", jobs.rejected_bytes as i64);
        out.set("queue_wait_us", jobs.queue_wait.as_micros() as i64);
        out.set("execution_us", jobs.execution.as_micros() as i64);
        out.set("pending_mesh_bytes", mesh.pending_bytes as i64);
        out.set("peak_pending_mesh_bytes", mesh.peak_bytes as i64);
        out.set("produced_mesh_bytes", mesh.published_bytes as i64);
        out.set("taken_mesh_bytes", mesh.taken_bytes as i64);
        out.set("discarded_mesh_bytes", mesh.discarded_bytes as i64);
        out
    }

    /// Coalesce byte-identical edit pages across distinct idle instances.
    #[func]
    fn share_edit_pages(
        fields: VarArray,
        #[opt(default = "adaptive")] strategy: GString,
    ) -> VarDictionary {
        use voxel_core::destruction::purr::{self, Strategy};
        let mut out = VarDictionary::new();
        let mode = match strategy.to_string().as_str() {
            "direct" => Strategy::Direct,
            "standard" => Strategy::Standard,
            "murmur" => Strategy::Murmur,
            #[cfg(feature = "purr-lab")]
            "xxh3" => Strategy::Xxh3,
            "scalar" => Strategy::Scalar,
            "purr" => Strategy::Purr,
            "adaptive" => Strategy::default(),
            _ => return out,
        };
        if fields.len() > purr::MAX_FIELDS {
            return out;
        }
        let mut seen = std::collections::HashSet::new();
        let mut objects = Vec::new();
        for field in fields.iter_shared() {
            let Ok(object) = field.try_to::<Gd<Self>>() else {
                return out;
            };
            if !seen.insert(object.instance_id()) || !object.bind().is_ready() {
                return out;
            }
            objects.push(object);
        }
        let mut guards: Vec<_> = objects.iter_mut().map(|o| o.bind_mut()).collect();
        let mut volumes: Vec<_> = guards
            .iter_mut()
            .filter_map(|o| o.current.as_mut().map(|c| &mut c.volume))
            .collect();
        let Some(stats) = purr::share(&mut volumes, mode) else {
            return out;
        };
        out.set("pages", stats.pages as i64);
        out.set("distinct", stats.distinct as i64);
        out.set("merged", stats.merged as i64);
        out.set("comparisons", stats.comparisons as i64);
        out.set("hashed_bytes", stats.hashed_bytes as i64);
        out.set("leaf_bytes", stats.leaf_bytes as i64);
        out.set("scratch_bytes", stats.scratch_bytes as i64);
        out.set("direct", stats.direct);
        out
    }

    /// Count shared template buffers and private edit pages once per allocation.
    #[func]
    fn field_storage(fields: VarArray) -> VarDictionary {
        let mut out = VarDictionary::new();
        let mut objects = Vec::new();
        for field in fields.iter_shared() {
            let Ok(object) = field.try_to::<Gd<Self>>() else {
                return out;
            };
            objects.push(object);
        }
        let guards: Vec<_> = objects.iter().map(|object| object.bind()).collect();
        if guards.iter().any(|field| !field.is_ready()) {
            return out;
        }
        let stats = voxel_core::destruction::FieldStorage::measure(
            guards.iter().filter_map(|field| field.volume()),
        );
        out.set("templates", stats.templates as i64);
        out.set("logical_bytes", stats.logical_bytes as i64);
        out.set("dense_bytes", stats.dense_bytes as i64);
        out.set("index_bytes", stats.index_bytes as i64);
        out.set("block_bytes", stats.block_bytes as i64);
        out.set("table_bytes", stats.table_bytes as i64);
        out.set("edit_bytes", stats.edit_bytes as i64);
        out.set("pages", stats.pages as i64);
        out
    }

    /// Cache anchor paths for repeated edits of this prepared field.
    #[func]
    fn set_incremental_support(&mut self, enabled: bool) -> bool {
        self.configure_support(enabled, Volume::set_incremental_support)
    }

    /// Bound repair work and fall back to the full support scan.
    #[func]
    fn set_adaptive_support(&mut self, enabled: bool) -> bool {
        self.configure_support(enabled, Volume::set_adaptive_support)
    }

    /// Resolve six-connected support through tile components.
    #[func]
    fn set_hierarchical_support(&mut self, enabled: bool) -> bool {
        self.configure_support(enabled, Volume::set_hierarchical_support)
    }

    /// Share a convex box partition between connectivity and collision.
    #[func]
    fn set_block_support(&mut self, enabled: bool) -> bool {
        self.configure_support(enabled, Volume::set_block_support)
    }

    fn configure_support(&mut self, enabled: bool, configure: fn(&mut Volume, bool)) -> bool {
        if self.pending.is_some() {
            return self.fail("volume already busy");
        }
        let Some(output) = &mut self.current else {
            return self.fail("missing field");
        };
        configure(&mut output.volume, enabled);
        true
    }

    #[func]
    fn stats(&self) -> VarDictionary {
        let mut out = VarDictionary::new();
        out.set("prepare_us", self.prepare_us);
        out.set("mesh_us", self.mesh_us);
        out.set("prepare_wait_us", self.prepare_wait_us);
        out.set("mesh_wait_us", self.mesh_wait_us);
        out.set("cache_hit", self.cache_hit);
        if let Some(output) = &self.current {
            out.set("impact_pieces", output.impact_pieces as i64);
            out.set("impact_samples", output.impact_samples as i64);
            out.set("embedded_samples", output.embedded_samples as i64);
            out.set("support_ns", output.support_ns);
            if let Some(cells) = output.volume.shared_blocks() {
                out.set("shared_blocks", cells.len() as i64);
            }
            if let Some(work) = output.volume.support_work() {
                if let Some(reason) = work.fallback {
                    out.set("support_fallback", reason);
                }
                out.set("support_cold", work.cold);
                out.set("support_flips", work.flips as i64);
                out.set("support_affected", work.affected as i64);
                out.set("support_checks", work.neighbour_checks as i64);
                out.set("support_detached", work.detached as i64);
                out.set("support_bytes", work.parent_bytes as i64);
            }
            out.set("ground_lod", output.ground_lod.map_or(-1, |lod| lod as i64));
            let cached = output.cached();
            out.set("publication_derivatives", cached.is_some());
            out.set(
                "publication_mass",
                cached.is_some_and(|cache| cache.body.is_some()),
            );
        }
        if let Some(v) = self.volume() {
            let s = v.size();
            out.set("size", Vector3i::new(s.x, s.y, s.z));
            out.set("dirty", v.dirty_count() as i64);
            out.set("element_samples", v.element_count() as i64);
            out.set("fragment", v.is_fragment());
        }
        out
    }

    #[func]
    #[allow(clippy::too_many_arguments)]
    fn edit(
        &mut self,
        operation: i32,
        shape: i32,
        center: Vector3,
        extent: Vector3,
        end: Vector3,
        material: i32,
        stamp: Option<Gd<Mesh>>,
    ) -> i64 {
        let result = (|| -> Result<usize, &'static str> {
            if !self.is_ready() {
                return Err("volume unavailable");
            }
            let mesh;
            // A sheet of a stamp takes the thickness of the field it edits.
            let pitch = self
                .current
                .as_ref()
                .map_or(0.0, |out| out.volume.blueprint().pitch());
            let brush = match shape {
                0 => Brush::Sphere(extent.x),
                1 => Brush::Box(core(extent)),
                2 => Brush::Capsule {
                    end: core(end),
                    radius: extent.x,
                },
                3 => {
                    mesh = Arc::new(SourceMesh::new(extract(
                        &stamp.ok_or("missing mesh stamp")?,
                        extent,
                    )?)?)
                    .solid_for(pitch)?;
                    Brush::Stamp(&mesh)
                }
                _ => return Err("invalid brush shape"),
            };
            let volume = &mut self.current.as_mut().ok_or("missing field")?.volume;
            let id = || u8::try_from(material).map_err(|_| "invalid material");
            let center = core(center);
            match operation {
                0 => volume.edit(center, brush, Operation::Cut),
                1 => volume.edit(center, brush, Operation::Build(id()?)),
                2 => volume.edit(center, brush, Operation::Restore),
                3 | 4 => volume.expose(
                    center,
                    brush,
                    id()?,
                    if operation == 3 {
                        Exposure::Heat
                    } else {
                        Exposure::Water
                    },
                ),
                5 => volume.edit(center, brush, Operation::BurnChar(id()?)),
                _ => Err("invalid brush operation"),
            }
        })();
        match result {
            Ok(n) => {
                if n != 0 {
                    if let Some(current) = &mut self.current {
                        current.derivatives = None;
                    }
                    self.staged_publication = None;
                }
                self.error.clear();
                n as i64
            }
            Err(message) => {
                self.fail(message);
                -1
            }
        }
    }

    /// Capture resident terrain for one structural rebuild. The caller
    /// provides the volume-to-terrain transform in terrain voxel units.
    #[func]
    fn stage_ground(
        &mut self,
        terrain: Gd<crate::lod_terrain::VoxelLodTerrainGD>,
        model_to_terrain: Transform3D,
    ) -> bool {
        self.ground = None;
        if !self.is_ready() || self.has_pending_output() {
            return self.fail("drain volume before sampling terrain");
        }
        let Some(volume) = self.volume() else {
            return self.fail("missing field");
        };
        let Some(view) = terrain.bind().core().map(|terrain| terrain.data()) else {
            return self.fail("terrain not ready");
        };
        match GroundContact::capture(
            volume,
            crate::voxel_tool::to_core_transform(model_to_terrain),
            &view,
        ) {
            Ok(contact) => {
                self.ground = Some(contact);
                self.error.clear();
                true
            }
            Err(error) => self.fail(error),
        }
    }

    /// 1 when the captured surface and active collision agree, 0 while
    /// collision is catching up, -1 if the owner must take a new snapshot.
    #[func]
    fn ground_status(&self, terrain: Gd<crate::lod_terrain::VoxelLodTerrainGD>) -> i32 {
        let Some(stamp) = self
            .ground
            .as_ref()
            .map(|(_, stamp)| stamp)
            .or(self.pending_ground.as_ref())
        else {
            return -1;
        };
        let terrain = terrain.bind();
        if !stamp.is_current()
            || terrain
                .core()
                .is_none_or(|core| !stamp.belongs_to(&core.data()))
        {
            return -1;
        }
        i32::from(terrain.ground_collision_ready(stamp))
    }

    /// A negative result means that the finest collision surface is unavailable.
    #[func]
    fn ground_anchors(&self, terrain: Gd<crate::lod_terrain::VoxelLodTerrainGD>) -> i64 {
        if !self.is_ready() || self.ground_status(terrain) != 1 {
            return -1;
        }
        self.ground
            .as_ref()
            .filter(|(g, _)| g.lod() == 0)
            .and_then(|(g, _)| g.anchored_samples(self.volume()?))
            .map_or(-1, |n| n as i64)
    }

    #[func]
    fn breach_rows(&self, centre_above_floor: f32) -> PackedVector3Array {
        self.volume()
            .filter(|_| self.is_ready())
            .and_then(|v| v.breach_rows(centre_above_floor))
            .map(|rows| rows.into_iter().map(gd).collect())
            .unwrap_or_default()
    }

    /// Advance a closed water grid. See flood::grid_step for channel order.
    #[func]
    fn water_grid_step(
        width: i32,
        pitch: f32,
        water: PackedInt64Array,
        field: PackedFloat32Array,
        seconds: f32,
    ) -> VarDictionary {
        let step = voxel_core::destruction::flood::grid_step(
            width as usize,
            pitch,
            water.as_slice(),
            field.as_slice(),
            seconds,
        );
        Self::water_result(step)
    }

    /// Advance the same grid with optional 2x2 pooling and pinned cells.
    #[func]
    fn water_adaptive_grid_step(
        width: i32,
        pitch: f32,
        water: PackedInt64Array,
        field: PackedFloat32Array,
        seconds: f32,
        detail: PackedByteArray,
    ) -> VarDictionary {
        let Some((step, layout)) = voxel_core::destruction::flood::adaptive_grid_step(
            width as usize,
            pitch,
            water.as_slice(),
            field.as_slice(),
            seconds,
            detail.as_slice(),
        ) else {
            return VarDictionary::new();
        };
        let mut out = Self::water_result(Some(step));
        out.set("detail", &PackedByteArray::from(layout.as_slice()));
        out
    }

    fn water_result(step: Option<voxel_core::destruction::flood::GridStep>) -> VarDictionary {
        let mut out = VarDictionary::new();
        if let Some(step) = step {
            out.set("water", &PackedInt64Array::from(step.water.as_slice()));
            out.set("field", &PackedFloat32Array::from(step.field.as_slice()));
            out.set("flux", &PackedInt64Array::from(step.flux.as_slice()));
            out.set(
                "surface",
                &PackedFloat32Array::from(step.surface.as_slice()),
            );
        }
        out
    }

    /// Advance short flights and pack one billboard instance per surviving parcel.
    #[func]
    fn water_flight_step(
        width: i32,
        pitch: f32,
        water: PackedInt64Array,
        field: PackedFloat32Array,
        particles: PackedFloat32Array,
        foam: PackedFloat32Array,
        seconds: f32,
    ) -> VarDictionary {
        Self::flight_result(width, pitch, water, field, particles, foam, seconds, None)
    }

    /// Merge coherent parcels and divide strong rebounds within the slot budget.
    #[allow(clippy::too_many_arguments)]
    #[func]
    fn water_adaptive_step(
        width: i32,
        pitch: f32,
        water: PackedInt64Array,
        field: PackedFloat32Array,
        particles: PackedFloat32Array,
        foam: PackedFloat32Array,
        seconds: f32,
        budget: i32,
    ) -> VarDictionary {
        Self::flight_result(
            width,
            pitch,
            water,
            field,
            particles,
            foam,
            seconds,
            Some(budget as usize),
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn flight_result(
        width: i32,
        pitch: f32,
        water: PackedInt64Array,
        field: PackedFloat32Array,
        particles: PackedFloat32Array,
        foam: PackedFloat32Array,
        seconds: f32,
        budget: Option<usize>,
    ) -> VarDictionary {
        use voxel_core::destruction::flight;
        let mut out = VarDictionary::new();
        let Some(r) = flight::advance_with_budget(
            width as usize,
            pitch,
            water.as_slice(),
            field.as_slice(),
            particles.as_slice(),
            foam.as_slice(),
            seconds,
            budget,
        ) else {
            return out;
        };
        let mut render = PackedFloat32Array::new();
        render.resize(r.airborne.len() * 2);
        for (p, m) in r
            .airborne
            .chunks_exact(flight::STRIDE)
            .zip(render.as_mut_slice().chunks_exact_mut(16))
        {
            m.copy_from_slice(&[
                1., 0., 0., p[0], 0., 1., 0., p[1], 0., 0., 1., p[2], p[3], p[4], p[5], p[7],
            ]);
        }
        out.set("instances", &render);
        out.set(
            "particles",
            &PackedFloat32Array::from(r.airborne.as_slice()),
        );
        out.set("foam", &PackedFloat32Array::from(r.foam.as_slice()));
        out.set("field", &PackedFloat32Array::from(r.field.as_slice()));
        out.set("water", &PackedInt64Array::from(r.water.as_slice()));
        out.set("landed", &PackedInt64Array::from(r.landed.as_slice()));
        out.set("merged", r.merged as i64);
        out.set("split", r.split as i64);
        out.set("deferred", r.deferred as i64);
        out.set("flying", &PackedInt64Array::from(r.flying.as_slice()));
        out
    }

    /// One force per immersed sample plus the grid with drag feedback.
    #[func]
    fn water_debris_forces(
        width: i32,
        pitch: f32,
        water: PackedInt64Array,
        mut field: PackedFloat32Array,
        samples: PackedFloat32Array,
        seconds: f32,
    ) -> VarDictionary {
        let mut result = VarDictionary::new();
        if let Some(forces) = voxel_core::destruction::flood::couple_debris(
            width as usize,
            pitch,
            water.as_slice(),
            field.as_mut_slice(),
            samples.as_slice(),
            seconds,
        ) {
            result.set("forces", &PackedFloat32Array::from(forces.as_slice()));
            result.set("field", &field);
        }
        result
    }

    /// The empty array reports invalid inputs. Zero flow is a valid result.
    #[func]
    fn water_transfer_ml(
        rows: PackedVector3Array,
        areas: Vector2,
        water: PackedInt64Array,
        seconds: f64,
    ) -> PackedInt64Array {
        let Ok(volumes) = water.as_slice().try_into() else {
            return PackedInt64Array::new();
        };
        if rows.len() > 512 {
            return PackedInt64Array::new();
        }
        let strips: Vec<_> = rows.as_slice().iter().copied().map(core).collect();
        voxel_core::destruction::flood::transfer_ml(
            &strips,
            [areas.x.into(), areas.y.into()],
            volumes,
            seconds,
        )
        .into_iter()
        .collect()
    }

    /// Prepare the owner's archive and fragment collision derivatives with
    /// the next structural rebuild. Only detached, unchanged whole pieces
    /// may retain their authored visual in place of generated fragment tiles.
    #[func]
    fn stage_publication(
        &mut self,
        authored_release: bool,
        shape_budget: i32,
        substrate: i32,
        density: f32,
        skin: f64,
    ) -> bool {
        self.staged_publication = None;
        if !self.is_ready() || self.has_pending_output() {
            return self.fail("drain volume before staging publication");
        }
        if !skin.is_finite() || skin < 0.0 {
            return self.fail("invalid publication contact skin");
        }
        let Some(volume) = self.volume() else {
            return self.fail("missing field");
        };
        self.staged_publication = Some(PublicationRequest {
            revision: volume.revision(),
            authored_release,
            budget: shape_budget.clamp(1, 256) as usize,
            substrate,
            density,
            skin: skin.min(0.08),
        });
        self.error.clear();
        true
    }

    #[func]
    fn rebuild(
        &mut self,
        threaded: bool,
        support_faces: i32,
        max_fragments: i32,
        min_samples: i32,
        anchors: VarArray,
    ) -> bool {
        self.rebuild_field(
            threaded,
            support_faces,
            max_fragments,
            min_samples,
            anchors,
            None,
        )
    }

    #[func]
    fn set_simplify_cuts(&mut self, enabled: bool) -> bool {
        if self.pending.is_some() || self.has_pending_output() {
            return self.fail("drain volume before changing cut geometry");
        }
        let Some(output) = &mut self.current else {
            return self.fail("missing field");
        };
        let revision = output.volume.revision();
        output.volume.set_simplify_cuts(enabled);
        if revision != output.volume.revision() {
            output.derivatives = None;
            self.staged_publication = None;
        }
        self.error.clear();
        true
    }

    /// The closed profile is in model metres. A negative seed selects
    /// the oblique split. Otherwise use connected Voronoi pieces.
    #[func]
    #[allow(clippy::too_many_arguments)]
    fn rebuild_slice(
        &mut self,
        contour: PackedVector3Array,
        half_depth: f32,
        pieces: i32,
        threaded: bool,
        support_faces: i32,
        max_fragments: i32,
        min_samples: i32,
        anchors: VarArray,
        #[opt(default = -1)] voronoi_seed: i64,
    ) -> bool {
        if !(3..=64).contains(&contour.len())
            || !(1..=16).contains(&pieces)
            || min_samples < 1
            || !(-1..=i64::from(u32::MAX)).contains(&voronoi_seed)
            || self.has_pending_output()
        {
            return self.fail("invalid slice settings or undrained volume");
        }
        let hit = Impact::Slice {
            points: contour.as_slice().iter().copied().map(core).collect(),
            half_depth,
            pieces: pieces as usize,
            seed: u32::try_from(voronoi_seed).ok(),
        };
        self.rebuild_field(
            threaded,
            support_faces,
            max_fragments,
            min_samples,
            anchors,
            Some(hit),
        )
    }

    /// Fracture the contact region before testing the surviving supports.
    /// Drain the struck pieces first, then any additional unsupported islands.
    #[func]
    #[allow(clippy::too_many_arguments)]
    fn rebuild_impact(
        &mut self,
        center: Vector3,
        end: Vector3,
        radius: f32,
        pieces: i32,
        threaded: bool,
        support_faces: i32,
        max_fragments: i32,
        min_samples: i32,
        anchors: VarArray,
        #[opt(default = 0)] pattern_seed: i64,
        #[opt(default = 0)] substrate: i32,
    ) -> bool {
        let pattern = if pattern_seed == 0 {
            None
        } else {
            let (Ok(seed), Ok(id)) = (u32::try_from(pattern_seed), u8::try_from(substrate)) else {
                return self.fail("invalid impact pattern");
            };
            Some((seed, id))
        };
        let hit = Impact::Contact {
            pattern,
            center: core(center),
            end: core(end),
            radius,
            pieces: pieces as usize,
        };
        self.rebuild_field(
            threaded,
            support_faces,
            max_fragments,
            min_samples,
            anchors,
            Some(hit),
        )
    }

    #[func]
    #[allow(clippy::too_many_arguments)]
    fn rebuild_overload(
        &mut self,
        material: i32,
        density: f32,
        carried_kg: f32,
        threaded: bool,
        support_faces: i32,
        max_fragments: i32,
        min_samples: i32,
        anchors: VarArray,
        #[opt(default = 0)] pattern_seed: i64,
        #[opt(default = Vector3::ZERO)] point: Vector3,
    ) -> bool {
        let Ok(seed) = u32::try_from(pattern_seed) else {
            return self.fail("invalid fracture seed");
        };
        if Catalogue::coast()
            .ok()
            .and_then(|table| table.material(material))
            .is_none()
        {
            self.staged_publication = None;
            return self.fail("invalid structural material");
        };
        let request = Impact::Overload {
            section: (seed != 0).then(|| (core(point), seed)),
            density,
            material,
            carried_kg,
        };
        self.rebuild_field(
            threaded,
            support_faces,
            max_fragments,
            min_samples,
            anchors,
            Some(request),
        )
    }

    #[func]
    fn tiles_left(&self) -> i64 {
        self.current.as_ref().map_or(0, |o| o.tiles.len() as i64)
    }
    #[func]
    fn take_tiles(
        &mut self,
        limit: i32,
        #[opt(default = false)] collision: bool,
        #[opt(default = false)] reduce_planar: bool,
        #[opt(default = false)] defer_cuts: bool,
        #[opt(default = false)] adaptive_cuts: bool,
    ) -> VarArray {
        let mut out = VarArray::new();
        if self.pending.is_some() {
            return out;
        }
        if let Some(state) = &mut self.current {
            for _ in 0..limit {
                let Some(tile) = state.tiles.pop_front_published() else {
                    break;
                };
                out.push(&upload(&tile, collision, reduce_planar).to_variant());
                if defer_cuts {
                    let reduction = state.reduction.get_or_insert_with(|| {
                        Box::new(Reduction {
                            revision: state.volume.revision(),
                            batch: CutBatch::default(),
                            pending: None,
                            ready: PendingTiles::default(),
                            worker_us: 0,
                        })
                    });
                    if adaptive_cuts {
                        reduction.batch.retain_adaptive(tile, state.volume.mode());
                    } else {
                        reduction.batch.retain(tile);
                    }
                }
            }
        }
        out
    }
    /// Pump after the edit burst. Never occupies the structural job slot.
    /// A missing or invalidated batch has no visual replacements.
    #[func]
    fn reduce_cuts(&mut self, limit: i32, #[opt(default = 0)] budget_us: i64) -> VarDictionary {
        let started = Instant::now();
        let mut result = VarDictionary::new();
        let mut tiles = VarArray::new();
        result.set("tiles", &tiles);
        result.set("done", true);
        result.set("worker_us", 0i64);
        result.set("bytes", 0i64);
        result.set("failed", false);
        if self.pending.is_some() || self.has_pending_output() || limit <= 0 || budget_us < 0 {
            result.set("failed", true);
            return result;
        }
        let Some(state) = self.current.as_mut() else {
            return result;
        };
        let Some(mut job) = state.reduction.take() else {
            return result;
        };
        if job.revision != state.volume.revision() {
            return result;
        }
        if job.batch.bytes() > 0 && job.pending.is_none() && job.ready.is_empty() {
            let bytes = job.batch.bytes();
            if with_workers(|pool| job.dispatch(pool)).is_err() {
                state.reduction = Some(job);
                result.set("done", false);
                result.set("failed", true);
                return result;
            }
            result.set("bytes", bytes as i64);
        }
        if let Some(ticket) = job.pending.take() {
            match ticket.try_recv() {
                Ok((ready, us)) => {
                    job.ready = ready;
                    job.worker_us = us;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    job.pending = Some(ticket);
                    state.reduction = Some(job);
                    result.set("done", false);
                    return result;
                }
                Err(_) => {
                    result.set("failed", true);
                    return result;
                }
            }
        }
        // Upload is indivisible. Always allow one tile for progress, then
        // reserve the last upload duration before starting another.
        let mut last_us = 0;
        for i in 0..limit {
            if budget_us > 0
                && i > 0
                && started.elapsed().as_micros() + last_us >= budget_us as u128
            {
                break;
            }
            let Some(tile) = job.ready.pop_front_published() else {
                break;
            };
            let upload_start = Instant::now();
            tiles.push(&upload(&tile, false, false).to_variant());
            last_us = upload_start.elapsed().as_micros();
        }
        if job.ready.is_empty() && job.batch.bytes() == 0 {
            result.set("worker_us", job.worker_us);
        } else {
            result.set("done", false);
            state.reduction = Some(job);
        }
        result
    }

    #[func]
    fn take_fragments(&mut self) -> VarArray {
        let mut out = VarArray::new();
        if self.pending.is_some() {
            return out;
        }
        if let Some(state) = &mut self.current {
            for part in state.fragments.drain(..) {
                out.push(&Self::from_output(part).to_variant());
            }
        }
        out
    }

    #[func]
    fn material_at(&self, point: Vector3, substrate: i32) -> i32 {
        self.volume()
            .and_then(|v| v.material_at(core(point), u8::try_from(substrate).ok()?))
            .map_or(0, i32::from)
    }

    #[func]
    fn impact_response(
        material: i32,
        mass_kg: f32,
        closing_m_s: f32,
        limit_m: f32,
    ) -> VarDictionary {
        let mut out = VarDictionary::new();
        if let Some(hit) = Catalogue::coast()
            .ok()
            .and_then(|table| table.material(material))
            .and_then(|profile| profile.response(mass_kg, closing_m_s, limit_m))
        {
            out.set("energy_j", hit.energy_j);
            out.set("momentum", hit.momentum);
            out.set("radius", hit.radius);
            out.set("depth", hit.depth);
            out.set("pieces", hit.pieces);
        }
        out
    }

    #[func]
    fn load_ratio(&self, material: i32, density: f32, carried_kg: f32) -> f32 {
        self.volume()
            .and_then(|volume| {
                volume
                    .material_load_ratio(material, density, carried_kg)
                    .ok()
            })
            .unwrap_or(-1.)
    }

    /// Central tensor, principal moments and principal-to-model rotation.
    #[func]
    fn mass_frame(
        &mut self,
        material: i32,
        density: f32,
        #[opt(default = true)] cached: bool,
    ) -> VarDictionary {
        let mut out = VarDictionary::new();
        if self.pending.is_some() {
            return out;
        }
        if let Some(frame) = self
            .current
            .as_mut()
            .and_then(|o| o.volume.mass_frame(material, density, cached))
        {
            let basis = |[a, b, c]: [Vector3f; 3]| Basis::from_rows(gd(a), gd(b), gd(c));
            out.set("mass_kg", frame.mass_kg);
            out.set("center", gd(frame.center));
            out.set("tensor", basis(frame.tensor));
            out.set("axes", basis(frame.axes));
            out.set("principal", gd(frame.principal));
            out.set("scanned", frame.scanned_samples as i64);
            out.set("cache_bytes", frame.cached_bytes as i64);
        }
        out
    }

    /// Relative mass and centroid for an edited structural member.
    #[func]
    fn mass_center(&self, material: i32) -> Vector4 {
        self.volume()
            .and_then(|v| v.material_mass_properties(material, 1.))
            .map_or(Vector4::ZERO, |m| {
                Vector4::new(m.center.x, m.center.y, m.center.z, m.mass_kg)
            })
    }

    /// The binding only marshals patch coordinates and forces.
    #[func]
    fn bearing_reactions(
        members: PackedVector4Array,
        links: PackedInt32Array,
        patches: PackedVector4Array,
    ) -> PackedVector4Array {
        let Some((bodies, bed)) = bearings(&members, &links, &patches) else {
            return PackedVector4Array::new();
        };
        bearing_loads(&bodies, &bed)
            .map(|loads| {
                loads
                    .into_iter()
                    .map(|v| Vector4::new(v.point.x, v.point.y, v.point.z, v.kg))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// For each member how far its weight, with all it carries, lies outside
    /// the area its patches span, seen from above. `corners` holds the two
    /// ends of the box of each patch. A member without a patch gives -1. One
    /// past its limit falls, and what is under it no longer carries it.
    #[func]
    fn overhangs(
        members: PackedVector4Array,
        links: PackedInt32Array,
        patches: PackedVector4Array,
        corners: PackedVector3Array,
        limits: PackedFloat32Array,
    ) -> PackedFloat32Array {
        let Some((bodies, bed)) = bearings(&members, &links, &patches) else {
            return PackedFloat32Array::new();
        };
        let seats: Vec<_> = corners
            .as_slice()
            .chunks_exact(2)
            .map(|ends| (core(ends[0]), core(ends[1])))
            .collect();
        overhangs(&bodies, &bed, &seats, limits.as_slice())
            .map(|all| all.into_iter().map(|d| d.unwrap_or(-1.)).collect())
            .unwrap_or_default()
    }

    /// Seats store world centroids and areas. Loads store world points and kg.
    #[func]
    fn span_reactions(
        seats: PackedVector4Array,
        materials: Vector2i,
        loads: PackedVector4Array,
    ) -> VarDictionary {
        let mut out = VarDictionary::new();
        if seats.len() != 2 || loads.len() > MAX_SUPPORT_NODES {
            return out;
        }
        let seat = |index: usize, id: i32| {
            let v = seats.as_slice()[index];
            Some(Seat {
                point: Vector3f::new(v.x, v.y, v.z),
                area: v.w,
                capacity_pa: voxel_core::destruction::damage::Material::from_id(id)?.capacity_pa,
            })
        };
        let (Some(a), Some(b)) = (seat(0, materials.x), seat(1, materials.y)) else {
            return out;
        };
        let applied: Vec<_> = loads
            .as_slice()
            .iter()
            .map(|p| Load {
                point: Vector3f::new(p.x, p.y, p.z),
                kg: p.w,
            })
            .collect();
        if let Ok(result) = span_response([a, b], &applied) {
            out.set(
                "forces_n",
                &PackedFloat64Array::from(result.forces_n.as_slice()),
            );
            out.set(
                "pressure_pa",
                &PackedFloat64Array::from(result.pressure_pa.as_slice()),
            );
            out.set(
                "overloaded",
                Vector2i::new(
                    i32::from(result.overloaded[0]),
                    i32::from(result.overloaded[1]),
                ),
            );
            out.set("unbalanced_nm", result.unbalanced_nm);
        }
        out
    }

    /// Evaluate one landing of a uniform span. Each seam is (local X, remaining strength).
    #[func]
    fn landing_joints(
        material: i32,
        size: Vector3,
        mass_kg: f64,
        bearings: Vector2,
        speeds: Vector2,
        joints: PackedVector2Array,
    ) -> VarDictionary {
        use voxel_core::destruction::landing::{landing, MAX_JOINTS};
        let mut out = VarDictionary::new();
        if joints.len() > MAX_JOINTS {
            return out;
        }
        let pair = |v: Vector2| [f64::from(v.x), f64::from(v.y)];
        let seams: Vec<_> = joints.as_slice().iter().copied().map(pair).collect();
        if let Ok(s) = landing(
            material,
            [size.x.into(), size.y.into(), size.z.into()],
            mass_kg,
            pair(bearings),
            pair(speeds),
            &seams,
        ) {
            out.set("work_j", s.work_j);
            out.set(
                "reactions_n",
                &PackedFloat64Array::from(s.reactions_n.as_slice()),
            );
            out.set(
                "moments_nm",
                &PackedFloat64Array::from(s.moments_nm.as_slice()),
            );
            out.set(
                "capacities_nm",
                &PackedFloat64Array::from(s.capacities_nm.as_slice()),
            );
            out.set("peak", s.peak as i64);
            out.set("failed", s.failed.map_or(-1, |i| i as i64));
        }
        out
    }

    /// Props are local X coordinates. Applied loads are (local X, kg).
    #[func]
    fn beam_stress(
        &self,
        material: i32,
        props: PackedFloat32Array,
        loads: PackedVector2Array,
    ) -> VarDictionary {
        let mut out = VarDictionary::new();
        if props.len() > 2 || loads.len() > voxel_core::destruction::beam::MAX_LOADS {
            return out;
        }
        let props: Vec<_> = props.as_slice().iter().map(|&x| f64::from(x)).collect();
        let loads: Vec<_> = loads
            .as_slice()
            .iter()
            .map(|p| (f64::from(p.x), f64::from(p.y)))
            .collect();
        if let Some(s) = self
            .volume()
            .and_then(|v| v.beam_stress(material, &props, &loads).ok())
        {
            out.set("mass_kg", s.mass_kg);
            out.set("root_n", s.root_n);
            out.set("root_nm", s.root_nm);
            out.set("props_n", &PackedFloat64Array::from(s.props_n.as_slice()));
            out.set("first_x", s.first_x);
            out.set("pitch", s.pitch);
            out.set("ratios", &PackedFloat32Array::from(s.ratios.as_slice()));
            out.set("peak", s.peak as i64);
        }
        out
    }

    #[func]
    fn section_stress(
        &self,
        material: i32,
        density: f32,
        carried_kg: f32,
        point: Vector3,
    ) -> VarDictionary {
        let mut out = VarDictionary::new();
        if let Some(s) = self.volume().and_then(|v| {
            v.section_stress(
                material,
                density,
                Load {
                    kg: carried_kg,
                    point: core(point),
                },
            )
            .ok()
        }) {
            out.set("ratio", s.ratio);
            out.set("compression", s.compression);
            out.set("moment_nm", s.moment_nm);
            out.set("above_kg", s.above_kg);
            out.set("center", gd(s.center));
            out.set("direction", gd(s.direction));
            out.set("row", s.row);
        }
        out
    }

    #[func]
    fn carried_loads(masses: PackedFloat32Array, links: PackedInt32Array) -> PackedFloat32Array {
        if !links.len().is_multiple_of(2)
            || links.len() / 2 > voxel_core::destruction::support::MAX_SUPPORT_LINKS
        {
            return PackedFloat32Array::new();
        }
        let pairs: Vec<_> = links
            .as_slice()
            .chunks_exact(2)
            .map(|pair| (pair[0] as usize, pair[1] as usize))
            .collect();
        carried_masses(masses.as_slice(), &pairs)
            .map(|kg| PackedFloat32Array::from(kg.as_slice()))
            .unwrap_or_default()
    }

    #[func]
    fn matches_source(&self) -> bool {
        self.current.as_ref().is_some_and(|output| {
            output.cached().map_or_else(
                || output.volume.matches_source(),
                |cache| cache.matches_source,
            )
        })
    }

    #[func]
    fn attachment_distances(&self, points: PackedVector3Array) -> PackedFloat32Array {
        let Some(volume) = self.volume() else {
            return PackedFloat32Array::new();
        };
        if points.len() > 4096 {
            return PackedFloat32Array::new();
        }
        points
            .as_slice()
            .iter()
            .map(|&p| volume.attachment_distance(core(p)).unwrap_or(f32::INFINITY))
            .collect()
    }

    #[func]
    fn relative_mass(&self, substrate: i32) -> f32 {
        self.volume()
            .and_then(|v| v.relative_mass(substrate))
            .unwrap_or(-1.0)
    }

    #[func]
    fn material_density_scale(material: i32) -> f32 {
        Catalogue::coast()
            .ok()
            .and_then(|table| table.density_scale(material))
            .unwrap_or(1.0)
    }

    #[func]
    fn mass_boxes(
        &self,
        #[opt(default = 32)] budget: i32,
        #[opt(default = false)] prefer_hull: bool,
        #[opt(default = 0)] substrate: i32,
        #[opt(default = 1600.0)] density: f32,
        #[opt(default = 0.0)] contact_skin: f32,
    ) -> VarDictionary {
        let mut out = VarDictionary::new();
        let Some(current) = &self.current else {
            return out;
        };
        let request = MassRequest {
            budget: budget.clamp(1, 256) as usize,
            prefer_hull,
            substrate,
            density,
            skin: contact_skin,
        };
        let computed;
        let shape = match current
            .cached()
            .and_then(|cache| cache.body.as_ref())
            .filter(|(stored, _)| *stored == request)
        {
            Some((_, shape)) => shape,
            None => {
                computed = request.derive(&current.volume);
                &computed
            }
        };
        if !shape.impact_hull.is_empty() {
            let points: PackedVector3Array = shape.impact_hull.iter().copied().map(gd).collect();
            out.set("hull", &points);
        }
        if !shape.source_hull.is_empty() {
            let points: PackedVector3Array = shape.source_hull.iter().copied().map(gd).collect();
            out.set("source_hull", &points);
        }
        if let Some(mass) = &shape.mass {
            out.set("mass_kg", mass.mass_kg);
            out.set("mass_center", gd(mass.center));
            out.set("mass_inertia", gd(mass.inertia));
        }
        Self::write_boxes(out, &shape.props)
    }

    #[func]
    fn cut_boxes(&self, budget: i32, skin: f32) -> VarDictionary {
        let Some(props) = self
            .volume()
            .and_then(|v| v.cut_boxes(budget as usize, skin))
        else {
            return VarDictionary::new();
        };
        Self::write_boxes(VarDictionary::new(), &props)
    }
    #[func]
    fn delta(&self) -> PackedByteArray {
        if self.pending.is_some() {
            return PackedByteArray::new();
        }
        let Some(current) = &self.current else {
            return PackedByteArray::new();
        };
        if let Some(cache) = current.cached() {
            return PackedByteArray::from(cache.delta.as_slice());
        }
        PackedByteArray::from(current.volume.delta().as_slice())
    }
    /// The same padded text as Marshalls.raw_to_base64(delta()). Staged
    /// publications have already encoded their bytes on a Rust worker.
    #[func]
    fn delta_base64(&mut self) -> GString {
        if self.pending.is_some() {
            return GString::new();
        }
        let Some(current) = &mut self.current else {
            return GString::new();
        };
        let text = if let Some(cache) = current.cached() {
            cache.encoded.as_deref().map_or_else(
                || snapshot_text(&STANDARD.encode(&cache.delta)),
                snapshot_text,
            )
        } else {
            snapshot_text(&STANDARD.encode(current.volume.delta()))
        };
        // The script keeps the string. Drop the transport buffer when the
        // publication is uniquely owned, retaining the original binary API.
        if let Some(cache) = current.derivatives.as_mut().and_then(Arc::get_mut) {
            cache.encoded = None;
        }
        text
    }

    /// Validate the stored changes before loading a model. Returns -1 on
    /// invalid data or the wrong record kind. Restoration also checks identity.
    #[func]
    fn delta_mode(bytes: PackedByteArray, fragment: bool) -> i32 {
        let Ok(table) = Catalogue::coast() else {
            return -1;
        };
        voxel_core::destruction::archive::delta_mode_with_catalogue(
            bytes.as_slice(),
            fragment,
            &table,
        )
        .map_or(-1, |mode| i32::from(mode == Mode::Cubes))
    }
    #[func]
    fn prepared_data(&self) -> PackedByteArray {
        self.volume()
            .map(|v| PackedByteArray::from(v.blueprint().prepared_data().as_slice()))
            .unwrap_or_default()
    }
    #[func]
    fn fork_edit(&self) -> Option<Gd<Self>> {
        if !self.is_ready() {
            return None;
        }
        self.current.as_ref().map(|current| {
            let mut output = Output::new(current.volume.clone());
            output.derivatives = current.derivatives.clone();
            Self::from_output(output)
        })
    }
    #[func]
    fn fork_delta(&self, bytes: PackedByteArray) -> Option<Gd<Self>> {
        let volume = self.volume()?;
        match volume.fork_delta(bytes.as_slice()) {
            Ok(v) => Some(Self::from_output(Output::new(v))),
            // Said here, where a log keeps it: this method makes no volume
            // whose `error_message()` could carry it.
            Err(error) => {
                godot_error!("RivenVolume.fork_delta: {error}");
                None
            }
        }
    }
    #[func]
    fn restore_delta(&mut self, bytes: PackedByteArray) -> bool {
        if self.pending.is_some() || self.has_pending_output() {
            return self.fail("volume busy or results not drained");
        }
        let Some(v) = self.volume() else {
            return self.fail("missing field");
        };
        self.publish(v.fork_delta(bytes.as_slice()).map(Output::new))
    }
    #[func]
    fn contact_waves(
        node_count: i32,
        foundations: PackedInt32Array,
        before: PackedInt32Array,
        absent_before: PackedInt32Array,
        after: PackedInt32Array,
        absent_after: PackedInt32Array,
    ) -> VarDictionary {
        let mut out = VarDictionary::new();
        let (Some(old), Some(new)) = (support_edges(before), support_edges(after)) else {
            return out;
        };
        if let Ok(change) = contact_change(
            node_count as usize,
            &support_nodes(foundations),
            &old,
            &support_nodes(absent_before),
            &new,
            &support_nodes(absent_after),
        ) {
            out.set("collapse", &support_arrays(change.collapse));
            out.set("released", &support_arrays(change.released));
        }
        out
    }

    #[func]
    fn support_waves(
        node_count: i32,
        foundations: PackedInt32Array,
        links: PackedInt32Array,
        removed: PackedInt32Array,
    ) -> VarArray {
        let Some(pairs) = support_edges(links) else {
            return VarArray::new();
        };
        SupportLayout::new(node_count as usize, &pairs)
            .and_then(|layout| layout.analyze(&support_nodes(foundations), &support_nodes(removed)))
            .map(|graph| support_arrays(graph.collapse))
            .unwrap_or_default()
    }
}

fn support_nodes(input: PackedInt32Array) -> Vec<usize> {
    input.as_slice().iter().map(|&i| i as usize).collect()
}

fn support_edges(input: PackedInt32Array) -> Option<Vec<(usize, usize)>> {
    if !input.len().is_multiple_of(2) || input.len() / 2 > MAX_SUPPORT_LINKS {
        return None;
    }
    Some(
        input
            .as_slice()
            .chunks_exact(2)
            .map(|p| (p[0] as usize, p[1] as usize))
            .collect(),
    )
}

fn support_arrays(waves: Vec<Vec<usize>>) -> VarArray {
    let mut out = VarArray::new();
    for wave in waves {
        let ids: PackedInt32Array = wave.into_iter().map(|i| i as i32).collect();
        out.push(&ids.to_variant());
    }
    out
}

#[cfg(test)]
mod reduction_tests {
    use super::*;
    use std::collections::BTreeMap;
    use voxel_core::destruction::{
        mesh::{Slot, Vertex},
        publication::PublishedTile,
    };

    #[test]
    fn rejected_cut_batch_can_be_dispatched_again_without_rebuilding() {
        let pool = Workers::new(1).unwrap();
        let (release, wait) = std::sync::mpsc::channel();
        let busy = pool
            .submit_sized(256 * 1024 * 1024, move || wait.recv())
            .unwrap();
        let mut job = Reduction {
            revision: 3,
            batch: CutBatch::default(),
            pending: None,
            ready: PendingTiles::default(),
            worker_us: 0,
        };
        let vertex = Vertex {
            position: Vector3f::zero(),
            normal: Vector3f::new(0., 1., 0.),
            uv: [0.; 2],
            color: [1.; 4],
            tangent: [0.; 4],
        };
        job.batch.retain(PublishedTile {
            coordinate: voxel_core::math::Vector3i::zero(),
            surfaces: BTreeMap::from([(Slot::Interior, vec![vertex; 36])]),
            secondary_uv: BTreeMap::new(),
            indices: BTreeMap::new(),
        });
        let bytes = job.batch.bytes();
        assert!(bytes > 0);
        let refused = job.dispatch(&pool);
        release.send(()).unwrap();
        busy.recv().unwrap().unwrap();
        assert_eq!(refused, Err("destruction queue byte limit exceeded"));
        assert_eq!(job.batch.bytes(), bytes);
        assert!(job.pending.is_none());
        job.dispatch(&pool).unwrap();
        assert_eq!(job.batch.bytes(), 0);
        let _ = job
            .pending
            .take()
            .unwrap()
            .recv_timeout(Duration::from_secs(5))
            .unwrap();
    }
}
