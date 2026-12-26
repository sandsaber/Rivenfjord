//! Builtin [`VoxelMesher`] implementations wrapping the per-algorithm free
//! functions (`meshers::transvoxel`, `meshers::cubes`, `meshers::blocky`).
//!
//! These adapters let the terrain pipeline drive real meshers through the
//! trait object without rewriting the algorithm code — each mesher is a thin
//! shim that pulls voxels out of [`VoxelBuffer`] and forwards them to the
//! existing free function. All three adapters (transvoxel, cubes, blocky)
//! are implemented below.

use crate::math::Vector3i;
use crate::meshers::blocky::shadow_occluders::{generate_shadow_occluders, ShadowOccluderArrays};
use crate::meshers::blocky::{generate_mesh_tinted, TintMode, TintSampler};
use crate::meshers::transvoxel::regular::build_regular_mesh_with_textures;
use crate::meshers::transvoxel::simplify::{simplify_regular_mesh, MeshOptimization};
use crate::meshers::transvoxel::texturing::{NoTextures, TextureSampler, Textures, TexturingMode};
use crate::meshers::transvoxel::transition::build_transition_mesh_with_textures;
use crate::meshers::transvoxel::{
    BuildRegularMeshParams, Cache, MeshArrays, RegularMesherInput, MAX_PADDING, MIN_PADDING,
    SIDE_COUNT,
};
use crate::meshers::{MesherInput, MesherOutput, Surface, SurfaceArrays, VoxelMesher};
use crate::storage::funcs;
use crate::storage::voxel_buffer::{
    QUANTIZED_SDF_16_BITS_SCALE_INV, QUANTIZED_SDF_8_BITS_SCALE_INV,
};
use crate::storage::{ChannelData, ChannelDepth, ChannelId, Compression, VoxelBuffer};
#[cfg(test)]
use std::cell::Cell;
use std::cell::RefCell;

thread_local! {
    static TRANSVOXEL_CACHE: RefCell<Cache> = RefCell::new(Cache::default());
}

#[cfg(test)]
thread_local! {
    static TRANSVOXEL_SAMPLE_COUNT: Cell<usize> = const { Cell::new(0) };
}

#[cfg(test)]
thread_local! {
    /// Test-only switch of the early-out on an empty regular mesh. While it
    /// is set, the six transition passes run on an empty regular mesh, as
    /// they did before the early-out.
    static TRANSITIONS_ON_EMPTY_REGULAR_MESH: Cell<bool> = const { Cell::new(false) };
}

/// Tests only: whether the six transition passes run on an empty regular
/// mesh, the path before the early-out.
#[cfg(test)]
fn force_transitions_on_empty_regular_mesh(enabled: bool) {
    TRANSITIONS_ON_EMPTY_REGULAR_MESH.with(|switch| switch.set(enabled));
}

/// Tests only: a cache no block was built through, as a thread of the mesher
/// starts with one.
#[cfg(test)]
fn reset_transvoxel_cache() {
    TRANSVOXEL_CACHE.with(|cache| *cache.borrow_mut() = Cache::default());
}

/// Resolved, depth-dispatched SDF sampler over a materialised [`ChannelData`].
///
/// This is the **fallback adapter** used when a monomorphized typed input
/// ([`TypedSdfInput`]) is not available (Bit64 channels, typed-cast misses):
/// the variant + depth-specific decode are resolved **once** in
/// [`TransvoxelMesher::build`] before the core loop, so
/// [`RegularMesherInput::sample_f32`] still collapses to a single typed slice
/// index (`slice[data_index]`) plus one decode — no per-voxel `match` on
/// depth, no `(x,y,z)` div/mod reconstruction, and no second pass through
/// `raw_voxel_to_real` (mirroring how the C++ mesher settles data types
/// up-front to rid the hot loop of abstraction layers).
///
/// The channel must be `Compression::None` (callers guard with `is_uniform`),
/// so the typed slice is guaranteed non-empty.
enum TypedSdfSampler<'a> {
    Bit8(&'a [u8]),
    Bit16(&'a [u16]),
    Bit32(&'a [u32]),
    Bit64(&'a [u64]),
}

impl<'a> TypedSdfSampler<'a> {
    /// Resolve the SDF channel of `buffer` into a typed sampler. The channel
    /// must already be decompressed (`Compression::None`); a uniform channel
    /// yields an empty slice and is the caller's responsibility to short-circuit.
    fn new(buffer: &'a VoxelBuffer, sdf_channel: usize, depth: ChannelDepth) -> Self {
        // `channel_data` returns the live typed storage; for Compression::None
        // it is the fully-materialised ZXY array the core indexes directly.
        let data = buffer.channel_data(sdf_channel);
        match (depth, data) {
            (ChannelDepth::Bit8, ChannelData::U8(v)) => Self::Bit8(v.as_slice()),
            (ChannelDepth::Bit16, ChannelData::U16(v)) => Self::Bit16(v.as_slice()),
            (ChannelDepth::Bit32, ChannelData::U32(v)) => Self::Bit32(v.as_slice()),
            (ChannelDepth::Bit64, ChannelData::U64(v)) => Self::Bit64(v.as_slice()),
            // Variant/depth mismatch should never happen for a materialised
            // channel — fall back to an empty slice so the core sees no samples.
            _ => Self::Bit8(&[]),
        }
    }

    /// Decode one SDF sample to `sdf_as_float` semantics (negated, matching
    /// C++ `sdf_as_float(float)`): 8/16-bit expand from snorm × SDF scale,
    /// 32-bit store float bits directly, 64-bit f64→f32.
    #[inline]
    fn sample(&self, data_index: usize) -> f32 {
        match self {
            // snorm decode matches `raw_voxel_to_real` for Bit8/Bit16.
            Self::Bit8(v) => {
                -(funcs::s8_to_snorm(v[data_index] as i8) * QUANTIZED_SDF_8_BITS_SCALE_INV)
            }
            Self::Bit16(v) => {
                -(funcs::s16_to_snorm(v[data_index] as i16) * QUANTIZED_SDF_16_BITS_SCALE_INV)
            }
            Self::Bit32(v) => -f32::from_bits(v[data_index]),
            Self::Bit64(v) => -(f64::from_bits(v[data_index]) as f32),
        }
    }

    #[inline]
    fn len(&self) -> usize {
        match self {
            Self::Bit8(v) => v.len(),
            Self::Bit16(v) => v.len(),
            Self::Bit32(v) => v.len(),
            Self::Bit64(v) => v.len(),
        }
    }
}

/// `RegularMesherInput` adapter carrying a resolved [`TypedSdfSampler`] plus the
/// padded block size. `sample_f32` indexes the typed slice directly by the flat
/// ZXY `data_index` the core already computed.
struct VoxelBufferTransvoxelInput<'a> {
    sampler: TypedSdfSampler<'a>,
    size: Vector3i,
}

impl<'a> VoxelBufferTransvoxelInput<'a> {
    fn new(buffer: &'a VoxelBuffer, sdf_channel: usize) -> Self {
        let depth = buffer.channel_depth(sdf_channel);
        Self {
            sampler: TypedSdfSampler::new(buffer, sdf_channel, depth),
            size: buffer.size(),
        }
    }
}

impl<'a> RegularMesherInput for VoxelBufferTransvoxelInput<'a> {
    fn len(&self) -> usize {
        self.sampler.len()
    }

    fn block_size(&self) -> Vector3i {
        self.size
    }

    /// The transition passes read their early-out samples through this
    /// adapter, nine per cell. Inlined, the read is the slice index and the
    /// decode of its depth, and not a call a cell waits on.
    #[inline]
    fn sample_f32(&self, data_index: usize) -> f32 {
        #[cfg(test)]
        TRANSVOXEL_SAMPLE_COUNT.with(|samples| samples.set(samples.get() + 1));

        // No div/mod back to (x,y,z): the core passes the flat ZXY index the
        // slice already uses. Depth dispatch happened once in `TypedSdfSampler::new`.
        self.sampler.sample(data_index)
    }
}

fn checked_regular_collision_prefix_ends(
    vertex_count: usize,
    index_count: usize,
) -> Option<(i32, i32)> {
    if index_count == 0 {
        return None;
    }
    Some((
        i32::try_from(vertex_count).ok()?,
        i32::try_from(index_count).ok()?,
    ))
}

/// Whether the transition passes are left out because the regular mesh is
/// empty: no vertex or no index, read before the mesh is simplified, where
/// the reference returns (`VoxelMesherTransvoxel::build`,
/// `voxel_mesher_transvoxel.cpp:326-333` at the pinned revision).
///
/// The port goes on and emits its empty surface; it leaves out only the six
/// passes, which would add nothing to it. A regular cell that is not of one
/// sign always creates a vertex and emits a triangle, so an empty regular
/// mesh means every cell of the regular grid is of one sign. Every sample a
/// transition cell reads is a corner of a regular cell, on the plane one
/// voxel inside a face, so each of its 3 × 3 patches is of one sign too.
#[inline]
fn regular_mesh_is_empty(arrays: &MeshArrays) -> bool {
    let empty = arrays.vertices.is_empty() || arrays.indices.is_empty();
    // Tests may run the passes on an empty regular mesh all the same.
    #[cfg(test)]
    let empty = empty && !TRANSITIONS_ON_EMPTY_REGULAR_MESH.with(|switch| switch.get());
    empty
}

/// Per-type SDF sample → float conversion. Mirrors C++ `sdf_as_float` overloads
/// (`transvoxel.cpp:133-147`), but uses the **clamp** snorm forms to match
/// `VoxelBuffer::get_voxel_f` → `raw_voxel_to_real` (which clamps) exactly, so
/// the typed path produces byte-identical output to the dyn-dispatch path.
///
/// The conversion is applied once per sample inside [`TypedSdfInput`], with the
/// depth branch hoisted out of the per-voxel loop by the monomorphized
/// `build_regular_mesh<TypedSdfInput<T>>`.
trait SdfSample {
    /// `f32` equivalent of this raw sample, negated (engine SDF sign convention).
    fn to_sdf_f32(raw: Self) -> f32;
}

impl SdfSample for i8 {
    #[inline]
    fn to_sdf_f32(raw: Self) -> f32 {
        -(funcs::s8_to_snorm(raw) * QUANTIZED_SDF_8_BITS_SCALE_INV)
    }
}

impl SdfSample for i16 {
    #[inline]
    fn to_sdf_f32(raw: Self) -> f32 {
        -(funcs::s16_to_snorm(raw) * QUANTIZED_SDF_16_BITS_SCALE_INV)
    }
}

impl SdfSample for f32 {
    #[inline]
    fn to_sdf_f32(raw: Self) -> f32 {
        -raw
    }
}

/// Zero-copy typed SDF input over a flat channel slice. This is the
/// monomorphization target for [`build_regular_mesh_with_textures`]: the per-type conversion
/// and the `block_size` strides are known to the compiler, so the inner cell
/// loop indexes the slice directly with no vtable call, no div/mod index
/// re-derivation, and no per-sample depth branch.
///
/// Obtained from [`VoxelBuffer::channel_typed_slice`] once per mesh build (the
/// adapter's depth dispatch). Falls back to [`VoxelBufferTransvoxelInput`] when
/// a typed slice is unavailable (uniform channel or alignment mismatch).
struct TypedSdfInput<'a, T: SdfSample> {
    slice: &'a [T],
    block_size: Vector3i,
}

impl<'a, T: SdfSample + bytemuck::Pod> RegularMesherInput for TypedSdfInput<'a, T> {
    #[inline]
    fn len(&self) -> usize {
        self.slice.len()
    }

    #[inline]
    fn block_size(&self) -> Vector3i {
        self.block_size
    }

    #[inline]
    fn sample_f32(&self, data_index: usize) -> f32 {
        #[cfg(test)]
        TRANSVOXEL_SAMPLE_COUNT.with(|samples| samples.set(samples.get() + 1));

        T::to_sdf_f32(self.slice[data_index])
    }
}

/// Smooth (SDF) terrain mesher wrapping the transvoxel regular-cell path.
///
/// Produces one [`Surface`] per `build` call (single material, index 0).
/// Vertices/normals/indices are stored in a [`MeshArrays`] wrapped by
/// [`SurfaceArrays::Transvoxel`]. Padding is fixed at the transvoxel
/// algorithm's `MIN_PADDING=1` / `MAX_PADDING=2` requirement.
pub struct TransvoxelMesher {
    sdf_channel: usize,
    /// Minimum distance from cell corners below which interpolated vertices
    /// are clamped (0.0 = no clamping, 0.5 = always mid-edge). Mirrors upstream
    /// `VoxelMesherTransvoxel::edge_clamp_margin` (pinned default 0.02 in the
    /// Godot class; the **core** default stays 0.0 so the C++ parity goldens,
    /// which were generated with 0.0, remain byte-identical).
    edge_clamp_margin: f32,
    /// When `false`, the `MesherInput::lod_hint` transition passes are
    /// suppressed. Mirrors upstream `VoxelMesherTransvoxel::transitions_enabled`
    /// (default enabled).
    transitions_enabled: bool,
    texturing_mode: TexturingMode,
    textures_ignore_air_voxels: bool,
    mesh_optimization: Option<MeshOptimization>,
}

impl Default for TransvoxelMesher {
    fn default() -> Self {
        Self::new()
    }
}

impl TransvoxelMesher {
    pub fn new() -> Self {
        Self {
            sdf_channel: ChannelId::Sdf.index(),
            edge_clamp_margin: 0.0,
            transitions_enabled: true,
            texturing_mode: TexturingMode::None,
            textures_ignore_air_voxels: false,
            mesh_optimization: None,
        }
    }

    /// Use a channel other than the default SDF channel.
    pub fn with_sdf_channel(mut self, channel: usize) -> Self {
        self.sdf_channel = channel;
        self
    }

    /// Set the edge-clamp margin. Values are clamped to `[0.0, 0.5]`, matching
    /// the upstream property contract (0 = no clamping, 0.5 = mid-edge).
    pub fn with_edge_clamp_margin(mut self, margin: f32) -> Self {
        self.edge_clamp_margin = if margin.is_finite() {
            margin.clamp(0.0, 0.5)
        } else {
            0.0
        };
        self
    }

    /// Enable or disable LOD transition-mesh generation (upstream
    /// `transitions_enabled`).
    pub fn with_transitions_enabled(mut self, enabled: bool) -> Self {
        self.transitions_enabled = enabled;
        self
    }

    /// Configure vertex texturing. Mixel4 can exclude air samples from
    /// texture selection and interpolation, as upstream does.
    pub fn with_texturing(mut self, mode: TexturingMode, ignore_air: bool) -> Self {
        self.texturing_mode = mode;
        self.textures_ignore_air_voxels = ignore_air;
        self
    }

    /// Simplify the regular surface using a target triangle ratio and
    /// normalized geometric error. Transition cells are generated separately.
    pub fn with_mesh_optimization(mut self, target_ratio: f32, error_threshold: f32) -> Self {
        if target_ratio.is_finite() && error_threshold.is_finite() {
            self.mesh_optimization = Some(MeshOptimization {
                target_ratio: target_ratio.clamp(0.0, 1.0),
                error_threshold: error_threshold.clamp(0.0, 1.0),
            });
        }
        self
    }

    /// The configured edge-clamp margin (already clamped to 0..=0.5).
    pub fn edge_clamp_margin(&self) -> f32 {
        self.edge_clamp_margin
    }

    /// Whether LOD transition meshes are generated.
    pub fn transitions_enabled(&self) -> bool {
        self.transitions_enabled
    }

    /// Build **only** the transition mesh for one `direction` (0..=5, see the
    /// `SIDE_*` constants), without the regular cells. Mirrors upstream
    /// `VoxelMesherTransvoxel::build_transition_mesh` (mainly for testing).
    /// Returns the mesh arrays containing just that transition pass; a uniform
    /// SDF channel yields empty arrays (matching the regular path's fast-path).
    pub fn build_transition_mesh_for_direction(
        &self,
        input: &MesherInput<'_>,
        direction: u8,
    ) -> MeshArrays {
        let mut arrays = MeshArrays::default();
        if direction >= SIDE_COUNT || input.voxels.is_uniform(self.sdf_channel) {
            return arrays;
        }
        let params = BuildRegularMeshParams {
            lod_index: u32::from(input.lod_index),
            edge_clamp_margin: self.edge_clamp_margin,
        };
        let transvoxel_input = VoxelBufferTransvoxelInput::new(input.voxels, self.sdf_channel);
        TRANSVOXEL_CACHE.with(|cache| {
            let mut cache = cache.borrow_mut();
            if let Some(textures) = Textures::new(
                input.voxels,
                self.texturing_mode,
                self.textures_ignore_air_voxels,
            ) {
                build_transition_mesh_with_textures(
                    &transvoxel_input,
                    &params,
                    direction,
                    &mut cache,
                    &mut arrays,
                    &textures,
                );
            } else {
                build_transition_mesh_with_textures(
                    &transvoxel_input,
                    &params,
                    direction,
                    &mut cache,
                    &mut arrays,
                    &NoTextures,
                );
            }
        });
        arrays
    }

    fn build_cells<T: TextureSampler>(
        &self,
        input: &MesherInput<'_>,
        arrays: &mut MeshArrays,
        textures: &T,
    ) -> Option<(i32, i32)> {
        let params = BuildRegularMeshParams {
            lod_index: u32::from(input.lod_index),
            edge_clamp_margin: self.edge_clamp_margin,
        };
        let voxels = input.voxels;
        let transvoxel_input = VoxelBufferTransvoxelInput::new(voxels, self.sdf_channel);
        TRANSVOXEL_CACHE.with(|cache| {
            let mut cache = cache.borrow_mut();
            let typed_ok = match voxels.channel_depth(self.sdf_channel) {
                ChannelDepth::Bit8 => run_typed_mesher::<i8, _>(
                    voxels,
                    self.sdf_channel,
                    &params,
                    &mut cache,
                    arrays,
                    textures,
                ),
                ChannelDepth::Bit16 => run_typed_mesher::<i16, _>(
                    voxels,
                    self.sdf_channel,
                    &params,
                    &mut cache,
                    arrays,
                    textures,
                ),
                ChannelDepth::Bit32 => run_typed_mesher::<f32, _>(
                    voxels,
                    self.sdf_channel,
                    &params,
                    &mut cache,
                    arrays,
                    textures,
                ),
                ChannelDepth::Bit64 => false,
            };
            if !typed_ok {
                build_regular_mesh_with_textures(
                    &transvoxel_input,
                    &params,
                    &mut cache,
                    arrays,
                    textures,
                );
            }

            // Where the reference returns from an empty regular mesh: before
            // the simplification, which can empty a mesh that was not empty.
            let empty_regular_mesh = regular_mesh_is_empty(arrays);

            if let Some(settings) = self.mesh_optimization {
                simplify_regular_mesh(arrays, settings);
            }

            // Only regular cells contribute to collision. Capture their
            // prefix before appending the six transition faces.
            let collision = input
                .collision_hint
                .then(|| {
                    checked_regular_collision_prefix_ends(
                        arrays.vertices.len(),
                        arrays.indices.len(),
                    )
                })
                .flatten();

            if !empty_regular_mesh && input.lod_hint && self.transitions_enabled {
                for direction in 0..SIDE_COUNT {
                    build_transition_mesh_with_textures(
                        &transvoxel_input,
                        &params,
                        direction,
                        &mut cache,
                        arrays,
                        textures,
                    );
                }
            }
            collision
        })
    }
}

/// Resolve a typed SDF slice and run the monomorphized transvoxel mesher on it.
/// Returns `false` (without touching `arrays`) when a zero-copy typed cast is
/// not possible, so the caller can fall back to the dyn-dispatch adapter. This
/// is the Rust analogue of C++ `build_regular_mesh_dispatch_sd<T>` +
/// `Span::reinterpret_cast_to<T>()`: one depth branch + one cast before the
/// hot loop, no per-sample abstraction.
fn run_typed_mesher<T: SdfSample + bytemuck::Pod, M: TextureSampler>(
    voxels: &VoxelBuffer,
    sdf_channel: usize,
    params: &BuildRegularMeshParams,
    cache: &mut Cache,
    arrays: &mut MeshArrays,
    textures: &M,
) -> bool {
    let Some(slice) = voxels.channel_typed_slice::<T>(sdf_channel) else {
        return false;
    };
    let typed_input = TypedSdfInput {
        slice,
        block_size: voxels.size(),
    };
    build_regular_mesh_with_textures(&typed_input, params, cache, arrays, textures);
    true
}

impl VoxelMesher for TransvoxelMesher {
    fn build(&self, output: &mut MesherOutput, input: &MesherInput<'_>) {
        if input.voxels.is_uniform(self.sdf_channel) {
            output.surfaces.push(Surface::new(
                SurfaceArrays::Transvoxel(MeshArrays::default()),
                0,
            ));
            return;
        }

        let mut arrays = input
            .mesh_arrays_pool
            .map_or_else(MeshArrays::default, |pool| pool.acquire());
        let collision = if let Some(textures) = Textures::new(
            input.voxels,
            self.texturing_mode,
            self.textures_ignore_air_voxels,
        ) {
            self.build_cells(input, &mut arrays, &textures)
        } else {
            self.build_cells(input, &mut arrays, &NoTextures)
        };
        if let Some((vertex_end, index_end)) = collision {
            output.collision_surface.submesh_vertex_end = vertex_end;
            output.collision_surface.submesh_index_end = index_end;
        }
        // An empty run produces a surface with no triangle all the same: the
        // port emits it where the reference returns without one on an empty
        // regular mesh (`voxel_mesher_transvoxel.cpp:326-333` at the pinned
        // revision), and the mesh task takes such an output for empty
        // (`MesherOutput::is_empty`, `classify_payload` in `mesh_block_task`).
        output
            .surfaces
            .push(Surface::new(SurfaceArrays::Transvoxel(arrays), 0));
    }

    fn minimum_padding(&self) -> u32 {
        MIN_PADDING as u32
    }

    fn maximum_padding(&self) -> u32 {
        MAX_PADDING as u32
    }

    fn used_channels_mask(&self) -> u32 {
        (1u32 << self.sdf_channel) | self.texturing_mode.channels_mask()
    }

    fn is_generating_collision_surface(&self) -> bool {
        true
    }
}

/// Color mode for [`CubesMesher`]. Matches C++ `VoxelMesherCubes::ColorMode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CubesColorMode {
    /// Interpret each voxel value as packed RGBA at the channel's native width.
    /// This is the C++ default (`COLOR_RAW`).
    #[default]
    Raw,
    /// Look up each voxel value (low 8 bits) in a [`ColorPalette`].
    Palette,
    /// Write the raw voxel value into the red component and the palette
    /// entry's alpha into alpha, leaving green and blue at zero (upstream
    /// `COLOR_SHADER_PALETTE`). A custom shader reads the palette index back
    /// with `int(COLOR.r * 255.0)`; the palette is still required so
    /// transparent entries (alpha < 255) are sorted into the transparent
    /// material. Its RGB values are unused.
    ShaderPalette,
}

