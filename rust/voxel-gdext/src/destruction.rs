//! CPU-only volume snapshots cross the worker boundary. Poll and publish
//! results on Godot's main thread, including all ArrayMesh construction.
mod geometry;
use geometry::{core, extract, gd, upload};
use godot::classes::Mesh;
use godot::prelude::*;
use std::sync::{
    mpsc::{Receiver, RecvTimeoutError},
    Arc, Mutex,
};
use std::time::{Duration, Instant};
use voxel_core::destruction::{
    archive::fingerprint,
    contact::{contact_patches, ContactGeometry, ContactPose, ContactSolid},
    damage::{carried_masses, Material as DamageMaterial},
    ground::{GroundContact, GroundRevision},
    publication::{PendingTiles, TileBacklog},
    service::{Templates, Workers},
    source::SourceMesh,
    support::{support_graph, SupportConfig},
    volume::{BakePlan, Blueprint, Brush, Mode, Operation, Volume},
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
    Contact {
        center: Vector3f,
        end: Vector3f,
        radius: f32,
        pieces: usize,
    },
    Overload {
        density: f32,
        capacity_pa: f32,
        carried_kg: f32,
    },
}

struct Output {
    volume: Volume,
    tiles: PendingTiles,
    fragments: Vec<Output>,
    impact_pieces: usize,
    impact_samples: usize,
    embedded_samples: usize,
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
            tiles: PendingTiles::default(),
            fragments: Vec::new(),
            impact_pieces: 0,
            impact_samples: 0,
            embedded_samples: 0,
            ground_lod: None,
            elapsed_us: 0,
            wait_us: 0,
            prepared: false,
            cache_hit: false,
        }
    }
    fn remesh(mut volume: Volume, remaining: &mut usize) -> Result<Self, &'static str> {
        let tiles = volume.rebuild_with_budget(remaining)?;
        Ok(Self {
            tiles: BACKLOG.track(tiles),
            ..Self::new(volume)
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
    plan: Option<BakePlan>,
    ground: Option<(GroundContact, GroundRevision)>,
    pending_ground: Option<GroundRevision>,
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
            plan: None,
            ground: None,
            pending_ground: None,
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

impl RivenVolumeGD {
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
        let mut pool = WORKERS.lock().unwrap_or_else(|e| e.into_inner());
        if pool.is_none() {
            match Workers::new(voxel_core::engine::thread_count().clamp(1, 4) as usize) {
                Ok(workers) => *pool = Some(workers),
                Err(message) => return self.fail(message),
            }
        }
        let Some(workers) = pool.as_ref() else {
            return self.fail("workers unavailable");
        };
        match workers.submit_sized(bytes, timed) {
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
        let Some(mut volume) = self.volume().cloned() else {
            return self.fail("missing field");
        };
        if !(-1..=64).contains(&support_faces)
            || !(0..=256).contains(&max_fragments)
            || min_samples < 0
            || anchors.len() > 256
        {
            return self.fail("invalid structure settings");
        }
        let mut boxes = Vec::new();
        for entry in anchors.iter_shared() {
            let Ok(a) = entry.try_to::<Aabb>() else {
                return self.fail("anchor must be AABB");
            };
            let lo = (core(a.position) - volume.origin()) / volume.blueprint().pitch();
            let hi = lo + core(a.size) / volume.blueprint().pitch();
            if (0..3).any(|i| {
                !lo[i].is_finite()
                    || !hi[i].is_finite()
                    || lo[i] >= hi[i]
                    || lo[i].abs() > 1e8
                    || hi[i].abs() > 1e8
            }) {
                return self.fail("invalid anchor bounds");
            }
            boxes.push(Box3i::from_min_max(floor_to_int(lo), ceil_to_int(hi)));
        }
        if self.pending.is_some() {
            return self.fail("volume already busy");
        }
        let (ground, revision) = self.ground.take().unzip();
        if revision.as_ref().is_some_and(|stamp| !stamp.is_current()) {
            return self.fail("terrain changed before structural rebuild");
        }
        let bytes =
            volume.blueprint().sample_count() * 3 + ground.as_ref().map_or(0, GroundContact::bytes);
        let dispatched = self.dispatch(threaded, bytes, move || {
            let mut parts = Vec::new();
            let mut embedded_samples = 0;
            let hit = impact.is_some();
            if let Some(request) = impact {
                parts = match request {
                    Impact::Contact {
                        center,
                        end,
                        radius,
                        pieces,
                    } => volume.impact_with_ground(
                        center,
                        end,
                        radius,
                        pieces,
                        min_samples as usize,
                        ground.as_ref(),
                    )?,
                    Impact::Overload {
                        density,
                        capacity_pa,
                        carried_kg,
                    } => volume.crush_overload_with_ground(
                        density,
                        capacity_pa,
                        carried_kg,
                        min_samples as usize,
                        ground.as_ref(),
                    )?,
                };
            }
            let impact_pieces = parts.len();
            let impact_samples = parts.iter().map(Volume::solid_count).sum();
            // A hit that took nothing may still free what an earlier
            // rebuild had to leave attached, for want of fragments.
            if support_faces >= 0 && max_fragments > 0 {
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
                parts.extend(released);
                embedded_samples = retained;
            }
            // A hit that took nothing and freed nothing changes nothing.
            if hit && parts.is_empty() {
                return Ok(Output::new(volume));
            }
            let mut remaining = 3_000_000;
            let mut out = Output::remesh(volume, &mut remaining)?;
            out.impact_pieces = impact_pieces;
            out.impact_samples = impact_samples;
            out.embedded_samples = embedded_samples;
            out.ground_lod = ground.as_ref().map(GroundContact::lod);
            for part in parts {
                out.fragments.push(Output::remesh(part, &mut remaining)?);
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
    fn contact_geometry(&self) -> Option<ContactGeometry<'_>> {
        self.volume()
            .map(ContactGeometry::Voxels)
            .or_else(|| self.contact_mesh.as_deref().map(ContactGeometry::Source))
    }
}

#[godot_api]
impl RivenVolumeGD {
    #[func]
    fn prepare(
        &mut self,
        mesh: Option<Gd<Mesh>>,
        scale: Vector3,
        pitch: f32,
        margin: i32,
        adaptive: bool,
        threaded: bool,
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
                let (base, hit) = cache.prepare(faces, pitch, margin, adaptive)?;
                Ok(Output {
                    prepared: true,
                    cache_hit: hit,
                    ..Output::new(base.instance(Mode::Smooth))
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
        self.publish(plan.finish(Some(values.as_slice())).map(|b| Output {
            prepared: true,
            ..Output::new(Arc::new(b).instance(Mode::Smooth))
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
                ..Output::new(base.instance(Mode::Smooth))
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
            .and_then(SourceMesh::new)
            .map(Arc::new)
            .and_then(|source| source.solid_for(pitch));
        match source {
            Ok(source) => Some(Gd::from_init_fn(|base| Self {
                contact_mesh: Some(source),
                ..Self::init(base)
            })),
            Err(reason) => {
                godot_error!("Invalid structural contact source: {reason}");
                None
            }
        }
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
            out.set("ground_lod", output.ground_lod.map_or(-1, |lod| lod as i64));
        }
        if let Some(v) = self.volume() {
            let s = v.size();
            out.set("size", Vector3i::new(s.x, s.y, s.z));
            out.set("dirty", v.dirty_count() as i64);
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
            let op = match operation {
                0 => Operation::Cut,
                1 => Operation::Build(u8::try_from(material).map_err(|_| "invalid material")?),
                2 => Operation::Restore,
                _ => return Err("invalid brush operation"),
            };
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
            self.current
                .as_mut()
                .ok_or("missing field")?
                .volume
                .edit(core(center), brush, op)
        })();
        match result {
            Ok(n) => {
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
    ) -> bool {
        let hit = Impact::Contact {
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
    ) -> bool {
        let Some(profile) = DamageMaterial::from_id(material) else {
            return self.fail("invalid structural material");
        };
        let request = Impact::Overload {
            density,
            capacity_pa: profile.capacity_pa,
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
    fn take_tiles(&mut self, limit: i32, #[opt(default = false)] collision: bool) -> VarArray {
        let mut out = VarArray::new();
        if self.pending.is_some() {
            return out;
        }
        if let Some(state) = &mut self.current {
            for _ in 0..limit {
                let Some(tile) = state.tiles.pop_front() else {
                    break;
                };
                out.push(&upload(tile, collision).to_variant());
            }
        }
        out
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
    fn impact_response(
        material: i32,
        mass_kg: f32,
        closing_m_s: f32,
        limit_m: f32,
    ) -> VarDictionary {
        let mut out = VarDictionary::new();
        if let Some(hit) = DamageMaterial::from_id(material)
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
            .zip(DamageMaterial::from_id(material))
            .and_then(|(volume, profile)| {
                volume
                    .load_ratio(density, profile.capacity_pa, carried_kg)
                    .ok()
            })
            .unwrap_or(-1.)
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
        self.volume().is_some_and(Volume::matches_source)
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
        DamageMaterial::density_scale(material).unwrap_or(1.0)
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
        if let Some(v) = self.volume() {
            let mut props = v.mass_boxes(budget.clamp(1, 256) as usize);
            if prefer_hull {
                let points: PackedVector3Array =
                    v.impact_hull(&props).into_iter().map(gd).collect();
                if !points.is_empty() {
                    out.set("hull", &points);
                }
            }
            if substrate != 0 {
                if !prefer_hull {
                    let mut hull = v.intact_convex_hull().unwrap_or_default();
                    if hull.is_empty() {
                        v.fit_contact_boxes(&mut props, contact_skin);
                    } else {
                        props.inset_contacts(&mut hull, contact_skin);
                        let points: PackedVector3Array = hull.into_iter().map(gd).collect();
                        out.set("source_hull", &points);
                    }
                }
                if let Some(mass) = v.body_mass(&props, substrate, density) {
                    out.set("mass_kg", mass.mass_kg);
                    out.set("mass_center", gd(mass.center));
                    out.set("mass_inertia", gd(mass.inertia));
                }
            }
            let mut boxes = VarArray::new();
            for (lo, hi) in props.boxes {
                boxes.push(&Aabb::new(gd(lo), gd(hi - lo)).to_variant());
            }
            out.set("boxes", &boxes);
            out.set("center", gd(props.center));
            out.set("inertia", gd(props.inertia));
        }
        out
    }

    #[func]
    fn delta(&self) -> PackedByteArray {
        if self.pending.is_some() {
            return PackedByteArray::new();
        }
        self.volume()
            .map(|v| PackedByteArray::from(v.delta().as_slice()))
            .unwrap_or_default()
    }
    /// Validate the stored changes before loading a model. Returns -1 on
    /// invalid data or the wrong record kind. Restoration also checks identity.
    #[func]
    fn delta_mode(bytes: PackedByteArray, fragment: bool) -> i32 {
        voxel_core::destruction::archive::delta_mode(bytes.as_slice(), fragment)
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
        self.volume()
            .cloned()
            .map(|v| Self::from_output(Output::new(v)))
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
    fn support_waves(
        node_count: i32,
        foundations: PackedInt32Array,
        links: PackedInt32Array,
        removed: PackedInt32Array,
    ) -> VarArray {
        let mut out = VarArray::new();
        if !links.len().is_multiple_of(2) {
            return out;
        }
        let nodes =
            |a: PackedInt32Array| a.as_slice().iter().map(|&i| i as usize).collect::<Vec<_>>();
        let pairs: Vec<_> = links
            .as_slice()
            .chunks_exact(2)
            .map(|p| (p[0] as usize, p[1] as usize))
            .collect();
        if let Ok(graph) = support_graph(
            node_count as usize,
            &nodes(foundations),
            &pairs,
            &nodes(removed),
        ) {
            for wave in graph.collapse {
                let ids: PackedInt32Array = wave.into_iter().map(|i| i as i32).collect();
                out.push(&ids.to_variant());
            }
        }
        out
    }
}