/// Blocky colored-cube mesher wrapping the existing greedy-cubes free
/// function. Reads the `Color` channel as 32-bit voxel ids, looks up each
/// id in a [`ColorPalette`], and emits two surfaces (opaque + transparent)
/// matching the C++ `VoxelMesherCubes` output.
pub struct CubesMesher {
    type_channel: usize,
    palette: crate::meshers::cubes::palette::ColorPalette,
    color_mode: CubesColorMode,
    /// When `true`, uses the greedy rectangle-merging path. When `false`,
    /// emits one quad per face (the simpler reference path). Greedy is the
    /// C++ default.
    greedy: bool,
    packed_face_masks: Option<bool>,
}

impl Default for CubesMesher {
    fn default() -> Self {
        Self::new()
    }
}

impl CubesMesher {
    pub fn new() -> Self {
        Self {
            type_channel: ChannelId::Color.index(),
            palette: crate::meshers::cubes::palette::ColorPalette::default(),
            color_mode: CubesColorMode::default(),
            greedy: true,
            packed_face_masks: None,
        }
    }

    pub fn with_palette(mut self, palette: crate::meshers::cubes::palette::ColorPalette) -> Self {
        self.palette = palette;
        self
    }

    pub fn with_color_mode(mut self, mode: CubesColorMode) -> Self {
        self.color_mode = mode;
        self
    }

    /// Override automatic face culling. False forces the scalar reference.
    pub fn with_packed_face_masks(mut self, enabled: bool) -> Self {
        self.packed_face_masks = Some(enabled);
        self
    }

    pub fn with_greedy(mut self, greedy: bool) -> Self {
        self.greedy = greedy;
        self
    }

    pub fn with_type_channel(mut self, channel: usize) -> Self {
        self.type_channel = channel;
        self
    }

    /// The configured color mode (upstream `COLOR_*` constant).
    pub fn color_mode(&self) -> CubesColorMode {
        self.color_mode
    }

    /// The configured palette (used by the [`CubesColorMode::Palette`] and
    /// [`CubesColorMode::ShaderPalette`] modes).
    pub fn palette(&self) -> &crate::meshers::cubes::palette::ColorPalette {
        &self.palette
    }

    /// Whether the greedy rectangle-merging path is active.
    pub fn is_greedy(&self) -> bool {
        self.greedy
    }

    /// Extract the typed-channel slice the cubes mesher expects (`&[u32]`). The
    /// C++ runtime packs voxels as `u32` regardless of the on-disk depth.
    ///
    /// B5 (audit §9.6-B5): dispatch the channel depth **once** and widen the
    /// typed slice into `Vec<u32>` in a single pass (`Vec::iter().map().collect()`)
    /// instead of calling `get_voxel` (per-voxel depth dispatch) per voxel.
    fn extract_voxel_slice(buffer: &VoxelBuffer, channel: usize) -> Vec<u32> {
        use crate::storage::{ChannelData, Compression};
        let size = buffer.size();
        let cap = (size.x as usize) * (size.y as usize) * (size.z as usize);
        // Uniform channel: materialise a full Vec of the default value (the
        // greedy/simple mesher indexes the slice directly, so it must be sized).
        if buffer.channel_compression(channel) == Compression::Uniform {
            return vec![buffer.channel_default(channel) as u32; cap];
        }
        match buffer.channel_data(channel) {
            ChannelData::U8(v) => v.iter().map(|&x| x as u32).collect(),
            ChannelData::U16(v) => v.iter().map(|&x| x as u32).collect(),
            ChannelData::U32(v) => {
                let mut out = Vec::with_capacity(cap.max(v.len()));
                out.extend_from_slice(v);
                out
            }
            ChannelData::U64(v) => v.iter().map(|&x| x as u32).collect(),
        }
    }

    /// Resolve the voxel slice the cubes free function consumes (`&[u32]`).
    /// When the channel is materialized 32-bit, returns a zero-copy borrow of
    /// the backing store (mirrors C++ `raw_channel.reinterpret_cast_to<const
    /// uint32_t>()`, `voxel_mesher_cubes.cpp:844`); otherwise falls back to a
    /// single-pass widen/copy over the `ChannelData` variants
    /// ([`Self::extract_voxel_slice`]).
    fn voxel_slice<'a>(buffer: &'a VoxelBuffer, channel: usize) -> std::borrow::Cow<'a, [u32]> {
        if let Some(slice) = buffer.channel_typed_slice::<u32>(channel) {
            std::borrow::Cow::Borrowed(slice)
        } else {
            std::borrow::Cow::Owned(Self::extract_voxel_slice(buffer, channel))
        }
    }
}

impl VoxelMesher for CubesMesher {
    fn build(&self, output: &mut MesherOutput, input: &MesherInput<'_>) {
        use crate::meshers::cubes::greedy::MATERIAL_COUNT;
        // The channel includes the halo. A uniform value gives the same
        // opacity on both sides of every face, even with a custom palette.
        if input.voxels.is_uniform(self.type_channel) {
            for material in 0..MATERIAL_COUNT {
                output.surfaces.push(Surface::new(
                    SurfaceArrays::Cubes(Default::default()),
                    material as u16,
                ));
            }
            return;
        }
        let voxels = Self::voxel_slice(input.voxels, self.type_channel);
        let size = input.voxels.size();
        let block_size = [size.x, size.y, size.z];

        // CUBES-1 parity: dispatch color function by color_mode. C++ defaults
        // to COLOR_RAW which interprets the voxel value as packed RGBA.
        let depth = input.voxels.channel_depth(self.type_channel);
        let palette = &self.palette;
        let color_mode = self.color_mode;
        let color_func = move |raw: u32| match color_mode {
            CubesColorMode::Raw => match depth {
                crate::storage::ChannelDepth::Bit8 => crate::math::Color8::from_u8(raw as u8),
                crate::storage::ChannelDepth::Bit16 => crate::math::Color8::from_u16(raw as u16),
                _ => crate::math::Color8::from_u32(raw),
            },
            CubesColorMode::Palette => palette.get_color8(raw as u8),
            // Raw index in red, palette alpha in alpha; equal indices (with
            // equal palette alpha) still greedy-merge, matching upstream.
            CubesColorMode::ShaderPalette => {
                let entry = palette.get_color8(raw as u8);
                crate::math::Color8::new(raw as u8, 0, 0, entry.a)
            }
        };

        let mut arrays: [crate::meshers::cubes::arrays::CubesArrays; MATERIAL_COUNT] =
            Default::default();
        if self.greedy
            && self.packed_face_masks.unwrap_or_else(|| {
                crate::meshers::cubes::greedy::prefer_packed(&voxels, block_size, color_func)
            })
        {
            crate::meshers::cubes::greedy::build_packed_cubes(
                &mut arrays,
                &voxels,
                block_size,
                color_func,
            );
        } else if self.greedy {
            crate::meshers::cubes::greedy::build_greedy_cubes(
                &mut arrays,
                &voxels,
                block_size,
                color_func,
            );
        } else {
            crate::meshers::cubes::simple::build_simple_cubes(
                &mut arrays,
                &voxels,
                block_size,
                color_func,
            );
        }

        // Two surfaces: opaque (index 0) and transparent (index 1). Both are
        // always emitted to match the C++ `Output::surfaces` shape; the
        // terrain layer can drop empty ones.
        output.surfaces.push(Surface::new(
            SurfaceArrays::Cubes(std::mem::take(&mut arrays[0])),
            0,
        ));
        output.surfaces.push(Surface::new(
            SurfaceArrays::Cubes(std::mem::take(&mut arrays[1])),
            1,
        ));
    }

    fn minimum_padding(&self) -> u32 {
        crate::meshers::cubes::greedy::PADDING as u32
    }

    fn maximum_padding(&self) -> u32 {
        crate::meshers::cubes::greedy::PADDING as u32
    }

    fn used_channels_mask(&self) -> u32 {
        1u32 << self.type_channel
    }

    fn supports_lod(&self) -> bool {
        false
    }
}

/// Voxel-model blocky mesher wrapping the existing `blocky::mesher::generate_mesh`
/// free function. Reads the `Type` channel as 16-bit voxel ids, looks up each
/// id in a [`BakedLibrary`] (voxel model library + side-culling matrix), and
/// emits one surface per material the library uses. A block with a mesh also
/// gets a shadow occluder over each of the sides it was asked to cover, when
/// opaque voxels cover them whole.
///
/// The library is shared via `Arc` so multiple terrain instances can use the
/// same baked data without re-baking. A library built with
/// [`BakedLibrary::default`] is empty (no models); callers must populate it
/// and run [`blocky::bake_library`] before passing it in.
pub struct BlockyMesher {
    type_channel: usize,
    library: std::sync::Arc<crate::meshers::blocky::baked_library::BakedLibrary>,
    settings: std::sync::Arc<BlockyMesherSettings>,
}

/// The settings of a blocky mesher besides its library. A terrain reads them
/// at each block it meshes, and they are shared with whatever configures the
/// mesher, so that a change reaches the next block, as upstream's does.
#[derive(Debug)]
pub struct BlockyMesherSettings {
    /// 0fps-style corner ambient occlusion toggle (C++ default `true`).
    bake_occlusion: std::sync::atomic::AtomicBool,
    /// The bits of the AO strength (C++ default `0.8`).
    baked_occlusion_darkness: std::sync::atomic::AtomicU32,
    /// The sides a block gets a shadow occluder over: one bit per
    /// `VoxelMesherBlocky::Side`, negative X first, and none by default.
    shadow_occluders_mask: std::sync::atomic::AtomicU8,
    /// A [`TintMode`]: whether the color channel multiplies the colors of the
    /// models.
    tint_mode: std::sync::atomic::AtomicU8,
}

impl Default for BlockyMesherSettings {
    fn default() -> Self {
        Self {
            bake_occlusion: std::sync::atomic::AtomicBool::new(true),
            baked_occlusion_darkness: std::sync::atomic::AtomicU32::new(0.8f32.to_bits()),
            shadow_occluders_mask: std::sync::atomic::AtomicU8::new(0),
            tint_mode: std::sync::atomic::AtomicU8::new(0),
        }
    }
}

impl BlockyMesherSettings {
    /// Whether the corner ambient occlusion is baked, and its strength.
    pub fn occlusion(&self) -> (bool, f32) {
        use std::sync::atomic::Ordering::Relaxed;
        (
            self.bake_occlusion.load(Relaxed),
            f32::from_bits(self.baked_occlusion_darkness.load(Relaxed)),
        )
    }

    /// Bake the corner ambient occlusion into the vertex colors or not, at
    /// `darkness` in 0..1, as the C++ setter clamps it.
    pub fn set_occlusion(&self, enabled: bool, darkness: f32) {
        use std::sync::atomic::Ordering::Relaxed;
        self.bake_occlusion.store(enabled, Relaxed);
        self.baked_occlusion_darkness
            .store(darkness.clamp(0.0, 1.0).to_bits(), Relaxed);
    }

    /// The sides a block gets a shadow occluder over, one bit per
    /// `VoxelMesherBlocky::Side`, and none where no bit is set.
    pub fn shadow_occluders_mask(&self) -> u8 {
        self.shadow_occluders_mask
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    /// See [`shadow_occluders_mask`](Self::shadow_occluders_mask).
    pub fn set_shadow_occluders_mask(&self, mask: u8) {
        self.shadow_occluders_mask
            .store(mask, std::sync::atomic::Ordering::Relaxed);
    }

    /// What multiplies the colors of the models.
    pub fn tint_mode(&self) -> TintMode {
        match self.tint_mode.load(std::sync::atomic::Ordering::Relaxed) {
            1 => TintMode::Raw,
            _ => TintMode::None,
        }
    }

    /// Multiply the colors of the models by what `mode` reads.
    pub fn set_tint_mode(&self, mode: TintMode) {
        self.tint_mode.store(
            u8::from(mode == TintMode::Raw),
            std::sync::atomic::Ordering::Relaxed,
        );
    }
}

impl BlockyMesher {
    /// Build a mesher around a pre-baked library. The library must already
    /// have run `blocky::bake_library` so its side-culling matrix is valid.
    pub fn new(
        library: std::sync::Arc<crate::meshers::blocky::baked_library::BakedLibrary>,
    ) -> Self {
        Self {
            type_channel: ChannelId::Type.index(),
            library,
            settings: std::sync::Arc::new(BlockyMesherSettings::default()),
        }
    }

    /// Build the mesher over `settings`, which it then shares with whoever
    /// else holds them.
    pub fn with_settings(mut self, settings: std::sync::Arc<BlockyMesherSettings>) -> Self {
        self.settings = settings;
        self
    }

    pub fn with_type_channel(mut self, channel: usize) -> Self {
        self.type_channel = channel;
        self
    }

    pub fn with_occlusion(self, enabled: bool, darkness: f32) -> Self {
        self.settings.set_occlusion(enabled, darkness);
        self
    }

    /// Give a block a shadow occluder over each side of `mask` that opaque
    /// voxels cover whole, for a light to cast a shadow from. The bits follow
    /// `VoxelMesherBlocky::Side`: negative X is 0, positive X 1, negative Y 2,
    /// positive Y 3, negative Z 4 and positive Z 5.
    pub fn with_shadow_occluders(self, mask: u8) -> Self {
        self.settings.set_shadow_occluders_mask(mask);
        self
    }

    /// Multiply the color of each model by what [`TintMode`] reads.
    pub fn with_tint_mode(self, mode: TintMode) -> Self {
        self.settings.set_tint_mode(mode);
        self
    }

    /// Per-voxel narrowing (`u64 → u16`) of a channel stored in 32 or 64 bits:
    /// [`TypeIds::of`] borrows a channel of 8 or 16 bits, and the blocky mesher
    /// only reads the low 16 bits of any channel, as the C++ does.
    fn extract_voxel_slice(buffer: &VoxelBuffer, channel: usize) -> Vec<u16> {
        let size = buffer.size();
        let mut out = Vec::with_capacity((size.x as usize) * (size.y as usize) * (size.z as usize));
        for z in 0..size.z {
            for x in 0..size.x {
                for y in 0..size.y {
                    out.push(buffer.get_voxel(x, y, z, channel) as u16);
                }
            }
        }
        out
    }
}

/// The type channel of a buffer as the slice the blocky mesher and its
/// occluder generator read. The depth is dispatched once here: a channel
/// stored in 8 or 16 bits is borrowed without a copy, in the ZXY layout
/// `generate_mesh` indexes; one kept as a single value, or stored in 32 or 64
/// bits, is narrowed into a fresh `Vec<u16>`.
enum TypeIds<'a> {
    U8(&'a [u8]),
    U16(&'a [u16]),
    Narrowed(Vec<u16>),
}

impl<'a> TypeIds<'a> {
    fn of(buffer: &'a VoxelBuffer, channel: usize) -> Self {
        // A channel kept as one value is built in full: the mesher indexes the
        // slice directly, with no bounds check.
        if buffer.channel_compression(channel) == Compression::Uniform {
            let size = buffer.size();
            let count = (size.x as usize) * (size.y as usize) * (size.z as usize);
            return Self::Narrowed(vec![buffer.channel_default(channel) as u16; count]);
        }
        match buffer.channel_data(channel) {
            ChannelData::U8(ids) => Self::U8(ids),
            ChannelData::U16(ids) => Self::U16(ids),
            _ => Self::Narrowed(BlockyMesher::extract_voxel_slice(buffer, channel)),
        }
    }
}

impl VoxelMesher for BlockyMesher {
    fn build(&self, output: &mut MesherOutput, input: &MesherInput<'_>) {
        let size = input.voxels.size();
        let padding = 2 * crate::meshers::blocky::mesher::PADDING;
        if size.x <= padding || size.y <= padding || size.z <= padding {
            return;
        }
        let material_count = self.library.indexed_materials_count.max(1) as usize;
        let mut arrays: Vec<crate::meshers::blocky::mesher::BlockyArrays> =
            (0..material_count).map(|_| Default::default()).collect();
        let mut collision_arrays = input
            .collision_hint
            .then(crate::meshers::blocky::mesher::BlockyArrays::default);
        // Preserve the empty material slots and collision output of the
        // regular path while avoiding a dense ID buffer and AO traversal.
        if input.voxels.channel_compression(self.type_channel) == Compression::Uniform
            && input.voxels.channel_default(self.type_channel) as u16
                == crate::meshers::blocky::baked_library::AIR_ID
        {
            if input.collision_hint {
                output.collision_surface.positions.clear();
                output.collision_surface.indices.clear();
            }
            output.surfaces.extend(
                arrays
                    .into_iter()
                    .enumerate()
                    .map(|(index, array)| Surface::new(SurfaceArrays::Blocky(array), index as u16)),
            );
            return;
        }
        let (bake_occlusion, baked_occlusion_darkness) = self.settings.occlusion();
        let tint = TintSampler::create(input.voxels, self.settings.tint_mode());
        let ids = TypeIds::of(input.voxels, self.type_channel);

        macro_rules! mesh {
            ($ids:expr) => {
                generate_mesh_tinted(
                    &mut arrays,
                    collision_arrays.as_mut(),
                    $ids,
                    size,
                    &self.library,
                    bake_occlusion,
                    baked_occlusion_darkness,
                    &tint,
                )
            };
        }
        match &ids {
            TypeIds::U8(ids) => mesh!(ids),
            TypeIds::U16(ids) => mesh!(ids),
            TypeIds::Narrowed(ids) => mesh!(ids),
        }
        if let Some(collision_arrays) = collision_arrays {
            output.collision_surface.positions = collision_arrays.positions;
            output.collision_surface.indices = collision_arrays.indices;
        }
        for (material_index, arrays) in arrays.into_iter().enumerate() {
            output.surfaces.push(Surface::new(
                SurfaceArrays::Blocky(arrays),
                material_index as u16,
            ));
        }

        // As the C++ does, only a block with a mesh gets occluders: none are
        // made for empty space, so no neighbor of a block has to be read.
        let shadow_occluders_mask = self.settings.shadow_occluders_mask();
        if shadow_occluders_mask != 0 && !output.is_empty() {
            let mut occluders = ShadowOccluderArrays::default();
            macro_rules! occlude {
                ($ids:expr) => {
                    generate_shadow_occluders(
                        &mut occluders,
                        $ids,
                        size,
                        &self.library,
                        shadow_occluders_mask,
                    )
                };
            }
            match &ids {
                TypeIds::U8(ids) => occlude!(ids),
                TypeIds::U16(ids) => occlude!(ids),
                TypeIds::Narrowed(ids) => occlude!(ids),
            }
            output.shadow_occluder = occluders;
        }
    }

    fn minimum_padding(&self) -> u32 {
        crate::meshers::blocky::mesher::PADDING as u32
    }

    fn maximum_padding(&self) -> u32 {
        crate::meshers::blocky::mesher::PADDING as u32
    }

    fn used_channels_mask(&self) -> u32 {
        let tint =
            u32::from(self.settings.tint_mode() == TintMode::Raw) << ChannelId::Color.index();
        (1u32 << self.type_channel) | tint
    }

    fn supports_lod(&self) -> bool {
        false
    }

    fn is_generating_collision_surface(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::{
        checked_regular_collision_prefix_ends, BlockyMesher, BlockyMesherSettings, CubesColorMode,
        CubesMesher, MeshArrays, TintMode, TransvoxelMesher, TRANSVOXEL_SAMPLE_COUNT,
    };
    use crate::constants::cube_tables::{Side, CORNER_POSITION, SIDE_CORNERS, SIDE_QUAD_TRIANGLES};
    use crate::math::{Box3i, Vector2f, Vector3f, Vector3i};
    use crate::meshers::blocky::baked_library::{BakedLibrary, BakedModel};
    use crate::meshers::blocky::SideSurface;
    use crate::meshers::transvoxel::structures::LodAttrib;
    use crate::meshers::transvoxel::texturing::TexturingMode;
    use crate::meshers::transvoxel::{MAX_PADDING, MIN_PADDING};
    use crate::meshers::{MesherInput, MesherOutput, SurfaceArrays, VoxelMesher};
    use crate::storage::{ChannelDepth, ChannelId, VoxelBuffer, VoxelFormat};

    /// Build a `VoxelBuffer` of `inner³` voxels (padded with the transvoxel
    /// halo) containing an SDF sphere of `radius`, centred in the inner
    /// region. SDF convention: positive = outside (matches `SDF_FAR_OUTSIDE`).
    fn sphere_buffer(inner: i32, radius: f32) -> VoxelBuffer {
        let padded = inner + MIN_PADDING + MAX_PADDING;
        let mut buf = VoxelBuffer::with_size(Vector3i::splat(padded));
        let mut format = VoxelFormat::new();
        format.depths[ChannelId::Sdf.index()] = ChannelDepth::Bit32;
        format.configure_buffer(&mut buf);

        let centre = (inner as f32) * 0.5;
        for z in 0..padded {
            for x in 0..padded {
                for y in 0..padded {
                    let ix = x as f32 - MIN_PADDING as f32;
                    let iy = y as f32 - MIN_PADDING as f32;
                    let iz = z as f32 - MIN_PADDING as f32;
                    let distance =
                        ((ix - centre).powi(2) + (iy - centre).powi(2) + (iz - centre).powi(2))
                            .sqrt()
                            - radius;
                    buf.set_voxel_f(distance, x, y, z, ChannelId::Sdf.index());
                }
            }
        }
        buf
    }

    #[test]
    fn transvoxel_mesher_produces_substantial_geometry_for_sphere() {
        let mesher = TransvoxelMesher::new();
        let voxels = sphere_buffer(16, 6.0);
        let input = MesherInput::new(&voxels, Vector3i::zero(), 0);

        let mut output = MesherOutput::default();
        mesher.build(&mut output, &input);

        assert_eq!(output.surfaces.len(), 1);
        // The transvoxel sphere test in tests/transvoxel_sphere.rs asserts
        // > 100 vertices for the same configuration. Mirror that floor.
        let total_vertices = output.total_vertex_count();
        assert!(
            total_vertices > 100,
            "expected substantial mesh for an r=6 sphere in 16³ block, got {total_vertices}"
        );
        assert!(output.total_triangle_count() > 0);
    }

    #[test]
    fn transvoxel_mesher_emits_empty_surface_for_uniform_outside_volume() {
        // A buffer filled entirely with SDF_FAR_OUTSIDE (all air) has no
        // surface-crossing cells and produces an empty mesh.
        let mesher = TransvoxelMesher::new();
        let mut voxels = VoxelBuffer::with_size(Vector3i::splat(16));
        let mut format = VoxelFormat::new();
        format.depths[ChannelId::Sdf.index()] = ChannelDepth::Bit32;
        format.configure_buffer(&mut voxels);
        let input = MesherInput::new(&voxels, Vector3i::zero(), 0);

        let mut output = MesherOutput::default();
        mesher.build(&mut output, &input);

        assert_eq!(output.surfaces.len(), 1);
        assert_eq!(output.total_triangle_count(), 0);
    }

    #[test]
    fn transvoxel_mesher_fast_paths_uniform_sdf_without_sampling() {
        TRANSVOXEL_SAMPLE_COUNT.with(|samples| samples.set(0));

        let mesher = TransvoxelMesher::new();
        let mut voxels = VoxelBuffer::with_size(Vector3i::splat(16));
        let mut format = VoxelFormat::new();
        format.depths[ChannelId::Sdf.index()] = ChannelDepth::Bit32;
        format.configure_buffer(&mut voxels);
        assert!(voxels.is_uniform(ChannelId::Sdf.index()));

        let input = MesherInput::new(&voxels, Vector3i::zero(), 0);
        let mut output = MesherOutput::default();
        mesher.build(&mut output, &input);

        let sample_count = TRANSVOXEL_SAMPLE_COUNT.with(|samples| samples.get());
        assert_eq!(sample_count, 0);
        assert_eq!(output.surfaces.len(), 1);
        assert_eq!(output.total_triangle_count(), 0);
    }

    #[test]
    fn transvoxel_mesher_padding_matches_algorithm_constants() {
        let mesher = TransvoxelMesher::new();
        assert_eq!(mesher.minimum_padding(), MIN_PADDING as u32);
        assert_eq!(mesher.maximum_padding(), MAX_PADDING as u32);
        assert_eq!(mesher.used_channels_mask(), 1u32 << ChannelId::Sdf.index());
    }

    /// Verify the mesher is `Send + Sync` (required by `VoxelMesher`) so it
    /// can live behind `Arc<dyn VoxelMesher>` in MeshingDependency.
    #[test]
    fn transvoxel_mesher_is_send_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<TransvoxelMesher>();
    }

    /// The typed SDF-input path (B1) must produce byte-identical mesh arrays to
    /// the legacy dyn-dispatch path, for every supported SDF depth. This guards
    /// against sign-conversion / clamp regressions when the per-type
    /// `SdfSample::to_sdf_f32` is edited.
    #[test]
    fn transvoxel_typed_input_matches_dyn_input_per_depth() {
        use super::{SdfSample, TypedSdfInput, VoxelBufferTransvoxelInput};
        use crate::meshers::transvoxel::{build_regular_mesh, BuildRegularMeshParams};

        fn mesh_both<T>(voxels: &VoxelBuffer, channel: usize) -> (MeshArrays, MeshArrays)
        where
            T: SdfSample + bytemuck::Pod,
        {
            let params = BuildRegularMeshParams::default();
            let slice = voxels
                .channel_typed_slice::<T>(channel)
                .expect("typed slice must be available for a materialized channel");
            let typed_input = TypedSdfInput {
                slice,
                block_size: voxels.size(),
            };
            let mut cache_a = crate::meshers::transvoxel::Cache::default();
            let mut a = MeshArrays::default();
            build_regular_mesh(&typed_input, &params, &mut cache_a, &mut a);

            let dyn_input = VoxelBufferTransvoxelInput::new(voxels, channel);
            let mut cache_b = crate::meshers::transvoxel::Cache::default();
            let mut b = MeshArrays::default();
            build_regular_mesh(&dyn_input, &params, &mut cache_b, &mut b);
            (a, b)
        }

        let channel = ChannelId::Sdf.index();
        for depth in [ChannelDepth::Bit8, ChannelDepth::Bit16, ChannelDepth::Bit32] {
            // Build a sphere in a 16³ block (padded) at this depth.
            let padded = 16 + MIN_PADDING + MAX_PADDING;
            let mut voxels = VoxelBuffer::with_size(Vector3i::splat(padded));
            let mut format = VoxelFormat::new();
            format.depths[channel] = depth;
            format.configure_buffer(&mut voxels);
            let centre = 8.0f32;
            for z in 0..padded {
                for x in 0..padded {
                    for y in 0..padded {
                        let ix = x as f32 - MIN_PADDING as f32;
                        let iy = y as f32 - MIN_PADDING as f32;
                        let iz = z as f32 - MIN_PADDING as f32;
                        let d =
                            ((ix - centre).powi(2) + (iy - centre).powi(2) + (iz - centre).powi(2))
                                .sqrt()
                                - 6.0;
                        voxels.set_voxel_f(d, x, y, z, channel);
                    }
                }
            }
            let (typed, dyn_) = match depth {
                ChannelDepth::Bit8 => mesh_both::<i8>(&voxels, channel),
                ChannelDepth::Bit16 => mesh_both::<i16>(&voxels, channel),
                ChannelDepth::Bit32 => mesh_both::<f32>(&voxels, channel),
                ChannelDepth::Bit64 => unreachable!(),
            };
            assert_eq!(
                typed.vertices, dyn_.vertices,
                "vertex mismatch at {depth:?}"
            );
            assert_eq!(typed.normals, dyn_.normals, "normal mismatch at {depth:?}");
            assert_eq!(
                typed.lod_data, dyn_.lod_data,
                "lod data mismatch at {depth:?}"
            );
            assert_eq!(typed.indices, dyn_.indices, "index mismatch at {depth:?}");
            // And both must produce real geometry (sanity, not empty).
            assert!(!typed.vertices.is_empty(), "no vertices at {depth:?}");
        }
    }

    #[test]
    fn transvoxel_lod_hint_produces_transition_geometry() {
        // When lod_hint=true, TransvoxelMesher should build transition meshes
        // on the 6 faces, producing more vertices than regular-only. Use a
        // large sphere that intersects the block boundary so transition cells
        // actually cross the isolevel.
        let mesher = TransvoxelMesher::new();
        let voxels = sphere_buffer(16, 12.0);

        let mut input_no_lod = MesherInput::new(&voxels, Vector3i::zero(), 0);
        input_no_lod.lod_hint = false;
        let mut out_no_lod = MesherOutput::default();
        mesher.build(&mut out_no_lod, &input_no_lod);
        let verts_no_lod = out_no_lod.total_vertex_count();

        let mut input_lod = MesherInput::new(&voxels, Vector3i::zero(), 0);
        input_lod.lod_hint = true;
        let mut out_lod = MesherOutput::default();
        mesher.build(&mut out_lod, &input_lod);
        let verts_lod = out_lod.total_vertex_count();

        // Transition meshes add vertices on the LOD seam faces.
        assert!(
            verts_lod > verts_no_lod,
            "lod_hint should produce more vertices (transition geometry): lod={verts_lod} vs no_lod={verts_no_lod}"
        );
    }

    /// `with_edge_clamp_margin` must reach `BuildRegularMeshParams`: clamping
    /// moves interpolated vertices away from cell corners, so a clamped build
    /// produces different vertex positions (same topology) than an unclamped
    /// one. Out-of-range margins are clamped to the [0, 0.5] contract.
    #[test]
    fn transvoxel_edge_clamp_margin_builder_reaches_build_params() {
        let voxels = sphere_buffer(16, 6.0);

        let build = |margin: f32| -> (f32, Vec<crate::math::Vector3f>) {
            let mesher = TransvoxelMesher::new().with_edge_clamp_margin(margin);
            assert_eq!(mesher.edge_clamp_margin(), margin.clamp(0.0, 0.5));
            let input = MesherInput::new(&voxels, Vector3i::zero(), 0);
            let mut output = MesherOutput::default();
            mesher.build(&mut output, &input);
            match &output.surfaces[0].arrays {
                SurfaceArrays::Transvoxel(arrays) => {
                    (mesher.edge_clamp_margin(), arrays.vertices.clone())
                }
                _ => unreachable!(),
            }
        };

        let unclamped = build(0.0);
        let clamped = build(0.5);
        assert!(!unclamped.1.is_empty() && !clamped.1.is_empty());
        assert_ne!(
            unclamped.1, clamped.1,
            "edge clamping must change the mesh (positions and/or reuse-driven count)"
        );
        // Values outside [0, 0.5] clamp to the boundaries.
        let over = build(2.0);
        assert_eq!(over.0, 0.5);
        assert_eq!(over.1, clamped.1);
        let negative = build(-1.0);
        assert_eq!(negative.0, 0.0);
        assert_eq!(negative.1, unclamped.1);
        // Core default stays 0.0 (the parity goldens were generated with it).
        assert_eq!(TransvoxelMesher::new().edge_clamp_margin(), 0.0);
    }

    /// `with_transitions_enabled(false)` suppresses the lod_hint transition
    /// passes: the output must equal a plain regular-only build.
    #[test]
    fn transvoxel_transitions_disabled_suppresses_transition_geometry() {
        let voxels = sphere_buffer(16, 12.0);

        let mut input_regular = MesherInput::new(&voxels, Vector3i::zero(), 0);
        input_regular.lod_hint = false;
        let mut out_regular = MesherOutput::default();
        TransvoxelMesher::new().build(&mut out_regular, &input_regular);

        let mesher = TransvoxelMesher::new().with_transitions_enabled(false);
        assert!(!mesher.transitions_enabled());
        let mut input_lod = MesherInput::new(&voxels, Vector3i::zero(), 0);
        input_lod.lod_hint = true;
        let mut out_lod = MesherOutput::default();
        mesher.build(&mut out_lod, &input_lod);

        assert_eq!(
            out_lod.total_vertex_count(),
            out_regular.total_vertex_count(),
            "disabled transitions must reduce lod_hint output to the regular mesh"
        );
        // Default stays enabled (parity goldens and the terrain LOD runtime
        // rely on it).
        assert!(TransvoxelMesher::new().transitions_enabled());
    }

    /// `build_transition_mesh_for_direction` produces only the transition
    /// geometry for one side: fewer vertices than the full lod_hint build, and
    /// nothing for a uniform (all-air) buffer or an invalid direction.
    #[test]
    fn transvoxel_transition_only_build_covers_single_direction() {
        let mesher = TransvoxelMesher::new();
        let voxels = sphere_buffer(16, 12.0);

        let input = MesherInput::new(&voxels, Vector3i::zero(), 0);
        let arrays = mesher.build_transition_mesh_for_direction(&input, 0);
        assert!(
            !arrays.vertices.is_empty(),
            "a boundary-crossing sphere should produce transition vertices on side 0"
        );

        let mut air = VoxelBuffer::with_size(Vector3i::splat(16));
        let mut format = VoxelFormat::new();
        format.depths[ChannelId::Sdf.index()] = ChannelDepth::Bit32;
        format.configure_buffer(&mut air);
        let air_input = MesherInput::new(&air, Vector3i::zero(), 0);
        assert!(mesher
            .build_transition_mesh_for_direction(&air_input, 0)
            .vertices
            .is_empty());
        // Out-of-range directions yield empty arrays instead of panicking.
        let bad = MesherInput::new(&voxels, Vector3i::zero(), 0);
        assert!(mesher
            .build_transition_mesh_for_direction(&bad, 6)
            .vertices
            .is_empty());
    }

    #[test]
    fn transvoxel_collision_hint_populates_collision_submesh_range() {
        let mesher = TransvoxelMesher::new();
        let voxels = sphere_buffer(16, 6.0);
        let mut input = MesherInput::new(&voxels, Vector3i::zero(), 0);
        input.collision_hint = true;

        let mut output = MesherOutput::default();
        mesher.build(&mut output, &input);

        assert!(mesher.is_generating_collision_surface());
        assert!(output.total_triangle_count() > 0);
        assert!(output.collision_surface.submesh_vertex_end > 0);
        assert!(output.collision_surface.submesh_index_end > 0);
    }

    #[test]
    fn checked_collision_prefix_preserves_absent_sentinels_for_empty_or_overflow() {
        assert_eq!(checked_regular_collision_prefix_ends(8, 0), None);
        assert_eq!(
            checked_regular_collision_prefix_ends(12, 18),
            Some((12, 18))
        );

        let too_large = (i32::MAX as usize) + 1;
        assert_eq!(checked_regular_collision_prefix_ends(too_large, 18), None);
        assert_eq!(checked_regular_collision_prefix_ends(12, too_large), None);
    }

    #[test]
    fn collision_prefix_excludes_transition_indices() {
        let mesher = TransvoxelMesher::new();
        let voxels = sphere_buffer(16, 12.0);
        let mut input = MesherInput::new(&voxels, Vector3i::zero(), 0);
        input.collision_hint = true;
        input.lod_hint = true;

        let mut output = MesherOutput::default();
        mesher.build(&mut output, &input);

        let arrays = match &output.surfaces[0].arrays {
            SurfaceArrays::Transvoxel(arrays) => arrays,
            _ => unreachable!(),
        };
        let vertex_end = usize::try_from(output.collision_surface.submesh_vertex_end).unwrap();
        let index_end = usize::try_from(output.collision_surface.submesh_index_end).unwrap();
        assert!(arrays.vertices.len() > vertex_end);
        assert!(arrays.indices.len() > index_end);
        assert!(arrays.indices[..index_end]
            .iter()
            .all(|&index| usize::try_from(index).is_ok_and(|index| index < vertex_end)));
    }

    #[test]
    fn every_transvoxel_vertex_has_one_custom0_rgba() {
        let mesher = TransvoxelMesher::new();
        let voxels = sphere_buffer(16, 12.0);
        let mut input = MesherInput::new(&voxels, Vector3i::zero(), 0);
        input.lod_hint = true;

        let mut output = MesherOutput::default();
        mesher.build(&mut output, &input);

        let arrays = match &output.surfaces[0].arrays {
            SurfaceArrays::Transvoxel(arrays) => arrays,
            _ => unreachable!(),
        };
        let custom0 = arrays
            .lod_data
            .iter()
            .copied()
            .map(|attrib| attrib.custom0_rgba())
            .collect::<Vec<_>>();
        assert_eq!(custom0.len(), arrays.vertices.len());
    }

    #[test]
    fn empty_transvoxel_collision_prefix_keeps_absent_sentinels() {
        let mesher = TransvoxelMesher::new();
        let mut voxels = VoxelBuffer::with_size(Vector3i::splat(16));
        let mut format = VoxelFormat::new();
        format.depths[ChannelId::Sdf.index()] = ChannelDepth::Bit32;
        format.configure_buffer(&mut voxels);
        let mut input = MesherInput::new(&voxels, Vector3i::zero(), 0);
        input.collision_hint = true;
        input.lod_hint = true;

        let mut output = MesherOutput::default();
        mesher.build(&mut output, &input);

        assert!(output.is_empty());
        assert_eq!(output.collision_surface.submesh_vertex_end, -1);
        assert_eq!(output.collision_surface.submesh_index_end, -1);
    }

    /// Vertex positions should land in world space (origin_in_voxels offset
    /// applied). The transvoxel free function uses scaled block-local coords;
    /// the wrapper currently forwards them as-is — so for `lod_index==0` and
    /// a zero origin, positions should still be non-negative within the block.
    #[test]
    fn transvoxel_mesher_vertex_positions_are_within_block_for_zero_origin() {
        let mesher = TransvoxelMesher::new();
        let voxels = sphere_buffer(16, 6.0);
        let input = MesherInput::new(&voxels, Vector3i::zero(), 0);

        let mut output = MesherOutput::default();
        mesher.build(&mut output, &input);

        let arrays = match &output.surfaces[0].arrays {
            SurfaceArrays::Transvoxel(a) => a,
            _ => unreachable!(),
        };
        let padded_extent = (16 + MIN_PADDING + MAX_PADDING) as f32;
        assert!(arrays.vertices.iter().all(|p| {
            let Vector3f { x, y, z } = *p;
            x >= 0.0
                && y >= 0.0
                && z >= 0.0
                && x < padded_extent
                && y < padded_extent
                && z < padded_extent
        }));
    }

    // ------------------------------------------------------------------
    // The transition passes of a block built with `lod_hint`
    // ------------------------------------------------------------------

    /// Deterministic random values, so that the random blocks of the stream
    /// are the same in every run and in every build of the crate.
    struct StreamRandom(u64);

    impl StreamRandom {
        fn next_u32(&mut self) -> u32 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (self.0 >> 32) as u32
        }

        /// A value in `0..bound`.
        fn below(&mut self, bound: u32) -> u32 {
            self.next_u32() % bound
        }

        /// A value in `[-1, 1)`.
        fn signed(&mut self) -> f32 {
            (self.next_u32() >> 8) as f32 * (2.0 / 16_777_216.0) - 1.0
        }

        /// A value in `[lo, hi)`.
        fn between(&mut self, lo: f32, hi: f32) -> f32 {
            lo + (hi - lo) * (self.signed() + 1.0) * 0.5
        }
    }

    /// One block of the stream: its voxels, and what the mesher is given for
    /// them. `empty_regular_mesh` is the class the block is of: the early-out
    /// is about a block whose regular mesh has no vertex and no index.
    struct StreamBlock {
        name: String,
        voxels: VoxelBuffer,
        texturing: TexturingMode,
        ignore_air: bool,
        lod_index: u8,
        edge_clamp_margin: f32,
        mesh_optimization: Option<(f32, f32)>,
        collision_hint: bool,
        empty_regular_mesh: bool,
    }

    /// What one build of the stream gives: the five arrays, and where the
    /// collision prefix of the regular mesh ends in them.
    struct StreamMesh {
        arrays: MeshArrays,
        collision: (i32, i32),
    }

    impl StreamBlock {
        fn new(name: &str, voxels: VoxelBuffer, empty_regular_mesh: bool) -> Self {
            Self {
                name: name.to_string(),
                voxels,
                texturing: TexturingMode::None,
                ignore_air: false,
                lod_index: 0,
                edge_clamp_margin: 0.0,
                mesh_optimization: None,
                collision_hint: false,
                empty_regular_mesh,
            }
        }

        /// Mesh the block in `mode`, after values that differ from voxel to
        /// voxel are written into the channels the mode reads.
        fn textured(
            mut self,
            mode: TexturingMode,
            ignore_air: bool,
            random: &mut StreamRandom,
        ) -> Self {
            write_stream_textures(&mut self.voxels, mode, random);
            self.texturing = mode;
            self.ignore_air = ignore_air;
            self.name.push_str(match (mode, ignore_air) {
                (TexturingMode::Mixel4S4, true) => "_mixel4_air",
                (TexturingMode::Mixel4S4, false) => "_mixel4",
                (TexturingMode::SingleS4, _) => "_single",
                _ => "_untextured",
            });
            self
        }

        /// Mesh the block in `mode` over its texture channels as they are,
        /// each of one value.
        fn textured_of_one_value(mut self, mode: TexturingMode) -> Self {
            if mode == TexturingMode::SingleS4 {
                self.voxels
                    .set_channel_depth(ChannelId::Indices.index(), ChannelDepth::Bit8);
            }
            self.texturing = mode;
            self.name.push_str("_textures_of_one_value");
            self
        }

        fn at_lod(mut self, lod_index: u8) -> Self {
            self.lod_index = lod_index;
            self.name.push_str(&format!("_lod{lod_index}"));
            self
        }

        fn with_margin(mut self, edge_clamp_margin: f32) -> Self {
            self.edge_clamp_margin = edge_clamp_margin;
            self.name.push_str("_margin");
            self
        }

        fn optimized(mut self, target_ratio: f32, error_threshold: f32) -> Self {
            self.mesh_optimization = Some((target_ratio, error_threshold));
            self.name.push_str("_optimized");
            self
        }

        fn with_collision(mut self) -> Self {
            self.collision_hint = true;
            self.name.push_str("_collision");
            self
        }
    }

    /// Build one block through the mesher's cache of the current thread, with
    /// the hint of a variable-LOD context when `lod_hint`.
    fn build_stream_block(block: &StreamBlock, lod_hint: bool) -> StreamMesh {
        let mut input = MesherInput::new(&block.voxels, Vector3i::zero(), block.lod_index);
        input.lod_hint = lod_hint;
        input.collision_hint = block.collision_hint;
        let mut mesher = TransvoxelMesher::new()
            .with_edge_clamp_margin(block.edge_clamp_margin)
            .with_texturing(block.texturing, block.ignore_air);
        if let Some((target_ratio, error_threshold)) = block.mesh_optimization {
            mesher = mesher.with_mesh_optimization(target_ratio, error_threshold);
        }
        let mut output = MesherOutput::default();
        mesher.build(&mut output, &input);
        assert_eq!(output.surfaces.len(), 1, "{}: one surface", block.name);
        let arrays = match output.surfaces.swap_remove(0).arrays {
            SurfaceArrays::Transvoxel(arrays) => arrays,
            _ => panic!("{}: not a transvoxel surface", block.name),
        };
        StreamMesh {
            arrays,
            collision: (
                output.collision_surface.submesh_vertex_end,
                output.collision_surface.submesh_index_end,
            ),
        }
    }

    /// A padded block of `inner³` voxels (16 give the 19 a data block of the
    /// terrain has with its padding, 32 give a 35), whose SDF channel is of
    /// `depth` and holds `sample(x, y, z)` in padded coordinates.
    fn sdf_block(
        inner: i32,
        depth: ChannelDepth,
        mut sample: impl FnMut(i32, i32, i32) -> f32,
    ) -> VoxelBuffer {
        let padded = inner + MIN_PADDING + MAX_PADDING;
        let mut voxels = VoxelBuffer::with_size(Vector3i::splat(padded));
        let mut format = VoxelFormat::new();
        let sdf = ChannelId::Sdf.index();
        format.depths[sdf] = depth;
        format.configure_buffer(&mut voxels);
        for z in 0..padded {
            for x in 0..padded {
                for y in 0..padded {
                    voxels.set_voxel_f(sample(x, y, z), x, y, z, sdf);
                }
            }
        }
        voxels
    }

    /// The SDF of a ball of `radius` about the centre of the inner block, as
    /// [`sphere_buffer`] holds it.
    fn sphere_field(inner: i32, radius: f32) -> impl Fn(i32, i32, i32) -> f32 {
        move |x, y, z| {
            let centre = inner as f32 * 0.5;
            let dx = (x - MIN_PADDING) as f32 - centre;
            let dy = (y - MIN_PADDING) as f32 - centre;
            let dz = (z - MIN_PADDING) as f32 - centre;
            (dx * dx + dy * dy + dz * dz).sqrt() - radius
        }
    }

    /// A plane through the centre of the inner block, tilted alike on the
    /// three axes, so that it crosses every face.
    fn tilted_plane_field(inner: i32) -> impl Fn(i32, i32, i32) -> f32 {
        let offset = 3.0 * (inner as f32 * 0.5 + 1.0);
        move |x, y, z| ((x + y + z) as f32 - offset) * (1.0 / 3.0f32).sqrt()
    }

    /// The seed the fjord resource of the demo starts with.
    const STREAM_FJORD_SEED: i32 = 731;

    /// A data block of the fjord of the demo with the halo a mesh task gathers
    /// around it: the block and its 26 neighbours, each generated where its
    /// 16³ lies, a voxel where the mesher reads one.
    fn fjord_block(position: Vector3i, depth: ChannelDepth) -> VoxelBuffer {
        use crate::generators::base::{VoxelGenerator, VoxelQueryData};
        const DATA: i32 = 16;
        let sdf = ChannelId::Sdf.index();
        let fjord = crate::generators::fjord::Fjord::new(STREAM_FJORD_SEED);
        let mut format = VoxelFormat::new();
        format.depths[sdf] = depth;
        let mut voxels = VoxelBuffer::with_size(Vector3i::splat(DATA + MIN_PADDING + MAX_PADDING));
        format.configure_buffer(&mut voxels);
        let padded = voxels.size();
        let mut data = VoxelBuffer::with_size(Vector3i::splat(DATA));
        for offset in Box3i::new(Vector3i::splat(-1), Vector3i::splat(3)).iter_cells_zxy() {
            format.configure_buffer(&mut data);
            fjord.generate_block(VoxelQueryData {
                buffer: &mut data,
                origin_in_voxels: (position + offset) * DATA,
                lod: 0,
            });
            for z in 0..DATA {
                for x in 0..DATA {
                    for y in 0..DATA {
                        let at = offset * DATA
                            + Vector3i::new(x + MIN_PADDING, y + MIN_PADDING, z + MIN_PADDING);
                        if (0..padded.x).contains(&at.x)
                            && (0..padded.y).contains(&at.y)
                            && (0..padded.z).contains(&at.z)
                        {
                            voxels.set_voxel(data.get_voxel(x, y, z, sdf), at.x, at.y, at.z, sdf);
                        }
                    }
                }
            }
        }
        voxels
    }

    /// Write values that differ from voxel to voxel into the channels `mode`
    /// reads, so that its selection has something to select.
    fn write_stream_textures(
        voxels: &mut VoxelBuffer,
        mode: TexturingMode,
        random: &mut StreamRandom,
    ) {
        let size = voxels.size();
        match mode {
            TexturingMode::SingleS4 => {
                let indices = ChannelId::Indices.index();
                voxels.set_channel_depth(indices, ChannelDepth::Bit8);
                for z in 0..size.z {
                    for x in 0..size.x {
                        for y in 0..size.y {
                            let index = random.below(6) as u8;
                            voxels.set_voxel(u64::from(index), x, y, z, indices);
                        }
                    }
                }
            }
            TexturingMode::Mixel4S4 => {
                use crate::storage::mixel4::{
                    encode_indices_to_packed_u16, encode_weights_to_packed_u16_lossy,
                };
                let indices = ChannelId::Indices.index();
                let weights = ChannelId::Weights.index();
                for z in 0..size.z {
                    for x in 0..size.x {
                        for y in 0..size.y {
                            let first = random.below(13) as u8;
                            let packed_indices = encode_indices_to_packed_u16(
                                first,
                                first + 1,
                                first + 2,
                                first + 3,
                            );
                            let mut nibble = || random.below(16) as u8;
                            let packed_weights = encode_weights_to_packed_u16_lossy(
                                nibble() << 4,
                                nibble() << 4,
                                nibble() << 4,
                                nibble() << 4,
                            );
                            voxels.set_voxel(u64::from(packed_indices), x, y, z, indices);
                            voxels.set_voxel(u64::from(packed_weights), x, y, z, weights);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    /// A field of six waves of random direction, frequency and phase, a few
    /// voxels of amplitude each: a surface that crosses the block where it
    /// will, and every face of it.
    fn random_field(random: &mut StreamRandom) -> impl Fn(i32, i32, i32) -> f32 {
        let mut waves = Vec::new();
        for _ in 0..6 {
            waves.push((
                [
                    random.signed() * 0.5,
                    random.signed() * 0.5,
                    random.signed() * 0.5,
                ],
                random.between(1.0, 5.0),
                random.signed() * std::f32::consts::PI,
            ));
        }
        move |x, y, z| {
            waves
                .iter()
                .map(|&(direction, amplitude, phase)| {
                    let [dx, dy, dz] = direction;
                    amplitude * (dx * x as f32 + dy * y as f32 + dz * z as f32 + phase).sin()
                })
                .sum::<f32>()
        }
    }

    /// The blocks of the stream, in the order the mesher sees them: dense ones
    /// without a surface and ones whose surface is in the padding only (their
    /// regular mesh is empty), ones with active transition cells, random 16-bit
    /// SDF, 19 and 35 wide, untextured, Mixel4 S4 and Single S4, at four depths.
    fn stream_blocks() -> Vec<StreamBlock> {
        use ChannelDepth::{Bit16, Bit32, Bit64, Bit8};
        use TexturingMode::{Mixel4S4, SingleS4};
        let mut random = StreamRandom(0x5eed_1234_5678_0001);
        let mut blocks = Vec::new();

        // Dense blocks of no surface, and yet not of one value.
        for (inner, depth, tag) in [
            (16, Bit16, "s16"),
            (16, Bit32, "f32"),
            (16, Bit8, "s8"),
            (16, Bit64, "f64"),
            (32, Bit16, "s16"),
            (32, Bit32, "f32"),
        ] {
            let rock = |x: i32, y: i32, z: i32| 1.0 + 0.02 * (x + y + z) as f32;
            let air = |x: i32, y: i32, z: i32| -1.0 - 0.02 * (x + y + z) as f32;
            let rock = StreamBlock::new(
                &format!("dense_rock_{tag}_{inner}"),
                sdf_block(inner, depth, rock),
                true,
            );
            let air = StreamBlock::new(
                &format!("dense_air_{tag}_{inner}"),
                sdf_block(inner, depth, air),
                true,
            );
            let pair: [StreamBlock; 2] = match (inner, tag) {
                (16, "s16") => [rock.textured(Mixel4S4, false, &mut random), air],
                (16, "f32") => [rock, air.textured(SingleS4, false, &mut random)],
                (16, "s8") => [rock.textured(SingleS4, false, &mut random), air],
                (16, "f64") => [rock, air.textured(Mixel4S4, true, &mut random)],
                (32, "s16") => [rock, air.textured(Mixel4S4, false, &mut random)],
                _ => [rock.textured(Mixel4S4, true, &mut random), air.at_lod(1)],
            };
            blocks.extend(pair);
        }
        // Zeros of the two signs at random: the mesher negates each to a zero
        // again, and no zero is below the isolevel.
        blocks.push(StreamBlock::new(
            "dense_zeros_of_two_signs_f32_16",
            sdf_block(
                16,
                Bit32,
                |_, _, _| {
                    if random.below(2) == 0 {
                        0.0
                    } else {
                        -0.0
                    }
                },
            ),
            true,
        ));

        // The two blocks of the fjord the benches mesh: the dense one under
        // the lawn, and the one its ground crosses.
        for (position, name, empty) in [
            (Vector3i::new(0, -1, 0), "fjord_dense", true),
            (Vector3i::zero(), "fjord_surface", false),
        ] {
            let make = |depth| fjord_block(position, depth);
            let plain = |tag: &str, depth, empty| {
                StreamBlock::new(&format!("{name}_{tag}"), make(depth), empty)
            };
            let four: [StreamBlock; 4] = if empty {
                [
                    plain("f32", Bit32, true),
                    plain("f32", Bit32, true).textured(Mixel4S4, false, &mut random),
                    plain("f32", Bit32, true).textured(SingleS4, false, &mut random),
                    plain("s16", Bit16, true).with_collision(),
                ]
            } else {
                [
                    plain("f32", Bit32, false),
                    plain("f32", Bit32, false).textured(Mixel4S4, false, &mut random),
                    plain("f32", Bit32, false).textured(Mixel4S4, true, &mut random),
                    plain("s16", Bit16, false)
                        .textured(SingleS4, false, &mut random)
                        .at_lod(1),
                ]
            };
            blocks.extend(four);
        }

        // Blocks whose surface is in the padding only: the regular mesh is
        // empty, and no transition cell reads the padding.
        let last = (16 + MIN_PADDING) as f32;
        let wide_last = (32 + MIN_PADDING) as f32;
        blocks.extend([
            StreamBlock::new(
                "padding_plane_xmin_f32_16",
                sdf_block(16, Bit32, |x, _, _| x as f32 - 0.5),
                true,
            ),
            StreamBlock::new(
                "padding_plane_xmax_s16_16",
                sdf_block(16, Bit16, |x, _, _| last + 0.5 - x as f32),
                true,
            ),
            StreamBlock::new(
                "padding_ball_near_corner_s16_16",
                sdf_block(16, Bit16, |x, y, z| {
                    ((x * x + y * y + z * z) as f32).sqrt() - 1.2
                }),
                true,
            ),
            StreamBlock::new(
                "padding_ball_far_corner_f32_16",
                sdf_block(16, Bit32, |x, y, z| {
                    let dx = x as f32 - (last + 1.0);
                    let dy = y as f32 - (last + 1.0);
                    let dz = z as f32 - (last + 1.0);
                    (dx * dx + dy * dy + dz * dz).sqrt() - 1.5
                }),
                true,
            ),
            StreamBlock::new(
                "padding_plane_ymin_s16_32",
                sdf_block(32, Bit16, |_, y, _| y as f32 - 0.5),
                true,
            ),
            StreamBlock::new(
                "padding_plane_zmax_f32_32",
                sdf_block(32, Bit32, |_, _, z| wide_last + 0.5 - z as f32),
                true,
            ),
            StreamBlock::new(
                "padding_plane_xmax_s16_16",
                sdf_block(16, Bit16, |x, _, _| last + 0.5 - x as f32),
                true,
            )
            .textured(Mixel4S4, false, &mut random),
            StreamBlock::new(
                "padding_plane_ymin_f32_16",
                sdf_block(16, Bit32, |_, y, _| y as f32 - 0.5),
                true,
            )
            .textured(SingleS4, false, &mut random),
            // Zeros of the two signs, and no other sample: the mesher negates
            // each to a zero, and neither zero is below the isolevel.
            StreamBlock::new(
                "padding_zeros_f32_16",
                sdf_block(16, Bit32, |x, _, _| if x == 0 { -0.0 } else { 0.0 }),
                true,
            ),
            StreamBlock::new(
                "padding_nan_plane_f32_16",
                sdf_block(16, Bit32, |x, _, _| if x == 0 { f32::NAN } else { 1.0 }),
                true,
            )
            .with_collision()
            .optimized(0.5, 0.2),
            // The block `padding_only` of `block_task_bench` meshes, sample
            // for sample: a plane half a voxel outside the −X side of the
            // block, in 16-bit SDF, with the rock on the inside of it.
            StreamBlock::new(
                "padding_plane_of_the_bench_s16_16",
                sdf_block(16, Bit16, |x, _, _| 0.5 - x as f32),
                true,
            ),
        ]);

        // Blocks with a regular mesh. A ball of radius 12 at the centre of 16
        // crosses all six faces; one of radius 6 stays inside, so its six
        // faces are of one sign while its regular mesh is not empty.
        blocks.extend([
            StreamBlock::new(
                "active_sphere_r12_f32_16",
                sdf_block(16, Bit32, sphere_field(16, 12.0)),
                false,
            ),
            StreamBlock::new(
                "active_sphere_r12_s16_16",
                sdf_block(16, Bit16, sphere_field(16, 12.0)),
                false,
            )
            .textured(Mixel4S4, false, &mut random),
            StreamBlock::new(
                "active_sphere_r12_s8_16",
                sdf_block(16, Bit8, sphere_field(16, 12.0)),
                false,
            )
            .textured(SingleS4, false, &mut random),
            StreamBlock::new(
                "active_sphere_r12_f64_16",
                sdf_block(16, Bit64, sphere_field(16, 12.0)),
                false,
            ),
            StreamBlock::new(
                "active_sphere_r24_s16_32",
                sdf_block(32, Bit16, sphere_field(32, 24.0)),
                false,
            ),
            StreamBlock::new(
                "active_sphere_r24_f32_32",
                sdf_block(32, Bit32, sphere_field(32, 24.0)),
                false,
            )
            .textured(Mixel4S4, true, &mut random),
            StreamBlock::new(
                "active_sphere_r24_s16_32",
                sdf_block(32, Bit16, sphere_field(32, 24.0)),
                false,
            )
            .textured(SingleS4, false, &mut random)
            .at_lod(2),
            StreamBlock::new(
                "active_sphere_inside_r6_f32_16",
                sdf_block(16, Bit32, sphere_field(16, 6.0)),
                false,
            ),
            StreamBlock::new(
                "active_sphere_inside_r6_s16_32",
                sdf_block(32, Bit16, sphere_field(32, 12.0)),
                false,
            )
            .textured(Mixel4S4, false, &mut random),
            StreamBlock::new(
                "active_sphere_inside_r12_f32_32",
                sdf_block(32, Bit32, sphere_field(32, 12.0)),
                false,
            )
            .textured(SingleS4, false, &mut random),
            StreamBlock::new(
                "active_ground_f32_16",
                sdf_block(16, Bit32, |_, y, _| y as f32 - 7.5),
                false,
            ),
            StreamBlock::new(
                "active_ground_s16_16",
                sdf_block(16, Bit16, |_, y, _| y as f32 - 7.5),
                false,
            )
            .at_lod(1),
            StreamBlock::new(
                "active_tilted_plane_s16_16",
                sdf_block(16, Bit16, tilted_plane_field(16)),
                false,
            )
            .with_margin(0.02),
            StreamBlock::new(
                "active_tilted_plane_s16_16",
                sdf_block(16, Bit16, tilted_plane_field(16)),
                false,
            )
            .optimized(0.5, 0.2)
            .with_collision(),
            StreamBlock::new(
                "active_tilted_plane_f32_32",
                sdf_block(32, Bit32, tilted_plane_field(32)),
                false,
            )
            .textured(Mixel4S4, false, &mut random),
            StreamBlock::new(
                "active_tilted_plane_s16_32",
                sdf_block(32, Bit16, tilted_plane_field(32)),
                false,
            )
            .optimized(0.5, 0.2)
            .with_collision()
            .at_lod(1),
            // A plane of zero samples through the block. The mesher negates a
            // zero to `-0.0`, which is not below the isolevel: the plane is of
            // the side before it, and the surface lies one sample past it.
            StreamBlock::new(
                "active_zero_plane_s16_16",
                sdf_block(16, Bit16, |x, _, _| (x - 8) as f32),
                false,
            ),
            // The same on the first corner of the regular grid: the surface
            // lies between that corner and the next, so the regular mesh is
            // not empty.
            StreamBlock::new(
                "active_zero_plane_on_first_corner_s16_16",
                sdf_block(16, Bit16, |x, _, _| (x - 1) as f32),
                false,
            ),
            StreamBlock::new(
                "active_nan_beside_a_face_f32_16",
                sdf_block(16, Bit32, |x, y, z| {
                    if x == 0 {
                        f32::NAN
                    } else {
                        sphere_field(16, 12.0)(x, y, z)
                    }
                }),
                false,
            ),
            StreamBlock::new(
                "active_nan_ball_f32_16",
                sdf_block(16, Bit32, |x, y, z| {
                    if sphere_field(16, 5.0)(x, y, z) < 0.0 {
                        f32::NAN
                    } else {
                        1.0
                    }
                }),
                false,
            ),
        ]);

        // Random 16-bit SDF: a smooth field, and then raw noise, in which
        // nearly every cell is active.
        for seed in 1..=24 {
            let inner = if seed % 2 == 0 { 32 } else { 16 };
            let block = StreamBlock::new(
                &format!("random_smooth_s16_{seed}_{inner}"),
                sdf_block(inner, Bit16, random_field(&mut random)),
                false,
            );
            let block = match seed % 3 {
                0 => block.textured(Mixel4S4, seed % 2 == 0, &mut random),
                1 => block.textured(SingleS4, false, &mut random),
                _ => block,
            };
            let block = match seed % 4 {
                1 => block.at_lod(1),
                2 => block.optimized(0.5, 0.2),
                3 => block.with_collision().with_margin(0.02),
                _ => block,
            };
            blocks.push(block);
        }
        for seed in 1..=8 {
            let inner = if seed % 2 == 0 { 32 } else { 16 };
            let sdf = ChannelId::Sdf.index();
            let mut voxels = sdf_block(inner, Bit16, |_, _, _| 0.0);
            let size = voxels.size();
            for z in 0..size.z {
                for x in 0..size.x {
                    for y in 0..size.y {
                        voxels.set_voxel(u64::from(random.next_u32() as u16), x, y, z, sdf);
                    }
                }
            }
            let block =
                StreamBlock::new(&format!("random_noise_s16_{seed}_{inner}"), voxels, false);
            blocks.push(match seed % 3 {
                1 => block.textured(SingleS4, false, &mut random),
                2 => block.textured(Mixel4S4, true, &mut random),
                _ => block,
            });
        }
        for seed in 1..=4 {
            let block = StreamBlock::new(
                &format!("random_smooth_s8_{seed}_16"),
                sdf_block(16, Bit8, random_field(&mut random)),
                false,
            );
            blocks.push(
                block
                    .textured_of_one_value(if seed % 2 == 0 { SingleS4 } else { Mixel4S4 })
                    .with_collision(),
            );
        }
        blocks
    }

    /// The bits of the positions of an array of vectors.
    fn position_bits(values: &[Vector3f]) -> Vec<u32> {
        values
            .iter()
            .flat_map(|value| [value.x.to_bits(), value.y.to_bits(), value.z.to_bits()])
            .collect()
    }

    /// The bits of the LOD data: the secondary position, the three masks and
    /// the padding byte of every entry.
    fn lod_bits(attribs: &[LodAttrib]) -> Vec<u32> {
        attribs
            .iter()
            .flat_map(|attrib| {
                [
                    attrib.secondary_position.x.to_bits(),
                    attrib.secondary_position.y.to_bits(),
                    attrib.secondary_position.z.to_bits(),
                    u32::from(attrib.cell_border_mask),
                    u32::from(attrib.vertex_border_mask),
                    u32::from(attrib.transition),
                    u32::from(attrib._pad),
                ]
            })
            .collect()
    }

    /// Where two slices differ: at their length, or at the first value of one
    /// that is not the other's.
    fn first_difference<T: PartialEq>(a: &[T], b: &[T]) -> Option<usize> {
        if a.len() != b.len() {
            return Some(a.len().min(b.len()));
        }
        a.iter().zip(b).position(|(x, y)| x != y)
    }

    fn assert_same_words(array: &str, a: &[u32], b: &[u32], what: &str) {
        let difference = first_difference(a, b);
        assert!(
            difference.is_none(),
            "{what}: {array} differ at {difference:?}, {} against {}",
            a.len(),
            b.len()
        );
    }

    /// Two meshes of one block are the same, array by array, in their bits.
    fn assert_same_stream_mesh(a: &StreamMesh, b: &StreamMesh, what: &str) {
        let (a, b) = (&a.arrays, &b.arrays);
        assert_same_words(
            "vertices",
            &position_bits(&a.vertices),
            &position_bits(&b.vertices),
            what,
        );
        assert_same_words(
            "normals",
            &position_bits(&a.normals),
            &position_bits(&b.normals),
            what,
        );
        assert_same_words(
            "lod_data",
            &lod_bits(&a.lod_data),
            &lod_bits(&b.lod_data),
            what,
        );
        assert_same_words(
            "indices",
            &a.indices
                .iter()
                .map(|&index| index as u32)
                .collect::<Vec<_>>(),
            &b.indices
                .iter()
                .map(|&index| index as u32)
                .collect::<Vec<_>>(),
            what,
        );
        assert_same_words(
            "texture_data",
            &a.texture_data
                .iter()
                .flat_map(|pair| pair.iter().copied())
                .collect::<Vec<_>>(),
            &b.texture_data
                .iter()
                .flat_map(|pair| pair.iter().copied())
                .collect::<Vec<_>>(),
            what,
        );
    }

    fn assert_same_collision(a: &StreamMesh, b: &StreamMesh, what: &str) {
        assert_eq!(
            a.collision, b.collision,
            "{what}: the collision prefix differs"
        );
    }

    /// The six passes run on an empty regular mesh, as before the early-out,
    /// until this is dropped.
    struct ForcedTransitions;

    impl ForcedTransitions {
        fn new() -> Self {
            super::force_transitions_on_empty_regular_mesh(true);
            Self
        }
    }

    impl Drop for ForcedTransitions {
        fn drop(&mut self) {
            super::force_transitions_on_empty_regular_mesh(false);
        }
    }

    /// Build one block, and how many samples the mesher read to do it.
    fn sampled_stream_build(block: &StreamBlock, lod_hint: bool) -> (usize, StreamMesh) {
        TRANSVOXEL_SAMPLE_COUNT.with(|samples| samples.set(0));
        let mesh = build_stream_block(block, lod_hint);
        (TRANSVOXEL_SAMPLE_COUNT.with(|samples| samples.get()), mesh)
    }

    /// The early-out on an empty regular mesh. There the six passes are left
    /// out, and the arrays are what the passes left them when they ran: they
    /// read the nine samples of each of their cells and found no surface. On
    /// a block whose regular mesh is not empty they run as before, and read
    /// what they read.
    #[test]
    fn transvoxel_empty_regular_mesh_leaves_out_the_six_transition_passes() {
        let blocks = stream_blocks();
        let (mut empty, mut crossed) = (0, 0);
        for block in &blocks {
            let (plain_samples, plain) = sampled_stream_build(block, false);
            assert_eq!(
                plain.arrays.indices.is_empty(),
                block.empty_regular_mesh,
                "{}: not of the class it is listed in",
                block.name
            );

            let (early_out_samples, early_out) = sampled_stream_build(block, true);
            let (passes_samples, passes) = {
                let _forced = ForcedTransitions::new();
                sampled_stream_build(block, true)
            };
            let what = format!("{}: the early-out against the passes", block.name);
            assert_same_stream_mesh(&early_out, &passes, &what);
            assert_same_collision(&early_out, &passes, &what);

            if block.empty_regular_mesh {
                empty += 1;
                assert!(
                    early_out.arrays.vertices.is_empty()
                        && early_out.arrays.indices.is_empty()
                        && early_out.arrays.texture_data.is_empty(),
                    "{}: the empty regular mesh gained arrays",
                    block.name
                );
                // 8 × 8 cells of nine samples on each face of a 19-wide block,
                // 16 × 16 on each face of a 35-wide one.
                let cells_of_a_face = (((block.voxels.size().x - 3) / 2) as usize).pow(2);
                assert_eq!(
                    passes_samples - early_out_samples,
                    6 * cells_of_a_face * 9,
                    "{}: the samples the six passes read for nothing",
                    block.name
                );
                assert_eq!(
                    early_out_samples, plain_samples,
                    "{}: the early-out still reads a sample for the passes",
                    block.name
                );
            } else {
                assert_eq!(
                    passes_samples, early_out_samples,
                    "{}: the passes do not run on a regular mesh that is not empty",
                    block.name
                );
                crossed +=
                    usize::from(early_out.arrays.vertices.len() > plain.arrays.vertices.len());
            }
        }
        assert!(empty >= 16, "{empty} blocks of an empty regular mesh");
        assert!(
            crossed >= 16,
            "{crossed} blocks whose faces the passes add vertices to"
        );
    }

    /// Blocks built in a row with the hint, through the one cache the mesher
    /// keeps for its thread, give the arrays the same block gives through a
    /// cache no block was built through: 19 and 35 wide, at four depths,
    /// untextured, Mixel4 S4 and Single S4, dense without a surface, with the
    /// surface in the padding only, and with active transition cells.
    #[test]
    fn transvoxel_lod_hint_stream_through_one_cache_matches_a_fresh_cache() {
        let blocks = stream_blocks();
        assert!(blocks.len() >= 64, "{} blocks in the stream", blocks.len());
        let forward: Vec<StreamMesh> = blocks
            .iter()
            .map(|block| build_stream_block(block, true))
            .collect();
        let backward: Vec<StreamMesh> = blocks
            .iter()
            .rev()
            .map(|block| build_stream_block(block, true))
            .collect();
        for ((block, forward), backward) in blocks.iter().zip(&forward).zip(backward.iter().rev()) {
            super::reset_transvoxel_cache();
            let fresh = build_stream_block(block, true);
            assert_same_stream_mesh(
                forward,
                &fresh,
                &format!("{}: the stream against a fresh cache", block.name),
            );
            assert_same_stream_mesh(
                backward,
                &fresh,
                &format!("{}: the stream backwards against a fresh cache", block.name),
            );
        }
    }

    /// Build a small VoxelBuffer filled with a single solid voxel type in the
    /// interior and air (0) on the padding halo — the typical input
    /// `CubesMesher` sees after the gather step.
    fn cubes_input_buffer() -> VoxelBuffer {
        // Padded block: PADDING(1) interior 2³ + PADDING(1) on each side.
        let mut voxels = VoxelBuffer::with_size(Vector3i::splat(2 + 2));
        let channel = ChannelId::Color.index();
        // Fill the interior (1..3)³ with voxel id 1.
        for z in 1..3 {
            for x in 1..3 {
                for y in 1..3 {
                    voxels.set_voxel(1, x, y, z, channel);
                }
            }
        }
        voxels
    }

    #[test]
    fn cubes_mesher_produces_two_surfaces_for_a_solid_block() {
        // Use Palette mode (the pre-CUBES-1 behavior) so the test voxel value
        // maps to opaque white via the default palette.
        let mesher = CubesMesher::new().with_color_mode(CubesColorMode::Palette);
        let voxels = cubes_input_buffer();
        let input = MesherInput::new(&voxels, Vector3i::zero(), 0);

        let mut output = MesherOutput::default();
        mesher.build(&mut output, &input);

        // Two surfaces emitted (opaque material 0, transparent material 1).
        assert_eq!(output.surfaces.len(), 2);
        // The opaque surface should have geometry for a solid 2³ block.
        let opaque_vertices = output.surfaces[0].arrays.vertex_count();
        assert!(
            opaque_vertices > 0,
            "expected opaque geometry for a solid block, got {opaque_vertices}"
        );
        // Material indices are 0 and 1 in order.
        assert_eq!(output.surfaces[0].material_index, 0);
        assert_eq!(output.surfaces[1].material_index, 1);
    }

    #[test]
    fn cubes_mesher_emits_empty_surfaces_for_air_block() {
        let mesher = CubesMesher::new();
        let mut voxels = VoxelBuffer::with_size(Vector3i::splat(4));
        for value in [0, 0xffff] {
            voxels.clear_channel(mesher.type_channel, value);
            let input = MesherInput::new(&voxels, Vector3i::zero(), 0);
            let mut output = MesherOutput::default();
            mesher.build(&mut output, &input);
            assert_eq!(output.total_triangle_count(), 0);
            assert_eq!(output.surfaces.len(), 2);
            assert_eq!(output.surfaces[1].material_index, 1);
        }
    }

    #[test]
    fn cubes_mesher_padding_and_channels_match_constants() {
        let mesher = CubesMesher::new();
        assert_eq!(mesher.minimum_padding(), 1);
        assert_eq!(mesher.maximum_padding(), 1);
        assert_eq!(
            mesher.used_channels_mask(),
            1u32 << ChannelId::Color.index()
        );
    }

    #[test]
    fn cubes_mesher_reports_lod_unsupported_until_lod_inputs_are_used() {
        let mesher = CubesMesher::new();

        assert!(!mesher.supports_lod());
    }

    #[test]
    fn cubes_mesher_supports_non_greedy_simple_path() {
        let mesher = CubesMesher::new().with_greedy(false);
        let voxels = cubes_input_buffer();
        let input = MesherInput::new(&voxels, Vector3i::zero(), 0);

        let mut output = MesherOutput::default();
        mesher.build(&mut output, &input);

        // Simple path emits one quad per face — more vertices than greedy,
        // but still non-empty for a solid block.
        assert!(output.total_triangle_count() > 0);
    }

    #[test]
    fn cubes_mesher_is_send_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<CubesMesher>();
    }

    /// Upstream `COLOR_SHADER_PALETTE`: voxel values are written raw into the
    /// red component (green/blue zero) and the palette entry's alpha is copied
    /// into alpha, so transparent palette entries sort into the transparent
    /// material surface.
    #[test]
    fn cubes_shader_palette_writes_index_in_red_and_palette_alpha() {
        let mut palette = crate::meshers::cubes::palette::ColorPalette::default();
        palette.set_color8(1, crate::math::Color8::new(9, 9, 9, 255));
        palette.set_color8(2, crate::math::Color8::new(9, 9, 9, 128));

        let build = |voxel_id: u64| -> MesherOutput {
            let mut voxels = VoxelBuffer::with_size(Vector3i::splat(2 + 2));
            let channel = ChannelId::Color.index();
            for z in 1..3 {
                for x in 1..3 {
                    for y in 1..3 {
                        voxels.set_voxel(voxel_id, x, y, z, channel);
                    }
                }
            }
            let mesher = CubesMesher::new()
                .with_color_mode(CubesColorMode::ShaderPalette)
                .with_palette(palette.clone());
            let input = MesherInput::new(&voxels, Vector3i::zero(), 0);
            let mut output = MesherOutput::default();
            mesher.build(&mut output, &input);
            output
        };

        let colors_of = |output: &MesherOutput, surface: usize| -> Vec<crate::math::Color> {
            match &output.surfaces[surface].arrays {
                SurfaceArrays::Cubes(arrays) => arrays.colors.clone(),
                _ => unreachable!(),
            }
        };

        // Opaque palette entry (alpha 255) → opaque surface, index in red.
        let opaque = build(1);
        let opaque_colors = colors_of(&opaque, 0);
        assert!(!opaque_colors.is_empty());
        for c in &opaque_colors {
            assert!((c.r - 1.0 / 255.0).abs() < 1e-4, "red carries the index");
            assert_eq!(c.g, 0.0);
            assert_eq!(c.b, 0.0);
            assert!((c.a - 1.0).abs() < 1e-4, "alpha carries the palette alpha");
        }
        assert!(colors_of(&opaque, 1).is_empty());

        // Partial-alpha palette entry → transparent surface.
        let transparent = build(2);
        assert!(colors_of(&transparent, 0).is_empty());
        let transparent_colors = colors_of(&transparent, 1);
        assert!(!transparent_colors.is_empty());
        for c in &transparent_colors {
            assert!((c.r - 2.0 / 255.0).abs() < 1e-4);
            assert!((c.a - 128.0 / 255.0).abs() < 1e-4);
        }
    }

    fn empty_blocky_library() -> std::sync::Arc<crate::meshers::blocky::baked_library::BakedLibrary>
    {
        // Default-constructed library is empty (no models), so the mesher
        // emits no geometry regardless of input. Useful for testing the
        // adapter wiring without pulling in the full bake pass.
        std::sync::Arc::new(crate::meshers::blocky::baked_library::BakedLibrary::default())
    }

    fn full_cube_side_surface(side: usize) -> SideSurface {
        let positions: Vec<Vector3f> = SIDE_CORNERS[side]
            .iter()
            .map(|&corner| CORNER_POSITION[corner])
            .collect();
        let indices = SIDE_QUAD_TRIANGLES[side].to_vec();
        let uvs = vec![
            Vector2f::new(0.0, 0.0),
            Vector2f::new(1.0, 0.0),
            Vector2f::new(1.0, 1.0),
            Vector2f::new(0.0, 1.0),
        ];
        SideSurface {
            positions,
            uvs,
            indices,
            tangents: Vec::new(),
        }
    }

    fn full_cube_blocky_library(collision_enabled: bool) -> std::sync::Arc<BakedLibrary> {
        let air = BakedModel::default();
        let mut cube = BakedModel {
            empty: false,
            culls_neighbors: true,
            contributes_to_ao: true,
            ..Default::default()
        };
        cube.model.surface_count = 1;
        cube.model.surfaces[0].material_id = 0;
        cube.model.surfaces[0].collision_enabled = collision_enabled;
        for side in 0..Side::COUNT {
            cube.model.sides_surfaces[side][0] = full_cube_side_surface(side);
        }
        let mut library = BakedLibrary {
            models: vec![air, cube],
            indexed_materials_count: 1,
            ..Default::default()
        };
        crate::meshers::blocky::bake_library(&mut library);
        std::sync::Arc::new(library)
    }

    fn blocky_input_buffer() -> VoxelBuffer {
        let mut voxels = VoxelBuffer::with_size(Vector3i::splat(3));
        voxels.set_voxel(1, 1, 1, 1, ChannelId::Type.index());
        voxels
    }

    #[test]
    fn blocky_mesher_with_empty_library_emits_no_geometry() {
        let mesher = BlockyMesher::new(empty_blocky_library());
        // Solid block of voxel id 1 — but the library has no model for it,
        // so nothing gets emitted.
        let mut voxels = VoxelBuffer::with_size(Vector3i::splat(4));
        for z in 1..3 {
            for x in 1..3 {
                for y in 1..3 {
                    voxels.set_voxel(1, x, y, z, ChannelId::Type.index());
                }
            }
        }
        let input = MesherInput::new(&voxels, Vector3i::zero(), 0);

        let mut output = MesherOutput::default();
        mesher.build(&mut output, &input);

        assert_eq!(output.total_triangle_count(), 0);
    }

    #[test]
    fn blocky_mesher_handles_uniform_air_block_without_panicking() {
        // Regression for B5: a never-written-to buffer has a `Compression::Uniform`
        // Type channel (empty typed Vec). Before the uniform fallback in
        // `TypeIds::of` this panicked in `generate_mesh` (index out of
        // bounds on an empty slice). Mirrors `cubes_mesher_emits_empty_surfaces_for_air_block`.
        let mesher = BlockyMesher::new(full_cube_blocky_library(true));
        let voxels = VoxelBuffer::with_size(Vector3i::splat(4));
        let input = MesherInput::new(&voxels, Vector3i::zero(), 0);

        let mut output = MesherOutput::default();
        mesher.build(&mut output, &input);

        assert_eq!(output.total_triangle_count(), 0);
        assert_eq!(output.surfaces.len(), 1);
        assert!(output.collision_surface.indices.is_empty());
    }

    #[test]
    fn blocky_mesher_padding_and_channels_match_constants() {
        let mesher = BlockyMesher::new(empty_blocky_library());
        assert_eq!(mesher.minimum_padding(), 1);
        assert_eq!(mesher.maximum_padding(), 1);
        assert_eq!(mesher.used_channels_mask(), 1u32 << ChannelId::Type.index());
    }

    /// A shadow occluder is one quad over a side of the block that opaque
    /// voxels cover whole, and only the sides the mask asks for get one. A
    /// block without a mesh gets none, as in the C++.
    #[test]
    fn blocky_mesher_gives_a_covered_block_its_shadow_occluders() {
        let library = full_cube_blocky_library(true);
        let channel = ChannelId::Type.index();
        // A 4³ buffer: cubes in the 2³ interior and in the padding column
        // past its +X side, air in the rest of the padding. The interior
        // shows faces to the air, and its +X side is covered whole.
        let mut voxels = VoxelBuffer::with_size(Vector3i::splat(4));
        for z in 0..4 {
            for y in 0..4 {
                voxels.set_voxel(1, 3, y, z, channel);
            }
        }
        for z in 1..3 {
            for y in 1..3 {
                for x in 1..3 {
                    voxels.set_voxel(1, x, y, z, channel);
                }
            }
        }
        let build = |mask: u8| {
            let mesher = BlockyMesher::new(library.clone()).with_shadow_occluders(mask);
            let mut output = MesherOutput::default();
            mesher.build(&mut output, &MesherInput::new(&voxels, Vector3i::zero(), 0));
            assert!(!output.is_empty());
            output.shadow_occluder
        };

        let all = build(crate::meshers::blocky::shadow_occluders::MASK_ALL);
        assert_eq!(all.vertices.len(), 4);
        assert_eq!(all.indices, vec![0, 1, 2, 0, 2, 3]);
        for vertex in &all.vertices {
            assert_eq!(
                vertex.x, 2.0,
                "the quad lies on the +X side of the interior"
            );
        }
        let covered = build(crate::meshers::blocky::shadow_occluders::MASK_POSITIVE_X);
        assert_eq!(covered.vertices, all.vertices);
        assert!(build(crate::meshers::blocky::shadow_occluders::MASK_NEGATIVE_X).is_empty());
        assert!(build(0).is_empty());
    }

    /// The settings are shared: a change made on them reaches the next block
    /// the mesher builds, which is how a terrain takes a property of its
    /// mesher changed while it runs.
    #[test]
    fn blocky_mesher_reads_its_settings_at_each_build() {
        let settings = std::sync::Arc::new(BlockyMesherSettings::default());
        let mesher =
            BlockyMesher::new(full_cube_blocky_library(true)).with_settings(settings.clone());
        let channel = ChannelId::Type.index();
        // Cubes in the interior of a 4³ buffer and past its +X side.
        let mut voxels = VoxelBuffer::with_size(Vector3i::splat(4));
        for z in 0..4 {
            for y in 0..4 {
                voxels.set_voxel(1, 3, y, z, channel);
            }
        }
        for z in 1..3 {
            for y in 1..3 {
                for x in 1..3 {
                    voxels.set_voxel(1, x, y, z, channel);
                }
            }
        }
        let occluders = || {
            let mut output = MesherOutput::default();
            mesher.build(&mut output, &MesherInput::new(&voxels, Vector3i::zero(), 0));
            output.shadow_occluder.vertices.len()
        };
        assert_eq!(occluders(), 0);
        settings.set_shadow_occluders_mask(crate::meshers::blocky::shadow_occluders::MASK_ALL);
        assert_eq!(occluders(), 4);
        settings.set_shadow_occluders_mask(0);
        assert_eq!(occluders(), 0);
        assert_eq!(mesher.used_channels_mask(), 1u32 << channel);
        settings.set_tint_mode(TintMode::Raw);
        assert_eq!(
            mesher.used_channels_mask(),
            (1u32 << channel) | (1u32 << ChannelId::Color.index())
        );
        assert_eq!(settings.occlusion(), (true, 0.8));
        settings.set_occlusion(false, 7.0);
        assert_eq!(settings.occlusion(), (false, 1.0));
    }

    #[test]
    fn blocky_mesher_covers_every_side_of_a_block_solid_to_its_padding() {
        // A 5³ buffer of cubes with one hole in the middle: the hole gives
        // the block a mesh, and each side of the interior is a pair of cubes.
        let channel = ChannelId::Type.index();
        let mut voxels = VoxelBuffer::with_size(Vector3i::splat(5));
        for z in 0..5 {
            for y in 0..5 {
                for x in 0..5 {
                    voxels.set_voxel(1, x, y, z, channel);
                }
            }
        }
        voxels.set_voxel(0, 2, 2, 2, channel);
        let mesher = BlockyMesher::new(full_cube_blocky_library(true))
            .with_shadow_occluders(crate::meshers::blocky::shadow_occluders::MASK_ALL);
        let mut output = MesherOutput::default();
        mesher.build(&mut output, &MesherInput::new(&voxels, Vector3i::zero(), 0));
        assert_eq!(output.shadow_occluder.vertices.len(), 24);
        assert_eq!(output.shadow_occluder.indices.len(), 36);
    }

    #[test]
    fn blocky_mesher_gives_no_occluder_to_a_block_without_a_mesh() {
        // Air everywhere, and a block of cubes so solid that every face of
        // every cube is culled: neither has a mesh, so neither has an
        // occluder, covered sides or not.
        for solid in [false, true] {
            let mut voxels = VoxelBuffer::with_size(Vector3i::splat(4));
            if solid {
                voxels.fill(1, ChannelId::Type.index());
            }
            let mesher = BlockyMesher::new(full_cube_blocky_library(true))
                .with_shadow_occluders(crate::meshers::blocky::shadow_occluders::MASK_ALL);
            let mut output = MesherOutput::default();
            mesher.build(&mut output, &MesherInput::new(&voxels, Vector3i::zero(), 0));
            assert!(output.is_empty());
            assert!(output.shadow_occluder.is_empty());
        }
    }

    /// `TintMode::Raw` multiplies the color of each model by the color
    /// channel at its voxel, read as four components of 8 bits where the
    /// channel has 32, and makes the mesher gather that channel.
    #[test]
    fn blocky_mesher_tints_the_models_by_the_color_channel() {
        let library = full_cube_blocky_library(true);
        let (kind, color) = (ChannelId::Type.index(), ChannelId::Color.index());
        let build = |tint: TintMode| {
            let mut voxels = VoxelBuffer::with_size(Vector3i::splat(3));
            let mut format = VoxelFormat::new();
            format.depths[color] = ChannelDepth::Bit32;
            format.configure_buffer(&mut voxels);
            voxels.set_voxel(1, 1, 1, 1, kind);
            voxels.fill(0x8040_20ff, color);
            let mesher = BlockyMesher::new(library.clone()).with_tint_mode(tint);
            let mut output = MesherOutput::default();
            mesher.build(&mut output, &MesherInput::new(&voxels, Vector3i::zero(), 0));
            let colors = match &output.surfaces[0].arrays {
                SurfaceArrays::Blocky(arrays) => arrays.colors.clone(),
                _ => unreachable!(),
            };
            (mesher.used_channels_mask(), output, colors)
        };
        let (plain_mask, plain, plain_colors) = build(TintMode::None);
        let (tinted_mask, tinted, tinted_colors) = build(TintMode::Raw);

        assert_eq!(
            plain_colors,
            vec![crate::math::Color::WHITE; plain_colors.len()]
        );
        assert_eq!(
            tinted_colors,
            vec![
                crate::math::Color::new(128.0 / 255.0, 64.0 / 255.0, 32.0 / 255.0, 1.0);
                tinted_colors.len()
            ]
        );
        // The tint changes the colors and nothing else.
        match (&plain.surfaces[0].arrays, &tinted.surfaces[0].arrays) {
            (SurfaceArrays::Blocky(a), SurfaceArrays::Blocky(b)) => {
                assert_eq!(a.positions, b.positions);
                assert_eq!(a.indices, b.indices);
            }
            _ => unreachable!(),
        }
        assert_eq!(plain_mask, 1u32 << kind);
        assert_eq!(tinted_mask, (1u32 << kind) | (1u32 << color));
    }

    /// The blocky mesher's two configuration knobs are genuinely honored:
    /// geometry only appears for models present in the attached library, and
    /// enabling occlusion darkens corner vertices relative to AO-disabled
    /// output (same vertex count, different colors).
    #[test]
    fn blocky_core_mesher_honors_occlusion_and_library() {
        let library = full_cube_blocky_library(true);
        // An L-shaped cluster: the top face of (1,1,1) stays visible (air
        // above) while (2,2,1) laterally occludes its +x edge, so ambient
        // occlusion actually darkens something. A lone voxel or a full block
        // would expose only faces whose occluder ring is entirely air.
        let mut voxels = VoxelBuffer::with_size(Vector3i::splat(4));
        for (x, y, z) in [(1, 1, 1), (2, 1, 1), (2, 2, 1), (1, 1, 2)] {
            voxels.set_voxel(1, x, y, z, ChannelId::Type.index());
        }
        let mut input = MesherInput::new(&voxels, Vector3i::zero(), 0);
        input.collision_hint = false;

        // Library honored: the full-cube library meshes the lone voxel...
        let mut full = MesherOutput::default();
        BlockyMesher::new(library.clone()).build(&mut full, &input);
        assert!(full.total_triangle_count() > 0);

        // ...while an empty (default) library emits nothing.
        let mut empty = MesherOutput::default();
        BlockyMesher::new(empty_blocky_library()).build(&mut empty, &input);
        assert_eq!(empty.total_triangle_count(), 0);

        // Occlusion honored: same topology, but AO darkens some vertices.
        let colors_with = |occlusion: bool| -> Vec<crate::math::Color> {
            let mesher = BlockyMesher::new(library.clone()).with_occlusion(occlusion, 0.8);
            let mut output = MesherOutput::default();
            mesher.build(&mut output, &input);
            match &output.surfaces[0].arrays {
                SurfaceArrays::Blocky(arrays) => arrays.colors.clone(),
                _ => unreachable!(),
            }
        };
        let ao_off = colors_with(false);
        let ao_on = colors_with(true);
        assert_eq!(ao_off.len(), ao_on.len());
        assert!(
            ao_on
                .iter()
                .zip(&ao_off)
                .any(|(with, without)| with != without),
            "enabled occlusion must darken at least one vertex"
        );
    }

    #[test]
    fn blocky_collision_hint_emits_enabled_surface_geometry() {
        let mesher = BlockyMesher::new(full_cube_blocky_library(true));
        let voxels = blocky_input_buffer();
        let mut input = MesherInput::new(&voxels, Vector3i::zero(), 0);
        input.collision_hint = true;

        let mut output = MesherOutput::default();
        mesher.build(&mut output, &input);

        assert!(mesher.is_generating_collision_surface());
        assert!(output.total_triangle_count() > 0);
        assert_eq!(output.collision_surface.positions.len(), 24);
        assert_eq!(output.collision_surface.indices.len(), 36);
    }

    #[test]
    fn blocky_collision_hint_skips_surfaces_with_collision_disabled() {
        let mesher = BlockyMesher::new(full_cube_blocky_library(false));
        let voxels = blocky_input_buffer();
        let mut input = MesherInput::new(&voxels, Vector3i::zero(), 0);
        input.collision_hint = true;

        let mut output = MesherOutput::default();
        mesher.build(&mut output, &input);

        assert!(mesher.is_generating_collision_surface());
        assert!(output.total_triangle_count() > 0);
        assert!(output.collision_surface.positions.is_empty());
        assert!(output.collision_surface.indices.is_empty());
    }

    #[test]
    fn blocky_mesher_reports_lod_unsupported_until_lod_inputs_are_used() {
        let mesher = BlockyMesher::new(empty_blocky_library());

        assert!(!mesher.supports_lod());
    }

    #[test]
    fn blocky_mesher_is_send_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<BlockyMesher>();
    }

    /// The zero-copy Type path (B5) must produce identical mesh output to the
    /// per-voxel fallback. Bit16 dispatches `ChannelData::U16` directly
    /// (zero-copy); Bit64 narrows through the `extract_voxel_slice` per-voxel
    /// fallback. Same logical voxel values must mesh identically.
    #[test]
    fn blocky_mesher_zero_copy_path_matches_fallback() {
        let build = |depth: ChannelDepth| -> MesherOutput {
            let library = full_cube_blocky_library(true);
            let channel = ChannelId::Type.index();
            let mut voxels = VoxelBuffer::with_size(Vector3i::splat(4));
            let mut format = VoxelFormat::new();
            format.depths[channel] = depth;
            format.configure_buffer(&mut voxels);
            for z in 1..3 {
                for x in 1..3 {
                    for y in 1..3 {
                        voxels.set_voxel(1, x, y, z, channel);
                    }
                }
            }
            let mesher = BlockyMesher::new(library);
            let mut input = MesherInput::new(&voxels, Vector3i::zero(), 0);
            input.collision_hint = true;
            let mut output = MesherOutput::default();
            mesher.build(&mut output, &input);
            output
        };

        let zero_copy = build(ChannelDepth::Bit16);
        let fallback = build(ChannelDepth::Bit64);
        assert!(zero_copy.total_triangle_count() > 0);
        assert_eq!(zero_copy.surfaces.len(), fallback.surfaces.len());
        for (a, b) in zero_copy.surfaces.iter().zip(fallback.surfaces.iter()) {
            match (&a.arrays, &b.arrays) {
                (SurfaceArrays::Blocky(va), SurfaceArrays::Blocky(vb)) => {
                    assert_eq!(va.positions, vb.positions);
                    assert_eq!(va.normals, vb.normals);
                    assert_eq!(va.colors, vb.colors);
                    assert_eq!(va.indices, vb.indices);
                }
                _ => panic!("expected blocky surfaces"),
            }
        }
        assert_eq!(
            zero_copy.collision_surface.positions,
            fallback.collision_surface.positions
        );
        assert_eq!(
            zero_copy.collision_surface.indices,
            fallback.collision_surface.indices
        );
    }

    /// Same guard for the cubes path: a materialized 32-bit channel takes the
    /// zero-copy `Cow::Borrowed` route via `channel_typed_slice::<u32>`, while
    /// an 8-bit channel widens through the `extract_voxel_slice` fallback.
    /// Identical logical voxels must produce identical output (B5).
    #[test]
    fn cubes_mesher_zero_copy_path_matches_per_voxel_fallback() {
        let build = |depth: ChannelDepth| -> MesherOutput {
            let channel = ChannelId::Color.index();
            let mut voxels = VoxelBuffer::with_size(Vector3i::splat(4));
            let mut format = VoxelFormat::new();
            format.depths[channel] = depth;
            format.configure_buffer(&mut voxels);
            for z in 1..3 {
                for x in 1..3 {
                    for y in 1..3 {
                        voxels.set_voxel(1, x, y, z, channel);
                    }
                }
            }
            let mesher = CubesMesher::new().with_color_mode(CubesColorMode::Palette);
            let input = MesherInput::new(&voxels, Vector3i::zero(), 0);
            let mut output = MesherOutput::default();
            mesher.build(&mut output, &input);
            output
        };

        let zero_copy = build(ChannelDepth::Bit32);
        let fallback = build(ChannelDepth::Bit8);
        assert!(zero_copy.total_triangle_count() > 0);
        assert_eq!(zero_copy.surfaces.len(), fallback.surfaces.len());
        for (a, b) in zero_copy.surfaces.iter().zip(fallback.surfaces.iter()) {
            match (&a.arrays, &b.arrays) {
                (SurfaceArrays::Cubes(va), SurfaceArrays::Cubes(vb)) => {
                    assert_eq!(va.positions, vb.positions);
                    assert_eq!(va.normals, vb.normals);
                    assert_eq!(va.colors, vb.colors);
                    assert_eq!(va.indices, vb.indices);
                }
                _ => panic!("expected cubes surfaces"),
            }
        }
    }
}
