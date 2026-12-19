//! Noise and curve resources shared by terrain generators and graphs.

use godot::prelude::*;
use std::sync::{Arc, Mutex};
use voxel_core::fastnoise_lite::FastNoiseLite as NoiseSampler;
use voxel_core::generators::fast_noise2::{Source as FastNoise2Source, Tree as FastNoise2Tree};
use voxel_core::generators::noise::NoiseSampler as CoreNoiseSampler;
use voxel_core::generators::noise::WarpConfig;
use voxel_core::generators::simple::NoiseConfig;
use voxel_core::generators::spot_noise::{
    spot_centers_in_aabb, spot_centers_in_rect, spot_grid_noise_2d, spot_grid_noise_3d,
    SpotGridConfig, MAX_SPOT_GRID_CELLS,
};

/// Maximum number of baked curve samples accepted from one script call.
/// Matches the general GDExt script-item allocation budget.
const MAX_CURVE_POINTS: usize = 65_536;
/// Maximum number of pixels written synchronously by `generate_image`.
/// Shared with `VoxelGeneratorGraph.generate_image_from_sdf`
/// (`graph_generator.rs`) so both image-writing entry points enforce the same
/// script workload budget.
pub(crate) const MAX_GENERATED_IMAGE_PIXELS: i64 = 65_536;

fn validate_finite_float(value: f32) -> Result<f32, &'static str> {
    if !value.is_finite() {
        return Err("value must be finite");
    }
    Ok(value)
}

fn validate_positive_finite_float(value: f32) -> Result<f32, &'static str> {
    if !value.is_finite() || value <= 0.0 {
        return Err("value must be finite and strictly positive");
    }
    Ok(value)
}

fn validate_unit_float(value: f32) -> Result<f32, &'static str> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err("value must be finite and between zero and one");
    }
    Ok(value)
}

fn validate_curve_point_count(count: i32) -> Result<usize, &'static str> {
    let count = usize::try_from(count.max(2)).map_err(|_| "curve point count is invalid")?;
    if count > MAX_CURVE_POINTS {
        return Err("curve point count exceeds the script allocation limit");
    }
    Ok(count)
}

fn prepare_identity_curve(
    count: i32,
) -> Result<(i32, voxel_core::generators::simple::Curve), &'static str> {
    let count = validate_curve_point_count(count)?;
    let point_count = i32::try_from(count).map_err(|_| "curve point count exceeds i32")?;
    Ok((
        point_count,
        voxel_core::generators::simple::Curve::identity(count),
    ))
}

fn validate_curve_points(values: &[f32]) -> Result<usize, &'static str> {
    let count = i32::try_from(values.len()).map_err(|_| "curve point count exceeds i32")?;
    let count = validate_curve_point_count(count)?;
    if values.len() < 2 {
        return Err("curve needs at least two points");
    }
    if values.iter().any(|value| !value.is_finite()) {
        return Err("curve points must be finite");
    }
    Ok(count)
}

fn checked_square_work(side: u64) -> Result<u64, &'static str> {
    side.checked_mul(side).ok_or("grid cell count overflowed")
}

fn validate_spot_grid_work(grid_size: i32) -> Result<u64, &'static str> {
    let side = u64::try_from(grid_size).map_err(|_| "grid size must be non-negative")?;
    let work = checked_square_work(side)?;
    if work > MAX_SPOT_GRID_CELLS {
        return Err("grid cell count exceeds the script workload limit");
    }
    Ok(work)
}

fn validate_spot_coordinate_work(grid_size: i32, radius: f32) -> Result<(), &'static str> {
    validate_spot_grid_work(grid_size)?;
    let radius = validate_positive_finite_float(radius)?;
    let last = grid_size.saturating_sub(1) as f32;
    if !(last * radius).is_finite() {
        return Err("scaled spot coordinate is not finite");
    }
    Ok(())
}

// === Pure (engine-free) noise helpers ===
//
// GD-backed structs cannot be constructed in unit tests (they need a live
// Godot engine), so every behavior below is extracted into plain functions
// over plain data. The `#[func]` methods delegate to these so script-visible
// behavior and tested behavior cannot diverge.

/// Engine-free snapshot of the pinned `ZN_FastNoiseLite` properties (enum
/// values use the pinned integer constants). The core turns one into a
/// sampler; nothing here depends on the engine, so the defaults the class
/// starts with are pinned in plain `cargo test`.
#[derive(Debug, Clone, Copy, PartialEq)]
struct FastNoiseLiteConfig {
    /// Deterministic seed.
    seed: i32,
    /// Frequency (strictly positive finite; `1 / period`).
    frequency: f32,
    /// Noise type (0..=5, see the pinned `NoiseType` constants).
    noise_type: i32,
    /// Fractal type (0..=3, see the pinned `FractalType` constants).
    fractal_type: i32,
    /// Fractal octaves (>=1).
    fractal_octaves: i32,
    /// Fractal lacunarity (finite).
    fractal_lacunarity: f32,
    /// Fractal gain (finite).
    fractal_gain: f32,
    /// Fractal weighted strength ([0,1]).
    fractal_weighted_strength: f32,
    /// Fractal ping-pong strength (finite).
    fractal_ping_pong_strength: f32,
    /// Cellular distance function (0..=3).
    cellular_distance_function: i32,
    /// Cellular jitter (finite).
    cellular_jitter: f32,
    /// Cellular return type (0..=6).
    cellular_return_type: i32,
    /// 3D rotation type (0..=2).
    rotation_type_3d: i32,
}

impl FastNoiseLiteConfig {
    /// Pinned upstream defaults (ZN_FastNoiseLite.xml): seed=0,
    /// noise_type=OpenSimplex2(0), fractal_type=FBm(1), fractal_octaves=3,
    /// fractal_lacunarity=2.0, fractal_gain=0.5,
    /// fractal_weighted_strength=0.0, fractal_ping_pong_strength=2.0,
    /// cellular_distance_function=EuclideanSq(1), cellular_jitter=1.0,
    /// cellular_return_type=Distance(1), rotation_type_3d=None(0),
    /// period=64.0 (frequency 1/64).
    fn pinned_defaults() -> Self {
        let period = 64.0_f32;
        Self {
            seed: 0,
            frequency: 1.0 / period,
            noise_type: 0,
            fractal_type: 1,
            fractal_octaves: 3,
            fractal_lacunarity: 2.0,
            fractal_gain: 0.5,
            fractal_weighted_strength: 0.0,
            fractal_ping_pong_strength: 2.0,
            cellular_distance_function: 1,
            cellular_jitter: 1.0,
            cellular_return_type: 1,
            rotation_type_3d: 0,
        }
    }

    /// These properties as the core reads them, every setting a sampler takes.
    fn to_core(self) -> NoiseConfig {
        use crate::generators::{
            cellular_distance_from_godot_enum, cellular_return_from_godot_enum,
            fractal_type_from_godot_enum, noise_type_from_godot_enum, rotation_from_godot_enum,
        };
        NoiseConfig {
            seed: Some(self.seed),
            frequency: Some(self.frequency),
            noise_type: noise_type_from_godot_enum(self.noise_type),
            fractal_type: fractal_type_from_godot_enum(self.fractal_type),
            fractal_octaves: Some(self.fractal_octaves.max(1)),
            fractal_lacunarity: Some(self.fractal_lacunarity),
            fractal_gain: Some(self.fractal_gain),
            fractal_weighted_strength: Some(self.fractal_weighted_strength),
            fractal_ping_pong_strength: Some(self.fractal_ping_pong_strength),
            rotation_type_3d: rotation_from_godot_enum(self.rotation_type_3d),
            cellular_distance_function: cellular_distance_from_godot_enum(
                self.cellular_distance_function,
            ),
            cellular_return_type: cellular_return_from_godot_enum(self.cellular_return_type),
            cellular_jitter: Some(self.cellular_jitter),
            ..NoiseConfig::default()
        }
    }
}

// === Noise Resources (5) ===

/// FastNoiseLite noise resource. Wraps
/// [`voxel_core::generators::simple::Noise`] (which wraps
/// `fastnoise_lite::FastNoiseLite`) — `sample_3d` configures the sampler from
/// the resource's seed/frequency/noise_type and returns the raw 3D noise value
/// at a world point, exercising the full noise pipeline through the binding.
///
/// The pinned GDScript-facing properties mirror upstream `ZN_FastNoiseLite`.
/// Properties without a fastnoise-lite `set_*` counterpart on the live sampler
/// are still stored faithfully so GDScript reads round-trip
/// (`set X; get X == X`); they are applied to a freshly-built sampler in
/// `sample_*` so the noise actually reflects them.
#[derive(GodotClass)]
#[class(base = Resource, tool, rename = ZN_FastNoiseLite)]
pub struct FastNoiseLiteGD {
    base: Base<Resource>,
    /// Deterministic seed (backing field for the pinned `seed` property).
    seed_value: i32,
    /// Frequency (backing field; strictly positive finite). Exposed via the
    /// canonical `frequency` property.
    frequency_value: f32,
    /// Noise type: 0 = OpenSimplex2, 1 = OpenSimplex2S, 2 = Cellular,
    /// 3 = Perlin, 4 = ValueCubic, 5 = Value. Mirrors `NoiseType`.
    noise_type_value: i32,
    /// Fractal type (0=None,1=FBm,2=Ridged,3=PingPong).
    fractal_type_value: i32,
    /// Fractal octaves (>=1).
    fractal_octaves_value: i32,
    /// Fractal lacunarity (finite).
    fractal_lacunarity_value: f32,
    /// Fractal gain (finite).
    fractal_gain_value: f32,
    /// Fractal weighted strength ([0,1] unit float).
    fractal_weighted_strength_value: f32,
    /// Fractal ping-pong strength (finite).
    fractal_ping_pong_strength_value: f32,
    /// Cellular distance function (0=Euclidean,1=EuclideanSq,2=Manhattan,3=Hybrid).
    cellular_distance_function_value: i32,
    /// Cellular jitter (finite).
    cellular_jitter_value: f32,
    /// Cellular return type (0..=6).
    cellular_return_type_value: i32,
    /// 3D rotation type (0=None,1=ImproveXYPlanes,2=ImproveXZPlanes).
    rotation_type_3d_value: i32,
    /// Period (backing field; strictly positive finite). Upstream exposes
    /// `period` instead of `frequency`; `frequency == 1/period`.
    period_value: f32,
    /// Gradient moving sampled positions (backing field of `warp_noise`).
    warp_noise_resource: Option<Gd<FastNoiseLiteGradientGD>>,
    /// The sampler built from the properties with the settings it was built
    /// for. Rebuilt only when a setting changed since the last sample.
    sampler_cache: Mutex<Option<(NoiseConfig, Arc<CoreNoiseSampler>)>>,
    /// The pinned GDScript-facing `noise_type` property.
    #[export]
    #[var(hint = ENUM, hint_string = "OpenSimplex2,OpenSimplex2S,Cellular,Perlin,ValueCubic,Value", get = get_noise_type, set = set_noise_type)]
    noise_type: PhantomVar<i32>,
    /// The pinned GDScript-facing `seed` property.
    #[export]
    #[var(get = get_seed, set = set_seed)]
    seed: PhantomVar<i32>,
    /// The pinned GDScript-facing `period` property (upstream's name for
    /// `1/frequency`). Updating `period` updates `frequency` and vice versa.
    #[export]
    #[var(hint = RANGE, hint_string = "0.0001,10000.0,0.1,or_greater,exp", get = get_period, set = set_period)]
    period: PhantomVar<f32>,
    /// The pinned GDScript-facing `warp_noise` property.
    #[export]
    #[var(hint = RESOURCE_TYPE, hint_string = "ZN_FastNoiseLiteGradient", get = get_warp_noise, set = set_warp_noise)]
    warp_noise: PhantomVar<Option<Gd<FastNoiseLiteGradientGD>>>,
    /// The pinned GDScript-facing `frequency` property.
    #[export]
    #[var(get = get_frequency, set = set_frequency)]
    frequency: PhantomVar<f32>,
    /// The pinned GDScript-facing `fractal_type` property.
    #[export_group(name = "Fractal")]
    #[export]
    #[var(hint = ENUM, hint_string = "None,FBm,Ridged,PingPong", get = get_fractal_type, set = set_fractal_type)]
    fractal_type: PhantomVar<i32>,
    /// The pinned GDScript-facing `fractal_octaves` property.
    #[export]
    #[var(hint = RANGE, hint_string = "1,32,1", get = get_fractal_octaves, set = set_fractal_octaves)]
    fractal_octaves: PhantomVar<i32>,
    /// The pinned GDScript-facing `fractal_lacunarity` property.
    #[export]
    #[var(get = get_fractal_lacunarity, set = set_fractal_lacunarity)]
    fractal_lacunarity: PhantomVar<f32>,
    /// The pinned GDScript-facing `fractal_gain` property.
    #[export]
    #[var(hint = RANGE, hint_string = "0.0,1.0,0.01", get = get_fractal_gain, set = set_fractal_gain)]
    fractal_gain: PhantomVar<f32>,
    /// The pinned GDScript-facing `fractal_ping_pong_strength` property.
    #[export]
    #[var(get = get_fractal_ping_pong_strength, set = set_fractal_ping_pong_strength)]
    fractal_ping_pong_strength: PhantomVar<f32>,
    /// The pinned GDScript-facing `fractal_weighted_strength` property.
    #[export]
    #[var(get = get_fractal_weighted_strength, set = set_fractal_weighted_strength)]
    fractal_weighted_strength: PhantomVar<f32>,
    /// The pinned GDScript-facing `cellular_distance_function` property.
    #[export_group(name = "Cellular")]
    #[export]
    #[var(hint = ENUM, hint_string = "DistanceEuclidean,DistanceEuclideanSq,Manhattan,Hybrid", get = get_cellular_distance_function, set = set_cellular_distance_function)]
    cellular_distance_function: PhantomVar<i32>,
    /// The pinned GDScript-facing `cellular_return_type` property.
    #[export]
    #[var(hint = ENUM, hint_string = "CellValue,Distance,Distance2,Distance2Add,Distance2Sub,Distance2Mul,Distance2Div", get = get_cellular_return_type, set = set_cellular_return_type)]
    cellular_return_type: PhantomVar<i32>,
    /// The pinned GDScript-facing `cellular_jitter` property.
    #[export]
    #[var(hint = RANGE, hint_string = "0.0,1.0,0.01", get = get_cellular_jitter, set = set_cellular_jitter)]
    cellular_jitter: PhantomVar<f32>,
    /// The pinned GDScript-facing `rotation_type_3d` property.
    #[export_group(name = "Advanced")]
    #[export]
    #[var(hint = ENUM, hint_string = "None,ImproveXYPlanes,ImproveXZPlanes", get = get_rotation_type_3d, set = set_rotation_type_3d)]
    rotation_type_3d: PhantomVar<i32>,
}
#[godot_api]
impl IResource for FastNoiseLiteGD {
    fn init(base: Base<Resource>) -> Self {
        // Pinned upstream defaults; the authoritative source is
        // `FastNoiseLiteConfig::pinned_defaults` (see the pinned XML).
        let defaults = FastNoiseLiteConfig::pinned_defaults();
        Self {
            base,
            seed_value: defaults.seed,
            frequency_value: defaults.frequency,
            noise_type_value: defaults.noise_type,
            fractal_type_value: defaults.fractal_type,
            fractal_octaves_value: defaults.fractal_octaves,
            fractal_lacunarity_value: defaults.fractal_lacunarity,
            fractal_gain_value: defaults.fractal_gain,
            fractal_weighted_strength_value: defaults.fractal_weighted_strength,
            fractal_ping_pong_strength_value: defaults.fractal_ping_pong_strength,
            cellular_distance_function_value: defaults.cellular_distance_function,
            cellular_jitter_value: defaults.cellular_jitter,
            cellular_return_type_value: defaults.cellular_return_type,
            rotation_type_3d_value: defaults.rotation_type_3d,
            period_value: 1.0 / defaults.frequency,
            warp_noise_resource: None,
            sampler_cache: Mutex::new(None),
            seed: PhantomVar::default(),
            frequency: PhantomVar::default(),
            noise_type: PhantomVar::default(),
            fractal_type: PhantomVar::default(),
            fractal_octaves: PhantomVar::default(),
            fractal_lacunarity: PhantomVar::default(),
            fractal_gain: PhantomVar::default(),
            fractal_weighted_strength: PhantomVar::default(),
            fractal_ping_pong_strength: PhantomVar::default(),
            cellular_distance_function: PhantomVar::default(),
            cellular_jitter: PhantomVar::default(),
            cellular_return_type: PhantomVar::default(),
            rotation_type_3d: PhantomVar::default(),
            period: PhantomVar::default(),
            warp_noise: PhantomVar::default(),
        }
    }
}

impl FastNoiseLiteGD {
    /// Snapshot of the current pinned properties as an engine-free config.
    fn config(&self) -> FastNoiseLiteConfig {
        FastNoiseLiteConfig {
            seed: self.seed_value,
            frequency: self.frequency_value,
            noise_type: self.noise_type_value,
            fractal_type: self.fractal_type_value,
            fractal_octaves: self.fractal_octaves_value,
            fractal_lacunarity: self.fractal_lacunarity_value,
            fractal_gain: self.fractal_gain_value,
            fractal_weighted_strength: self.fractal_weighted_strength_value,
            fractal_ping_pong_strength: self.fractal_ping_pong_strength_value,
            cellular_distance_function: self.cellular_distance_function_value,
            cellular_jitter: self.cellular_jitter_value,
            cellular_return_type: self.cellular_return_type_value,
            rotation_type_3d: self.rotation_type_3d_value,
        }
    }

    /// Every setting of the resource as the core reads it, its warp included.
    pub(crate) fn core_config(&self) -> NoiseConfig {
        let mut config = self.config().to_core();
        config.warp = self
            .warp_noise_resource
            .as_ref()
            .map(|warp| Box::new(warp.bind().core_warp_config()));
        config
    }

    /// The sampler of the resource's settings, rebuilt when they changed.
    fn sampler(&self) -> Arc<CoreNoiseSampler> {
        let config = self.core_config();
        let mut cache = self
            .sampler_cache
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if let Some((cached, sampler)) = cache.as_ref() {
            if *cached == config {
                return Arc::clone(sampler);
            }
        }
        let sampler = Arc::new(config.sampler());
        *cache = Some((config, Arc::clone(&sampler)));
        sampler
    }
}

#[godot_api]
impl FastNoiseLiteGD {
    // Pinned `NoiseType` enum constants (see upstream ZN_FastNoiseLite.xml).
    #[constant]
    const TYPE_OPEN_SIMPLEX_2: i64 = 0;
    #[constant]
    const TYPE_OPEN_SIMPLEX_2S: i64 = 1;
    #[constant]
    const TYPE_CELLULAR: i64 = 2;
    #[constant]
    const TYPE_PERLIN: i64 = 3;
    #[constant]
    const TYPE_VALUE_CUBIC: i64 = 4;
    #[constant]
    const TYPE_VALUE: i64 = 5;
    // Pinned `FractalType` enum constants.
    #[constant]
    const FRACTAL_NONE: i64 = 0;
    #[constant]
    const FRACTAL_FBM: i64 = 1;
    #[constant]
    const FRACTAL_RIDGED: i64 = 2;
    #[constant]
    const FRACTAL_PING_PONG: i64 = 3;
    // Pinned `RotationType3D` enum constants.
    #[constant]
    const ROTATION_3D_NONE: i64 = 0;
    #[constant]
    const ROTATION_3D_IMPROVE_XY_PLANES: i64 = 1;
    #[constant]
    const ROTATION_3D_IMPROVE_XZ_PLANES: i64 = 2;
    // Pinned `CellularDistanceFunction` enum constants.
    #[constant]
    const CELLULAR_DISTANCE_EUCLIDEAN: i64 = 0;
    #[constant]
    const CELLULAR_DISTANCE_EUCLIDEAN_SQ: i64 = 1;
    #[constant]
    const CELLULAR_DISTANCE_MANHATTAN: i64 = 2;
    #[constant]
    const CELLULAR_DISTANCE_HYBRID: i64 = 3;
    // Pinned `CellularReturnType` enum constants.
    #[constant]
    const CELLULAR_RETURN_CELL_VALUE: i64 = 0;
    #[constant]
    const CELLULAR_RETURN_DISTANCE: i64 = 1;
    #[constant]
    const CELLULAR_RETURN_DISTANCE_2: i64 = 2;
    #[constant]
    const CELLULAR_RETURN_DISTANCE_2_ADD: i64 = 3;
    #[constant]
    const CELLULAR_RETURN_DISTANCE_2_SUB: i64 = 4;
    #[constant]
    const CELLULAR_RETURN_DISTANCE_2_MUL: i64 = 5;
    #[constant]
    const CELLULAR_RETURN_DISTANCE_2_DIV: i64 = 6;

    /// Noise of the 3D position `(x,y,z)`: every setting of the resource,
    /// and where a `warp_noise` is assigned, the position it moved before the
    /// noise samples it. Returns a value in roughly `[-1, 1]`, deterministic
    /// for a fixed configuration.
    #[func]
    fn sample_3d(&self, x: f32, y: f32, z: f32) -> f32 {
        if validate_positive_finite_float(self.frequency_value).is_err()
            || [x, y, z].iter().any(|value| !value.is_finite())
        {
            godot_error!("ZN_FastNoiseLite.sample_3d: frequency must be positive and all coordinates must be finite");
            return 0.0;
        }
        self.sampler().get_noise_3d(x, y, z)
    }

    /// Noise of the 2D position `(x,y)`: every setting of the resource, as
    /// `sample_3d` applies them, through the library's 2D sampler.
    #[func]
    fn sample_2d(&self, x: f32, y: f32) -> f32 {
        if validate_positive_finite_float(self.frequency_value).is_err()
            || [x, y].iter().any(|value| !value.is_finite())
        {
            godot_error!("ZN_FastNoiseLite.sample_2d: frequency must be positive and all coordinates must be finite");
            return 0.0;
        }
        self.sampler().get_noise_2d(x, y)
    }

    /// The gradient moving sampled positions, or `None` when positions are
    /// sampled as they are.
    #[func]
    fn get_warp_noise(&self) -> Option<Gd<FastNoiseLiteGradientGD>> {
        self.warp_noise_resource.clone()
    }

    #[func]
    fn set_warp_noise(&mut self, warp_noise: Option<Gd<FastNoiseLiteGradientGD>>) {
        self.warp_noise_resource = warp_noise;
    }

    /// Frequency (higher = more detail; strictly positive finite). Updating
    /// `frequency` keeps `period` in sync (`period = 1/frequency`).
    #[func]
    fn get_frequency(&self) -> f32 {
        self.frequency_value
    }

    #[func]
    fn set_frequency(&mut self, value: f32) {
        if validate_positive_finite_float(value).is_err() {
            godot_error!("ZN_FastNoiseLite.set_frequency: value must be finite and positive");
            return;
        }
        self.frequency_value = value;
        self.period_value = 1.0 / value;
    }

    // -----------------------------------------------------------------
    // Pinned ZN_FastNoiseLite methods.
    // -----------------------------------------------------------------

    /// Get the raw 3D noise value at `(x,y,z)`. Equivalent to `sample_3d` but
    /// matches upstream's pinned method name.
    #[func]
    fn get_noise_3d(&self, x: f32, y: f32, z: f32) -> f32 {
        self.sample_3d(x, y, z)
    }

    /// Get the raw 2D noise value at `(x,y)`, sampled with the library's true
    /// 2D sampler. Matches upstream's pinned `get_noise_2d`.
    #[func]
    fn get_noise_2d(&self, x: f32, y: f32) -> f32 {
        self.sample_2d(x, y)
    }

    /// Get the raw 3D noise value at `position`. Matches upstream's pinned
    /// `get_noise_3dv(Vector3)`: the same sample `get_noise_3d` gives the
    /// three coordinates of `position`.
    #[func]
    fn get_noise_3dv(&self, position: Vector3) -> f32 {
        self.get_noise_3d(position.x, position.y, position.z)
    }

    /// Get the raw 2D noise value at `position`. Matches upstream's pinned
    /// `get_noise_2dv`: the same sample `get_noise_2d` gives the two
    /// coordinates of `position`.
    #[func]
    fn get_noise_2dv(&self, position: Vector2) -> f32 {
        self.get_noise_2d(position.x, position.y)
    }

    // -----------------------------------------------------------------
    // Pinned ZN_FastNoiseLite properties (transactional get/set pairs).
    // -----------------------------------------------------------------

    /// Noise seed.
    #[func]
    fn get_seed(&self) -> i32 {
        self.seed_value
    }

    #[func]
    fn set_seed(&mut self, seed: i32) {
        self.seed_value = seed;
    }

    /// Noise type enum value (0..=5).
    #[func]
    fn get_noise_type(&self) -> i32 {
        self.noise_type_value
    }

    #[func]
    fn set_noise_type(&mut self, value: i32) {
        self.noise_type_value = value.clamp(0, 5);
    }

    /// Fractal type enum value (0..=3).
    #[func]
    fn get_fractal_type(&self) -> i32 {
        self.fractal_type_value
    }

    #[func]
    fn set_fractal_type(&mut self, value: i32) {
        self.fractal_type_value = value.clamp(0, 3);
    }

    /// Fractal octaves (>=1).
    #[func]
    fn get_fractal_octaves(&self) -> i32 {
        self.fractal_octaves_value
    }

    #[func]
    fn set_fractal_octaves(&mut self, value: i32) {
        self.fractal_octaves_value = value.max(1);
    }

    /// Fractal lacunarity (finite).
    #[func]
    fn get_fractal_lacunarity(&self) -> f32 {
        self.fractal_lacunarity_value
    }

    #[func]
    fn set_fractal_lacunarity(&mut self, value: f32) {
        if validate_finite_float(value).is_err() {
            godot_error!("ZN_FastNoiseLite.set_fractal_lacunarity: value must be finite");
            return;
        }
        self.fractal_lacunarity_value = value;
    }

    /// Fractal gain (finite).
    #[func]
    fn get_fractal_gain(&self) -> f32 {
        self.fractal_gain_value
    }

    #[func]
    fn set_fractal_gain(&mut self, value: f32) {
        if validate_finite_float(value).is_err() {
            godot_error!("ZN_FastNoiseLite.set_fractal_gain: value must be finite");
            return;
        }
        self.fractal_gain_value = value;
    }

    /// Fractal weighted strength (unit float in [0,1]).
    #[func]
    fn get_fractal_weighted_strength(&self) -> f32 {
        self.fractal_weighted_strength_value
    }

    #[func]
    fn set_fractal_weighted_strength(&mut self, value: f32) {
        if validate_unit_float(value).is_err() {
            godot_error!(
                "ZN_FastNoiseLite.set_fractal_weighted_strength: value must be finite and in [0,1]"
            );
            return;
        }
        self.fractal_weighted_strength_value = value;
    }

    /// Fractal ping-pong strength (finite).
    #[func]
    fn get_fractal_ping_pong_strength(&self) -> f32 {
        self.fractal_ping_pong_strength_value
    }

    #[func]
    fn set_fractal_ping_pong_strength(&mut self, value: f32) {
        if validate_finite_float(value).is_err() {
            godot_error!("ZN_FastNoiseLite.set_fractal_ping_pong_strength: value must be finite");
            return;
        }
        self.fractal_ping_pong_strength_value = value;
    }

    /// Cellular distance function enum value (0..=3).
    #[func]
    fn get_cellular_distance_function(&self) -> i32 {
        self.cellular_distance_function_value
    }

    #[func]
    fn set_cellular_distance_function(&mut self, value: i32) {
        self.cellular_distance_function_value = value.clamp(0, 3);
    }

    /// Cellular jitter (finite).
    #[func]
    fn get_cellular_jitter(&self) -> f32 {
        self.cellular_jitter_value
    }

    #[func]
    fn set_cellular_jitter(&mut self, value: f32) {
        if validate_finite_float(value).is_err() {
            godot_error!("ZN_FastNoiseLite.set_cellular_jitter: value must be finite");
            return;
        }
        self.cellular_jitter_value = value;
    }

    /// Cellular return type enum value (0..=6).
    #[func]
    fn get_cellular_return_type(&self) -> i32 {
        self.cellular_return_type_value
    }

    #[func]
    fn set_cellular_return_type(&mut self, value: i32) {
        self.cellular_return_type_value = value.clamp(0, 6);
    }

    /// 3D rotation type enum value (0..=2).
    #[func]
    fn get_rotation_type_3d(&self) -> i32 {
        self.rotation_type_3d_value
    }

    #[func]
    fn set_rotation_type_3d(&mut self, value: i32) {
        self.rotation_type_3d_value = value.clamp(0, 2);
    }

    /// Period (`1/frequency`; strictly positive finite). Updating `period`
    /// keeps `frequency` in sync.
    #[func]
    fn get_period(&self) -> f32 {
        self.period_value
    }

    #[func]
    fn set_period(&mut self, value: f32) {
        if validate_positive_finite_float(value).is_err() {
            godot_error!("ZN_FastNoiseLite.set_period: value must be finite and positive");
            return;
        }
        self.period_value = value;
        self.frequency_value = 1.0 / value;
    }
}

type SamplerSettings = [i64; 13];

fn setting(value: f32) -> i64 {
    i64::from(value.to_bits())
}

/// The sampler built from `settings`, when `cache` holds it for these settings.
fn cached_sampler(
    cache: &Mutex<Option<(SamplerSettings, Arc<NoiseSampler>)>>,
    settings: SamplerSettings,
    build: impl FnOnce() -> NoiseSampler,
) -> Arc<NoiseSampler> {
    let mut cache = cache.lock().unwrap_or_else(|error| error.into_inner());
    if let Some((cached_settings, sampler)) = cache.as_ref() {
        if *cached_settings == settings {
            return Arc::clone(sampler);
        }
    }
    let sampler = Arc::new(build());
    *cache = Some((settings, Arc::clone(&sampler)));
    sampler
}

// ---------------------------------------------------------------------------
// FastNoiseLiteGradientGD — ZN_FastNoiseLiteGradient
// ---------------------------------------------------------------------------

/// The settings of `ZN_FastNoiseLiteGradient` as plain values, as
/// `FastNoiseLiteConfig` is for `ZN_FastNoiseLite`: the defaults the class
/// starts with are pinned in plain `cargo test`, and the core turns one into
/// a domain warp.
#[derive(Debug, Clone, Copy, PartialEq)]
struct FastNoiseLiteGradientConfig {
    seed: i32,
    /// Size in voxels of one noise unit: the frequency is its reciprocal.
    period: f32,
    /// One of the `TYPE_*` constants (0..=2).
    noise_type: i32,
    /// One of the `FRACTAL_*` constants (0..=2).
    fractal_type: i32,
    /// Fractal octaves (at least 1).
    fractal_octaves: i32,
    fractal_lacunarity: f32,
    fractal_gain: f32,
    /// Maximum distance a position is moved.
    amplitude: f32,
    /// One of the `ROTATION_3D_*` constants (0..=2).
    rotation_type_3d: i32,
}

impl FastNoiseLiteGradientConfig {
    /// Pinned upstream defaults (ZN_FastNoiseLiteGradient.xml): seed=0,
    /// noise_type=Value(2), fractal_type=None(0), fractal_octaves=3,
    /// fractal_lacunarity=2.0, fractal_gain=0.5, period=64.0,
    /// rotation_type_3d=None(0), amplitude=30.0.
    fn pinned_defaults() -> Self {
        Self {
            seed: 0,
            period: 64.0,
            noise_type: 2,
            fractal_type: 0,
            fractal_octaves: 3,
            fractal_lacunarity: 2.0,
            fractal_gain: 0.5,
            amplitude: 30.0,
            rotation_type_3d: 0,
        }
    }

    /// These properties as the core reads them, every setting a domain warp
    /// takes. The period is the reciprocal of the frequency, as upstream sets
    /// it, and below its least value that one is taken.
    fn to_core(self) -> WarpConfig {
        use crate::generators::{
            rotation_from_godot_enum, warp_fractal_from_godot_enum, warp_type_from_godot_enum,
        };
        WarpConfig {
            noise_type: warp_type_from_godot_enum(self.noise_type),
            seed: Some(self.seed),
            frequency: Some(1.0 / self.period.max(0.0001)),
            amplitude: Some(self.amplitude),
            fractal_type: warp_fractal_from_godot_enum(self.fractal_type),
            fractal_octaves: Some(self.fractal_octaves.max(1)),
            fractal_lacunarity: Some(self.fractal_lacunarity),
            fractal_gain: Some(self.fractal_gain),
            rotation_type_3d: rotation_from_godot_enum(self.rotation_type_3d),
        }
    }
}

/// Coherent and fractal noise gradients, used to perturb positions before
/// they are sampled with a `ZN_FastNoiseLite`. Matches upstream
/// `ZN_FastNoiseLiteGradient`: a thin wrapper over FastNoiseLite's domain warp.
#[derive(GodotClass)]
#[class(base = Resource, tool, rename = ZN_FastNoiseLiteGradient)]
pub struct FastNoiseLiteGradientGD {
    base: Base<Resource>,
    /// One of the `TYPE_*` constants.
    #[export]
    #[var(hint = ENUM, hint_string = "OpenSimplex2,OpenSimplex2Reduced,Value")]
    noise_type: i32,
    #[export]
    seed: i32,
    /// Size in voxels of one noise unit (`1/frequency`). Upstream default 64.
    #[export]
    #[var(hint = RANGE, hint_string = "0.0001,10000.0,0.1,or_greater,exp")]
    period: f32,
    /// Maximum distance a position is moved.
    #[export]
    #[var(hint = RANGE, hint_string = "0.0001,10000.0,0.1,exp")]
    amplitude: f32,
    /// One of the `FRACTAL_*` constants.
    #[export_group(name = "Fractal")]
    #[export]
    #[var(hint = ENUM, hint_string = "None,DomainWarpProgressive,DomainWarpIndependent")]
    fractal_type: i32,
    #[export]
    #[var(hint = RANGE, hint_string = "1,32,1")]
    fractal_octaves: i32,
    #[export]
    fractal_lacunarity: f32,
    #[export]
    fractal_gain: f32,
    /// One of the `ROTATION_3D_*` constants.
    #[export_group(name = "Advanced")]
    #[export]
    #[var(hint = ENUM, hint_string = "None,ImproveXYPlanes,ImproveXZPlanes")]
    rotation_type_3d: i32,
    /// The sampler built from the properties, with the settings it was built
    /// for. Rebuilt only when a setting changed since the last warp.
    sampler_cache: Mutex<Option<(SamplerSettings, Arc<NoiseSampler>)>>,
}

#[godot_api]
impl IResource for FastNoiseLiteGradientGD {
    fn init(base: Base<Resource>) -> Self {
        let pinned = FastNoiseLiteGradientConfig::pinned_defaults();
        Self {
            base,
            amplitude: pinned.amplitude,
            fractal_gain: pinned.fractal_gain,
            fractal_lacunarity: pinned.fractal_lacunarity,
            fractal_octaves: pinned.fractal_octaves,
            fractal_type: pinned.fractal_type,
            noise_type: pinned.noise_type,
            period: pinned.period,
            rotation_type_3d: pinned.rotation_type_3d,
            seed: pinned.seed,
            sampler_cache: Mutex::new(None),
        }
    }
}

#[godot_api]
impl FastNoiseLiteGradientGD {
    /// OpenSimplex2 gradient.
    #[constant]
    const TYPE_OPEN_SIMPLEX_2: i64 = 0;
    /// OpenSimplex2 with a wider, smoother gradient.
    #[constant]
    const TYPE_OPEN_SIMPLEX_2_REDUCED: i64 = 1;
    /// Value gradient.
    #[constant]
    const TYPE_VALUE: i64 = 2;

    /// A single gradient.
    #[constant]
    const FRACTAL_NONE: i64 = 0;
    /// Each octave warps the position the previous ones moved to.
    #[constant]
    const FRACTAL_DOMAIN_WARP_PROGRESSIVE: i64 = 1;
    /// Each octave warps the original position.
    #[constant]
    const FRACTAL_DOMAIN_WARP_INDEPENDENT: i64 = 2;

    /// No rotation.
    #[constant]
    const ROTATION_3D_NONE: i64 = 0;
    /// For noise mostly seen from above (terrain).
    #[constant]
    const ROTATION_3D_IMPROVE_XY_PLANES: i64 = 1;
    /// For noise mostly seen from the side.
    #[constant]
    const ROTATION_3D_IMPROVE_XZ_PLANES: i64 = 2;

    /// Where the warp moves `position`: the 2D position once the gradient
    /// has moved it, as upstream's `warp_2d` returns it in place.
    #[func]
    fn warp_2d(&self, position: Vector2) -> Vector2 {
        if !position.x.is_finite() || !position.y.is_finite() {
            godot_error!("ZN_FastNoiseLiteGradient.warp_2d: position must be finite");
            return Vector2::ZERO;
        }
        let (x, y) = self.sampler().domain_warp_2d(position.x, position.y);
        Vector2::new(x, y)
    }

    /// Where the warp moves `position`: the 3D position once the gradient
    /// has moved it, as upstream's `warp_3d` returns it in place.
    #[func]
    fn warp_3d(&self, position: Vector3) -> Vector3 {
        if !position.x.is_finite() || !position.y.is_finite() || !position.z.is_finite() {
            godot_error!("ZN_FastNoiseLiteGradient.warp_3d: position must be finite");
            return Vector3::ZERO;
        }
        let (x, y, z) = self
            .sampler()
            .domain_warp_3d(position.x, position.y, position.z);
        Vector3::new(x, y, z)
    }
}

impl FastNoiseLiteGradientGD {
    fn sampler_settings(&self) -> SamplerSettings {
        [
            i64::from(self.seed),
            setting(self.period),
            i64::from(self.noise_type),
            i64::from(self.fractal_type),
            i64::from(self.fractal_octaves),
            setting(self.fractal_lacunarity),
            setting(self.fractal_gain),
            setting(self.amplitude),
            i64::from(self.rotation_type_3d),
            0,
            0,
            0,
            0,
        ]
    }

    /// The domain warp's settings, as the core reads them.
    pub(crate) fn core_warp_config(&self) -> WarpConfig {
        FastNoiseLiteGradientConfig {
            seed: self.seed,
            period: self.period,
            noise_type: self.noise_type,
            fractal_type: self.fractal_type,
            fractal_octaves: self.fractal_octaves,
            fractal_lacunarity: self.fractal_lacunarity,
            fractal_gain: self.fractal_gain,
            amplitude: self.amplitude,
            rotation_type_3d: self.rotation_type_3d,
        }
        .to_core()
    }

    /// The domain warp sampler configured from the properties.
    fn sampler(&self) -> Arc<NoiseSampler> {
        cached_sampler(&self.sampler_cache, self.sampler_settings(), || {
            self.core_warp_config().build()
        })
    }

    /// A gradient resource holding a domain warp of the engine: for a node the
    /// port's first model brought, which holds a warp no script ever handed
    /// over. A setting the warp leaves out is the library's own, as it was
    /// sampled.
    pub(crate) fn from_warp(warp: &WarpConfig) -> Gd<Self> {
        use voxel_core::fastnoise_lite::{
            DomainWarpType, FastNoiseLite, FractalType, RotationType3D,
        };
        let library = FastNoiseLite::default();
        let mut resource = Self::new_gd();
        {
            let mut bound = resource.bind_mut();
            bound.noise_type = match warp.noise_type.unwrap_or(library.domain_warp_type) {
                DomainWarpType::OpenSimplex2 => Self::TYPE_OPEN_SIMPLEX_2,
                DomainWarpType::OpenSimplex2Reduced => Self::TYPE_OPEN_SIMPLEX_2_REDUCED,
                DomainWarpType::BasicGrid => Self::TYPE_VALUE,
            } as i32;
            bound.seed = warp.seed.unwrap_or(library.seed);
            bound.period = 1.0 / warp.frequency.unwrap_or(library.frequency).max(0.0001);
            bound.amplitude = warp.amplitude.unwrap_or(library.domain_warp_amp);
            bound.fractal_type = match warp.fractal_type.unwrap_or(library.fractal_type) {
                FractalType::None => Self::FRACTAL_NONE,
                FractalType::FBm | FractalType::Ridged | FractalType::PingPong => {
                    Self::FRACTAL_DOMAIN_WARP_PROGRESSIVE
                }
                FractalType::DomainWarpProgressive => Self::FRACTAL_DOMAIN_WARP_PROGRESSIVE,
                FractalType::DomainWarpIndependent => Self::FRACTAL_DOMAIN_WARP_INDEPENDENT,
            } as i32;
            bound.fractal_octaves = warp.fractal_octaves.unwrap_or(library.octaves);
            bound.fractal_lacunarity = warp.fractal_lacunarity.unwrap_or(library.lacunarity);
            bound.fractal_gain = warp.fractal_gain.unwrap_or(library.gain);
            bound.rotation_type_3d = match warp.rotation_type_3d.unwrap_or(library.rotation_type_3d)
            {
                RotationType3D::None => Self::ROTATION_3D_NONE,
                RotationType3D::ImproveXYPlanes => Self::ROTATION_3D_IMPROVE_XY_PLANES,
                RotationType3D::ImproveXZPlanes => Self::ROTATION_3D_IMPROVE_XZ_PLANES,
            } as i32;
            // The properties were set past their setters: no sampler was built
            // for them.
            *bound.sampler_cache.get_mut().unwrap() = None;
        }
        resource
    }
}

/// FastNoise2 built-in sources and encoded trees shared with the generators and graph.
#[derive(GodotClass)]
#[class(base = Resource, tool, rename = FastNoise2)]
pub struct FastNoise2GD {
    base: Base<Resource>,
    /// Deterministic seed (default 1337).
    seed_value: i32,
    /// Frequency (backing field; strictly positive finite).
    frequency_value: f32,
    /// FastNoise2.NoiseType (0..=6).
    noise_type_value: i32,
    /// Fractal type (0..=3).
    fractal_type_value: i32,
    /// Fractal octaves (>=1).
    fractal_octaves_value: i32,
    /// Fractal lacunarity (finite).
    fractal_lacunarity_value: f32,
    /// Fractal gain (finite).
    fractal_gain_value: f32,
    /// Fractal ping-pong strength (finite).
    fractal_ping_pong_strength_value: f32,
    /// Cellular distance function (0..=4).
    cellular_distance_function_value: i32,
    /// Cellular jitter (finite).
    cellular_jitter_value: f32,
    /// Cellular return type (0..=4).
    cellular_return_type_value: i32,
    /// N-th closest cell index used in cellular distance calculations.
    cellular_index0_value: i32,
    /// Second N-th closest cell index.
    cellular_index1_value: i32,
    /// Period (`1/frequency`; strictly positive finite). Upstream exposes
    /// `period` instead of `frequency`.
    period_value: f32,
    /// Preserve the source text independently from its decoded, immutable graph.
    encoded_node_tree_value: GString,
    decoded_tree: Result<Arc<FastNoise2Tree>, &'static str>,
    /// Remap toggle (gates the linear output remap in `sample_*`).
    remap_enabled_value: bool,
    /// Remap input minimum (finite).
    remap_input_min_value: f32,
    /// Remap input maximum (finite).
    remap_input_max_value: f32,
    /// Remap output minimum (finite).
    remap_output_min_value: f32,
    /// Remap output maximum (finite).
    remap_output_max_value: f32,
    /// Terrace toggle (gates the stepped terrace transform in `sample_*`).
    terrace_enabled_value: bool,
    /// Terrace multiplier, i.e. step count (finite; 0 is a safe passthrough).
    terrace_multiplier_value: f32,
    /// Terrace smoothness in `[0,1]` (0 = hard steps, 1 = identity).
    terrace_smoothness_value: f32,
    /// The pinned GDScript-facing `noise_type` property.
    #[export]
    #[var(hint = ENUM, hint_string = "OpenSimplex2,Simplex,Perlin,Value,Cellular,EncodedNodeTree,CellularValue", get = get_noise_type, set = set_noise_type)]
    noise_type: PhantomVar<i32>,
    /// The pinned GDScript-facing `seed` property.
    #[export]
    #[var(get = get_seed, set = set_seed)]
    seed: PhantomVar<i32>,
    /// The pinned GDScript-facing `period` property.
    #[export]
    #[var(hint = RANGE, hint_string = "0.0001,10000.0,0.1,or_greater,exp", get = get_period, set = set_period)]
    period: PhantomVar<f32>,
    /// The pinned GDScript-facing `frequency` property.
    #[export]
    #[var(get = get_frequency, set = set_frequency)]
    frequency: PhantomVar<f32>,
    /// The pinned GDScript-facing `fractal_type` property.
    #[export_group(name = "Fractal")]
    #[export]
    #[var(hint = ENUM, hint_string = "None,FBm,Ridged,PingPong", get = get_fractal_type, set = set_fractal_type)]
    fractal_type: PhantomVar<i32>,
    /// The pinned GDScript-facing `fractal_octaves` property.
    #[export]
    #[var(hint = RANGE, hint_string = "1,32,1", get = get_fractal_octaves, set = set_fractal_octaves)]
    fractal_octaves: PhantomVar<i32>,
    /// The pinned GDScript-facing `fractal_lacunarity` property.
    #[export]
    #[var(get = get_fractal_lacunarity, set = set_fractal_lacunarity)]
    fractal_lacunarity: PhantomVar<f32>,
    /// The pinned GDScript-facing `fractal_gain` property.
    #[export]
    #[var(get = get_fractal_gain, set = set_fractal_gain)]
    fractal_gain: PhantomVar<f32>,
    /// The pinned GDScript-facing `fractal_ping_pong_strength` property.
    #[export]
    #[var(get = get_fractal_ping_pong_strength, set = set_fractal_ping_pong_strength)]
    fractal_ping_pong_strength: PhantomVar<f32>,
    /// The pinned GDScript-facing `cellular_distance_function` property.
    #[export_group(name = "Cellular")]
    #[export]
    #[var(hint = ENUM, hint_string = "Euclidean,EuclideanSq,Manhattan,Hybrid,MaxAxis", get = get_cellular_distance_function, set = set_cellular_distance_function)]
    cellular_distance_function: PhantomVar<i32>,
    /// The pinned GDScript-facing `cellular_return_type` property.
    #[export]
    #[var(hint = ENUM, hint_string = "Index0,Index0Add1,Index0Sub1,Index0Mul1,Index0Div1", get = get_cellular_return_type, set = set_cellular_return_type)]
    cellular_return_type: PhantomVar<i32>,
    /// The pinned GDScript-facing `cellular_index0` property.
    #[export]
    #[var(get = get_cellular_index0, set = set_cellular_index0)]
    cellular_index0: PhantomVar<i32>,
    /// The pinned GDScript-facing `cellular_index1` property.
    #[export]
    #[var(get = get_cellular_index1, set = set_cellular_index1)]
    cellular_index1: PhantomVar<i32>,
    /// The pinned GDScript-facing `cellular_jitter` property.
    #[export]
    #[var(hint = RANGE, hint_string = "0.0,1.0,0.01", get = get_cellular_jitter, set = set_cellular_jitter)]
    cellular_jitter: PhantomVar<f32>,
    /// The pinned GDScript-facing `terrace_enabled` property.
    #[export_group(name = "Terrace")]
    #[export]
    #[var(get = is_terrace_enabled, set = set_terrace_enabled)]
    terrace_enabled: PhantomVar<bool>,
    /// The pinned GDScript-facing `terrace_multiplier` property.
    #[export]
    #[var(hint = RANGE, hint_string = "0.0,100.0,0.1", get = get_terrace_multiplier, set = set_terrace_multiplier)]
    terrace_multiplier: PhantomVar<f32>,
    /// The pinned GDScript-facing `terrace_smoothness` property.
    #[export]
    #[var(hint = RANGE, hint_string = "0.0,1.0,0.01", get = get_terrace_smoothness, set = set_terrace_smoothness)]
    terrace_smoothness: PhantomVar<f32>,
    /// The pinned GDScript-facing `remap_enabled` property.
    #[export_group(name = "Remap")]
    #[export]
    #[var(get = is_remap_enabled, set = set_remap_enabled)]
    remap_enabled: PhantomVar<bool>,
    /// The pinned GDScript-facing `remap_input_min` property.
    #[export]
    #[var(get = get_remap_input_min, set = set_remap_input_min)]
    remap_input_min: PhantomVar<f32>,
    /// The pinned GDScript-facing `remap_input_max` property.
    #[export]
    #[var(get = get_remap_input_max, set = set_remap_input_max)]
    remap_input_max: PhantomVar<f32>,
    /// The pinned GDScript-facing `remap_output_min` property.
    #[export]
    #[var(get = get_remap_output_min, set = set_remap_output_min)]
    remap_output_min: PhantomVar<f32>,
    /// The pinned GDScript-facing `remap_output_max` property.
    #[export]
    #[var(get = get_remap_output_max, set = set_remap_output_max)]
    remap_output_max: PhantomVar<f32>,
    /// The pinned GDScript-facing `encoded_node_tree` property.
    #[export_group(name = "Advanced")]
    #[export]
    #[var(get = get_encoded_node_tree, set = set_encoded_node_tree)]
    encoded_node_tree: PhantomVar<GString>,
}
#[godot_api]
impl IResource for FastNoise2GD {
    fn init(base: Base<Resource>) -> Self {
        // Created as upstream creates it: every default in one place, with
        // the settings the generators read from the resource.
        let config = FastNoise2Config::pinned_defaults();
        Self {
            base,
            seed_value: config.seed,
            frequency_value: config.frequency,
            noise_type_value: config.noise_type,
            fractal_type_value: config.fractal_type,
            fractal_octaves_value: config.fractal_octaves,
            fractal_lacunarity_value: config.fractal_lacunarity,
            fractal_gain_value: config.fractal_gain,
            fractal_ping_pong_strength_value: config.fractal_ping_pong_strength,
            cellular_distance_function_value: config.cellular_distance_function,
            cellular_jitter_value: config.cellular_jitter,
            cellular_return_type_value: config.cellular_return_type,
            cellular_index0_value: config.cellular_indices[0],
            cellular_index1_value: config.cellular_indices[1],
            period_value: 1.0 / config.frequency,
            encoded_node_tree_value: GString::new(),
            decoded_tree: Err("empty encoded tree"),
            remap_enabled_value: false,
            remap_input_min_value: -1.0,
            remap_input_max_value: 1.0,
            remap_output_min_value: -1.0,
            remap_output_max_value: 1.0,
            terrace_enabled_value: false,
            terrace_multiplier_value: 1.0,
            terrace_smoothness_value: 0.0,
            seed: PhantomVar::default(),
            frequency: PhantomVar::default(),
            noise_type: PhantomVar::default(),
            fractal_type: PhantomVar::default(),
            fractal_octaves: PhantomVar::default(),
            fractal_lacunarity: PhantomVar::default(),
            fractal_gain: PhantomVar::default(),
            fractal_ping_pong_strength: PhantomVar::default(),
            cellular_distance_function: PhantomVar::default(),
            cellular_jitter: PhantomVar::default(),
            cellular_return_type: PhantomVar::default(),
            cellular_index0: PhantomVar::default(),
            cellular_index1: PhantomVar::default(),
            period: PhantomVar::default(),
            encoded_node_tree: PhantomVar::default(),
            remap_enabled: PhantomVar::default(),
            remap_input_min: PhantomVar::default(),
            remap_input_max: PhantomVar::default(),
            remap_output_min: PhantomVar::default(),
            remap_output_max: PhantomVar::default(),
            terrace_enabled: PhantomVar::default(),
            terrace_multiplier: PhantomVar::default(),
            terrace_smoothness: PhantomVar::default(),
        }
    }
}

/// The settings of a FastNoise2 resource, in its own enum order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct FastNoise2Config {
    pub seed: i32,
    pub frequency: f32,
    /// `FastNoise2.NoiseType`, `0..=6`.
    pub noise_type: i32,
    /// `FastNoise2.FractalType`, `0..=3`.
    pub fractal_type: i32,
    pub fractal_octaves: i32,
    pub fractal_lacunarity: f32,
    pub fractal_gain: f32,
    pub fractal_ping_pong_strength: f32,
    /// `FastNoise2.CellularDistanceFunction`, `0..=4`.
    pub cellular_distance_function: i32,
    pub cellular_jitter: f32,
    /// `FastNoise2.CellularReturnType`, `0..=4`.
    pub cellular_return_type: i32,
    pub cellular_indices: [i32; 2],
    /// The remap, when enabled: input minimum and maximum, output minimum and
    /// maximum.
    pub remap: Option<[f32; 4]>,
    /// The terrace, when enabled: its multiplier and its smoothness.
    pub terrace: Option<[f32; 2]>,
}

impl FastNoise2Config {
    /// The settings the resource is created with.
    pub(crate) fn pinned_defaults() -> Self {
        Self {
            seed: 1337,
            frequency: 1.0 / 64.0,
            noise_type: 0,
            fractal_type: 0,
            fractal_octaves: 3,
            fractal_lacunarity: 2.0,
            fractal_gain: 0.5,
            fractal_ping_pong_strength: 2.0,
            cellular_distance_function: 0,
            cellular_jitter: 1.0,
            cellular_return_type: 0,
            cellular_indices: [0, 1],
            remap: None,
            terrace: None,
        }
    }

    fn to_core(self) -> Option<NoiseConfig> {
        use voxel_core::generators::fast_noise2::{
            cellular_distance_from_fastnoise2, cellular_return_from_fastnoise2,
            fractal_type_from_fastnoise2, noise_type_from_fastnoise2, Remap, Terrace,
        };
        Some(NoiseConfig {
            fast_noise2: Some(FastNoise2Source::from_resource(
                self.noise_type,
                self.cellular_distance_function,
                self.cellular_return_type,
                self.cellular_indices,
            )?),
            seed: Some(self.seed),
            frequency: Some(self.frequency),
            noise_type: noise_type_from_fastnoise2(self.noise_type),
            fractal_type: fractal_type_from_fastnoise2(self.fractal_type),
            fractal_octaves: Some(self.fractal_octaves.max(1)),
            fractal_lacunarity: Some(self.fractal_lacunarity),
            fractal_gain: Some(self.fractal_gain),
            fractal_weighted_strength: None,
            fractal_ping_pong_strength: Some(self.fractal_ping_pong_strength),
            rotation_type_3d: None,
            cellular_distance_function: cellular_distance_from_fastnoise2(
                self.cellular_distance_function,
            ),
            cellular_return_type: cellular_return_from_fastnoise2(self.cellular_return_type),
            cellular_jitter: Some(self.cellular_jitter),
            offset: [0.0; 3],
            warp: None,
            terrace: self.terrace.map(|[multiplier, smoothness]| Terrace {
                multiplier,
                smoothness,
            }),
            remap: self.remap.map(|[in_min, in_max, out_min, out_max]| Remap {
                in_min,
                in_max,
                out_min,
                out_max,
            }),
        })
    }
}

impl FastNoise2GD {
    /// The resource's settings, as the pinned properties hold them.
    pub(crate) fn config(&self) -> FastNoise2Config {
        FastNoise2Config {
            seed: self.seed_value,
            frequency: self.frequency_value,
            noise_type: self.noise_type_value,
            fractal_type: self.fractal_type_value,
            fractal_octaves: self.fractal_octaves_value,
            fractal_lacunarity: self.fractal_lacunarity_value,
            fractal_gain: self.fractal_gain_value,
            fractal_ping_pong_strength: self.fractal_ping_pong_strength_value,
            cellular_distance_function: self.cellular_distance_function_value,
            cellular_jitter: self.cellular_jitter_value,
            cellular_return_type: self.cellular_return_type_value,
            cellular_indices: [self.cellular_index0_value, self.cellular_index1_value],
            remap: self.remap_enabled_value.then_some([
                self.remap_input_min_value,
                self.remap_input_max_value,
                self.remap_output_min_value,
                self.remap_output_max_value,
            ]),
            terrace: self
                .terrace_enabled_value
                .then_some([self.terrace_multiplier_value, self.terrace_smoothness_value]),
        }
    }

    pub(crate) fn core_config(&self) -> Option<NoiseConfig> {
        if i64::from(self.noise_type_value) != Self::TYPE_ENCODED_NODE_TREE {
            return self.config().to_core();
        }
        let tree = match &self.decoded_tree {
            Ok(tree) => Arc::clone(tree),
            Err(error) => {
                godot_error!("FastNoise2: {error}");
                return None;
            }
        };
        // Encoded graphs specify their own domain scale and transforms.
        // Keep the period available to the terrain SDF height conversion.
        Some(NoiseConfig {
            fast_noise2: Some(FastNoise2Source::Encoded(tree)),
            seed: Some(self.seed_value),
            frequency: Some(self.frequency_value),
            ..Default::default()
        })
    }

    fn decode_tree(&mut self) {
        self.decoded_tree = if self.encoded_node_tree_value.len() > FastNoise2Tree::MAX_ENCODED_LEN
        {
            Err("invalid encoded tree length")
        } else {
            FastNoise2Tree::decode(&self.encoded_node_tree_value.to_string()).map(Arc::new)
        };
    }

    fn sampler(&self) -> Option<CoreNoiseSampler> {
        Some(self.core_config()?.sampler())
    }
}

#[godot_api]
impl FastNoise2GD {
    // Pinned `NoiseType` enum constants (see upstream FastNoise2.xml).
    #[constant]
    const TYPE_OPEN_SIMPLEX_2: i64 = 0;
    #[constant]
    const TYPE_SIMPLEX: i64 = 1;
    #[constant]
    const TYPE_PERLIN: i64 = 2;
    #[constant]
    const TYPE_VALUE: i64 = 3;
    #[constant]
    const TYPE_CELLULAR: i64 = 4;
    #[constant]
    const TYPE_ENCODED_NODE_TREE: i64 = 5;
    #[constant]
    const TYPE_CELLULAR_VALUE: i64 = 6;
    // Pinned `FractalType` enum constants.
    #[constant]
    const FRACTAL_NONE: i64 = 0;
    #[constant]
    const FRACTAL_FBM: i64 = 1;
    #[constant]
    const FRACTAL_RIDGED: i64 = 2;
    #[constant]
    const FRACTAL_PING_PONG: i64 = 3;
    // Pinned `CellularDistanceFunction` enum constants.
    #[constant]
    const CELLULAR_DISTANCE_EUCLIDEAN: i64 = 0;
    #[constant]
    const CELLULAR_DISTANCE_EUCLIDEAN_SQ: i64 = 1;
    #[constant]
    const CELLULAR_DISTANCE_MANHATTAN: i64 = 2;
    #[constant]
    const CELLULAR_DISTANCE_HYBRID: i64 = 3;
    #[constant]
    const CELLULAR_DISTANCE_MAX_AXIS: i64 = 4;
    // Pinned `CellularReturnType` enum constants.
    #[constant]
    const CELLULAR_RETURN_INDEX_0: i64 = 0;
    #[constant]
    const CELLULAR_RETURN_INDEX_0_ADD_1: i64 = 1;
    #[constant]
    const CELLULAR_RETURN_INDEX_0_SUB_1: i64 = 2;
    #[constant]
    const CELLULAR_RETURN_INDEX_0_MUL_1: i64 = 3;
    #[constant]
    const CELLULAR_RETURN_INDEX_0_DIV_1: i64 = 4;

    // Pinned `SIMDLevel` enum constants (see upstream FastNoise2.xml).
    #[constant]
    const SIMD_NULL: i64 = 0;
    #[constant]
    const SIMD_SCALAR: i64 = 1;
    #[constant]
    const SIMD_SSE: i64 = 2;
    #[constant]
    const SIMD_SSE2: i64 = 4;
    #[constant]
    const SIMD_SSE3: i64 = 8;
    #[constant]
    const SIMD_SSSE3: i64 = 16;
    #[constant]
    const SIMD_SSE41: i64 = 32;
    #[constant]
    const SIMD_SSE42: i64 = 64;
    #[constant]
    const SIMD_AVX: i64 = 128;
    #[constant]
    const SIMD_AVX2: i64 = 256;
    #[constant]
    const SIMD_AVX512: i64 = 512;
    #[constant]
    const SIMD_NEON: i64 = 65_536;

    /// Sample the 3D noise at world point `(x,y,z)`, with the terrace and the
    /// remap applied when the resource enables them. Deterministic for a fixed
    /// seed and frequency.
    #[func]
    fn sample_3d(&self, x: f32, y: f32, z: f32) -> f32 {
        if validate_positive_finite_float(self.frequency_value).is_err()
            || [x, y, z].iter().any(|value| !value.is_finite())
        {
            godot_error!("FastNoise2.sample_3d: frequency must be positive and all coordinates must be finite");
            return 0.0;
        }
        self.sampler().map_or(0.0, |s| s.get_noise_3d(x, y, z))
    }

    /// Sample the 2D noise at `(x, y)`: the 2D noise of the resource's
    /// settings, which is what a generator using the resource samples too (not
    /// its 3D noise at `y = 0`). Useful for heightmap-style use.
    #[func]
    fn sample_2d(&self, x: f32, y: f32) -> f32 {
        if validate_positive_finite_float(self.frequency_value).is_err()
            || [x, y].iter().any(|value| !value.is_finite())
        {
            godot_error!("FastNoise2.sample_2d: frequency must be positive and all coordinates must be finite");
            return 0.0;
        }
        self.sampler().map_or(0.0, |s| s.get_noise_2d(x, y))
    }

    /// Frequency (strictly positive finite). Updating `frequency` keeps
    /// `period` in sync.
    #[func]
    fn get_frequency(&self) -> f32 {
        self.frequency_value
    }

    #[func]
    fn set_frequency(&mut self, value: f32) {
        if validate_positive_finite_float(value).is_err() {
            godot_error!("FastNoise2.set_frequency: value must be finite and positive");
            return;
        }
        self.frequency_value = value;
        self.period_value = 1.0 / value;
    }

    // -----------------------------------------------------------------
    // Pinned FastNoise2 methods.
    // -----------------------------------------------------------------

    /// Generate a single value of 3D noise at `pos`. Matches upstream's
    /// pinned `get_noise_3d_single` signature.
    #[func]
    fn get_noise_3d_single(&self, pos: Vector3) -> f32 {
        self.sample_3d(pos.x, pos.y, pos.z)
    }

    /// Generate a single value of 2D noise at `pos`. Matches upstream's
    /// pinned `get_noise_2d_single` signature.
    #[func]
    fn get_noise_2d_single(&self, pos: Vector2) -> f32 {
        self.sample_2d(pos.x, pos.y)
    }

    /// Property setters already update the scalar sources. Recompile a
    /// selected encoded tree and report invalid input immediately.
    #[func]
    fn update_generator(&mut self) {
        if i64::from(self.noise_type_value) == Self::TYPE_ENCODED_NODE_TREE {
            self.decode_tree();
            if let Err(error) = &self.decoded_tree {
                godot_error!("FastNoise2.update_generator: {error}");
            }
        }
    }

    /// This backend implements the scalar kernels.
    #[func]
    fn get_simd_level(&self) -> i64 {
        if i64::from(self.noise_type_value) == Self::TYPE_ENCODED_NODE_TREE
            && self.decoded_tree.is_err()
        {
            Self::SIMD_NULL
        } else {
            Self::SIMD_SCALAR
        }
    }

    /// Human-readable name of a SIMD level. Matches upstream's pinned static
    /// `get_simd_level_name`.
    #[func]
    fn get_simd_level_name(level: i64) -> GString {
        match level {
            x if x == Self::SIMD_NULL => "Null",
            x if x == Self::SIMD_SCALAR => "Scalar",
            x if x == Self::SIMD_SSE => "SSE",
            x if x == Self::SIMD_SSE2 => "SSE2",
            x if x == Self::SIMD_SSE3 => "SSE3",
            x if x == Self::SIMD_SSSE3 => "SSSE3",
            x if x == Self::SIMD_SSE41 => "SSE41",
            x if x == Self::SIMD_SSE42 => "SSE42",
            x if x == Self::SIMD_AVX => "AVX",
            x if x == Self::SIMD_AVX2 => "AVX2",
            x if x == Self::SIMD_AVX512 => "AVX512",
            x if x == Self::SIMD_NEON => "NEON",
            _ => "Error",
        }
        .to_godot()
    }

    /// Sample the image with the same fixed intensity conversion as upstream.
    /// Tileable images use two circular axes in a four-dimensional domain.
    #[func]
    fn generate_image(&self, image: Gd<godot::classes::Image>, tileable: bool) {
        let mut image = image;
        let width = image.get_width();
        let height = image.get_height();
        if width <= 0 || height <= 0 || image.is_empty() {
            godot_error!(
                "FastNoise2.generate_image: image must be non-empty with positive dimensions"
            );
            return;
        }
        if image.is_compressed() {
            godot_error!("FastNoise2.generate_image: image must not be compressed");
            return;
        }
        let pixel_count = i64::from(width) * i64::from(height);
        if pixel_count > MAX_GENERATED_IMAGE_PIXELS {
            godot_error!(
                "FastNoise2.generate_image: pixel count exceeds the script workload limit"
            );
            return;
        }
        let Some(sampler) = self.sampler() else {
            return;
        };
        // A single upload replaces up to 65,536 Godot calls. Keep the
        // engine conversion for packed/half formats and existing mip chains.
        use godot::classes::image::Format;
        let format = image.get_format();
        let stride = match format {
            Format::R8 => 1,
            Format::RG8 => 2,
            Format::RGB8 => 3,
            Format::RGBA8 | Format::RF => 4,
            _ => 0,
        };
        let (w, h) = (width as u32, height as u32);
        if stride != 0 && !image.has_mipmaps() {
            // Image.set_pixel switched from truncation to rounding for
            // byte channels in Godot 4.8. Both runtimes load the same library.
            let round_bytes = godot::init::GdextBuild::since_api("4.8");
            let mut bytes = PackedByteArray::new();
            bytes.resize(pixel_count as usize * stride);
            let dst = bytes.as_mut_slice();
            let mut at = 0;
            let ok = sampler.sample_image(w, h, tileable, |gray| {
                let pixel = &mut dst[at..at + stride];
                if format == Format::RF {
                    pixel.copy_from_slice(&gray.to_ne_bytes());
                } else {
                    let scaled = gray * 255.0;
                    let channel = if round_bytes { scaled.round() } else { scaled };
                    pixel.fill(channel as u8);
                    if stride == 4 {
                        pixel[3] = 255;
                    }
                }
                at += stride;
            });
            if ok {
                image.set_data(width, height, false, format, &bytes);
                return;
            }
        } else {
            let mut index = 0;
            if sampler.sample_image(w, h, tileable, |gray| {
                image.set_pixel(
                    index % width,
                    index / width,
                    Color::from_rgba(gray, gray, gray, 1.0),
                );
                index += 1;
            }) {
                return;
            }
        }
        godot_error!("FastNoise2.generate_image: could not sample the image");
    }

    // -----------------------------------------------------------------
    // Pinned FastNoise2 properties (transactional get/set pairs).
    // -----------------------------------------------------------------

    /// Noise seed.
    #[func]
    fn get_seed(&self) -> i32 {
        self.seed_value
    }

    #[func]
    fn set_seed(&mut self, seed: i32) {
        self.seed_value = seed;
    }

    /// Noise type enum value (0..=6).
    #[func]
    fn get_noise_type(&self) -> i32 {
        self.noise_type_value
    }

    #[func]
    fn set_noise_type(&mut self, value: i32) {
        self.noise_type_value = value.clamp(0, 6);
    }

    /// Fractal type enum value (0..=3).
    #[func]
    fn get_fractal_type(&self) -> i32 {
        self.fractal_type_value
    }

    #[func]
    fn set_fractal_type(&mut self, value: i32) {
        self.fractal_type_value = value.clamp(0, 3);
    }

    /// Fractal octaves (>=1).
    #[func]
    fn get_fractal_octaves(&self) -> i32 {
        self.fractal_octaves_value
    }

    #[func]
    fn set_fractal_octaves(&mut self, value: i32) {
        if value <= 0 {
            godot_error!("FastNoise2.set_fractal_octaves: value must be positive");
            return;
        }
        self.fractal_octaves_value = value.min(32);
    }

    /// Fractal lacunarity (finite).
    #[func]
    fn get_fractal_lacunarity(&self) -> f32 {
        self.fractal_lacunarity_value
    }

    #[func]
    fn set_fractal_lacunarity(&mut self, value: f32) {
        if validate_finite_float(value).is_err() {
            godot_error!("FastNoise2.set_fractal_lacunarity: value must be finite");
            return;
        }
        self.fractal_lacunarity_value = value;
    }

    /// Fractal gain (finite).
    #[func]
    fn get_fractal_gain(&self) -> f32 {
        self.fractal_gain_value
    }

    #[func]
    fn set_fractal_gain(&mut self, value: f32) {
        if validate_finite_float(value).is_err() {
            godot_error!("FastNoise2.set_fractal_gain: value must be finite");
            return;
        }
        self.fractal_gain_value = value;
    }

    /// Fractal ping-pong strength (finite).
    #[func]
    fn get_fractal_ping_pong_strength(&self) -> f32 {
        self.fractal_ping_pong_strength_value
    }

    #[func]
    fn set_fractal_ping_pong_strength(&mut self, value: f32) {
        if validate_finite_float(value).is_err() {
            godot_error!("FastNoise2.set_fractal_ping_pong_strength: value must be finite");
            return;
        }
        self.fractal_ping_pong_strength_value = value;
    }

    /// Cellular distance function enum value (0..=4).
    #[func]
    fn get_cellular_distance_function(&self) -> i32 {
        self.cellular_distance_function_value
    }

    #[func]
    fn set_cellular_distance_function(&mut self, value: i32) {
        self.cellular_distance_function_value = value.clamp(0, 4);
    }

    /// Cellular jitter (finite).
    #[func]
    fn get_cellular_jitter(&self) -> f32 {
        self.cellular_jitter_value
    }

    #[func]
    fn set_cellular_jitter(&mut self, value: f32) {
        if validate_finite_float(value).is_err() {
            godot_error!("FastNoise2.set_cellular_jitter: value must be finite");
            return;
        }
        self.cellular_jitter_value = value.clamp(0.0, 1.0);
    }

    /// Cellular return type enum value (0..=4).
    #[func]
    fn get_cellular_return_type(&self) -> i32 {
        self.cellular_return_type_value
    }

    #[func]
    fn set_cellular_return_type(&mut self, value: i32) {
        self.cellular_return_type_value = value.clamp(0, 4);
    }

    /// N-th closest cell used in cellular distance/value calculations.
    #[func]
    fn get_cellular_index0(&self) -> i32 {
        self.cellular_index0_value
    }

    #[func]
    fn set_cellular_index0(&mut self, value: i32) {
        self.cellular_index0_value = value.clamp(0, 3);
    }

    /// Second N-th closest cell index used in some cellular calculations.
    #[func]
    fn get_cellular_index1(&self) -> i32 {
        self.cellular_index1_value
    }

    #[func]
    fn set_cellular_index1(&mut self, value: i32) {
        self.cellular_index1_value = value.clamp(0, 3);
    }

    /// Period (`1/frequency`; strictly positive finite). Updating `period`
    /// keeps `frequency` in sync.
    #[func]
    fn get_period(&self) -> f32 {
        self.period_value
    }

    #[func]
    fn set_period(&mut self, value: f32) {
        if !value.is_finite() {
            godot_error!("FastNoise2.set_period: value must be finite");
            return;
        }
        let value = value.max(0.0001);
        self.period_value = value;
        self.frequency_value = 1.0 / value;
    }

    /// Encoded FastNoise2 node tree in the pinned base64 wire format.
    #[func]
    fn get_encoded_node_tree(&self) -> GString {
        self.encoded_node_tree_value.clone()
    }

    #[func]
    fn set_encoded_node_tree(&mut self, value: GString) {
        self.encoded_node_tree_value = value;
        self.decode_tree();
    }

    /// Whether remapping of output values is enabled.
    #[func]
    fn is_remap_enabled(&self) -> bool {
        self.remap_enabled_value
    }

    #[func]
    fn set_remap_enabled(&mut self, enabled: bool) {
        self.remap_enabled_value = enabled;
    }

    /// Remap input minimum (finite).
    #[func]
    fn get_remap_input_min(&self) -> f32 {
        self.remap_input_min_value
    }

    #[func]
    fn set_remap_input_min(&mut self, value: f32) {
        if validate_finite_float(value).is_err() {
            godot_error!("FastNoise2.set_remap_input_min: value must be finite");
            return;
        }
        self.remap_input_min_value = value;
    }

    /// Remap input maximum (finite).
    #[func]
    fn get_remap_input_max(&self) -> f32 {
        self.remap_input_max_value
    }

    #[func]
    fn set_remap_input_max(&mut self, value: f32) {
        if validate_finite_float(value).is_err() {
            godot_error!("FastNoise2.set_remap_input_max: value must be finite");
            return;
        }
        self.remap_input_max_value = value;
    }

    /// Remap output minimum (finite).
    #[func]
    fn get_remap_output_min(&self) -> f32 {
        self.remap_output_min_value
    }

    #[func]
    fn set_remap_output_min(&mut self, value: f32) {
        if validate_finite_float(value).is_err() {
            godot_error!("FastNoise2.set_remap_output_min: value must be finite");
            return;
        }
        self.remap_output_min_value = value;
    }

    /// Remap output maximum (finite).
    #[func]
    fn get_remap_output_max(&self) -> f32 {
        self.remap_output_max_value
    }

    #[func]
    fn set_remap_output_max(&mut self, value: f32) {
        if validate_finite_float(value).is_err() {
            godot_error!("FastNoise2.set_remap_output_max: value must be finite");
            return;
        }
        self.remap_output_max_value = value;
    }

    /// Whether terrace (stepping) transformation is enabled.
    #[func]
    fn is_terrace_enabled(&self) -> bool {
        self.terrace_enabled_value
    }

    #[func]
    fn set_terrace_enabled(&mut self, enabled: bool) {
        self.terrace_enabled_value = enabled;
    }

    /// Terrace multiplier (finite).
    #[func]
    fn get_terrace_multiplier(&self) -> f32 {
        self.terrace_multiplier_value
    }

    #[func]
    fn set_terrace_multiplier(&mut self, value: f32) {
        if validate_finite_float(value).is_err() {
            godot_error!("FastNoise2.set_terrace_multiplier: value must be finite");
            return;
        }
        self.terrace_multiplier_value = value.max(0.0);
    }

    /// Terrace smoothness (finite).
    #[func]
    fn get_terrace_smoothness(&self) -> f32 {
        self.terrace_smoothness_value
    }

    #[func]
    fn set_terrace_smoothness(&mut self, value: f32) {
        if validate_finite_float(value).is_err() {
            godot_error!("FastNoise2.set_terrace_smoothness: value must be finite");
            return;
        }
        self.terrace_smoothness_value = value.max(0.0);
    }
}

/// Spot noise resource — very specialized cellular noise for generating
/// "spots" in a grid (typical use case: ores in terrain), mirroring upstream
/// `ZN_SpotNoise` / `math/spot_noise.h`. Space is divided into cells; each
/// cell owns one spot at a hash-jittered position, `get_noise_2d/3d` return
/// 1.0 inside a spot and 0.0 outside, and `get_spot_positions_in_area_2d/3d`
/// enumerate the same spot centers. Only the query point's *containing* cell
/// is checked (no neighbor lookup): upstream accepts that high jitter clips
/// spots at cell borders — a documented limitation of this noise.
///
/// The pinned GDScript-facing properties (`cell_size`, `jitter`, `seed`,
/// `spot_radius`) mirror upstream `ZN_SpotNoise` (5828cbeb). They are stored
/// faithfully so GDScript reads round-trip and used by the engine-free
/// spot-grid helpers in this module, which reproduce upstream's integer hash
/// exactly (see [`spot_hash_2d`]). The legacy `count_spots`/`density`/`radius`
/// API predates the port and keeps its original noise-threshold semantics.
#[derive(GodotClass)]
#[class(base = Resource, tool, rename = ZN_SpotNoise)]
pub struct SpotNoiseGD {
    base: Base<Resource>,
    /// Density threshold (backing field; unit float in [0,1]).
    density_value: f32,
    /// Spot radius (backing field; strictly positive finite).
    radius_value: f32,
    /// Deterministic seed (backing field for the pinned `seed` property).
    seed_value: i32,
    /// Pinned `cell_size` (backing field; strictly positive finite). Upstream
    /// default 32.0.
    cell_size_value: f32,
    /// Pinned `jitter` (backing field; unit float in [0,1]). Upstream default
    /// 0.9.
    jitter_value: f32,
    /// Pinned `spot_radius` (backing field; strictly positive finite). Upstream
    /// default 3.0.
    spot_radius_value: f32,
    /// The pinned GDScript-facing `seed` property.
    #[export]
    #[var(get = get_seed, set = set_seed)]
    seed: PhantomVar<i32>,
    /// The pinned GDScript-facing `spot_radius` property.
    #[export]
    #[var(get = get_spot_radius, set = set_spot_radius)]
    spot_radius: PhantomVar<f32>,
    /// The pinned GDScript-facing `cell_size` property.
    #[export]
    #[var(get = get_cell_size, set = set_cell_size)]
    cell_size: PhantomVar<f32>,
    /// The pinned GDScript-facing `jitter` property.
    #[export]
    #[var(hint = RANGE, hint_string = "0.0,1.0,0.01", get = get_jitter, set = set_jitter)]
    jitter: PhantomVar<f32>,
    #[export]
    #[var(get = get_density, set = set_density)]
    density: PhantomVar<f32>,
    #[export]
    #[var(get = get_radius, set = set_radius)]
    radius: PhantomVar<f32>,
}
#[godot_api]
impl IResource for SpotNoiseGD {
    fn init(base: Base<Resource>) -> Self {
        // Upstream defaults: seed=1337, cell_size=32.0, jitter=0.9,
        // spot_radius=3.0. The legacy density/radius pair keeps its original
        // defaults (used by the existing `count_spots` delegate).
        Self {
            base,
            density_value: 0.5,
            radius_value: 2.0,
            seed_value: 1337,
            cell_size_value: 32.0,
            jitter_value: 0.9,
            spot_radius_value: 3.0,
            seed: PhantomVar::default(),
            cell_size: PhantomVar::default(),
            jitter: PhantomVar::default(),
            spot_radius: PhantomVar::default(),
            density: PhantomVar::default(),
            radius: PhantomVar::default(),
        }
    }
}

#[godot_api]
impl SpotNoiseGD {
    /// Count the spots that would be placed over a `grid_size`×`grid_size`
    /// area. Each cell is accepted if its 3D noise sample (scaled by `radius`)
    /// is below the density threshold. Deterministic for a fixed seed.
    #[func]
    fn count_spots(&self, grid_size: i32) -> i32 {
        let Ok(expected_work) = validate_spot_grid_work(grid_size) else {
            godot_error!("ZN_SpotNoise.count_spots: grid exceeds the script workload limit");
            return -1;
        };
        if validate_unit_float(self.density_value).is_err()
            || validate_spot_coordinate_work(grid_size, self.radius_value).is_err()
        {
            godot_error!(
                "ZN_SpotNoise.count_spots: density, radius, or scaled coordinates are invalid"
            );
            return -1;
        }
        let mut gen = voxel_core::generators::simple::Noise::default();
        // The borrow of the noise ends before the generator is sampled again.
        {
            let mut noise = gen.noise_mut();
            noise.set_seed(Some(self.seed_value));
            noise.set_frequency(Some(1.0 / self.radius_value.max(0.0001)));
        }
        let mut count = 0u64;
        let scale = self.radius_value;
        for y in 0..grid_size {
            for x in 0..grid_size {
                let v = gen.sample_noise_3d(x as f32 * scale, 0.0, y as f32 * scale);
                // Normalize noise [-1,1] → [0,1], accept if below density.
                let n = (v + 1.0) * 0.5;
                if n < self.density_value {
                    let Some(next_count) = count.checked_add(1) else {
                        godot_error!("ZN_SpotNoise.count_spots: result count overflowed");
                        return -1;
                    };
                    count = next_count;
                }
            }
        }
        debug_assert!(count <= expected_work);
        i32::try_from(count).unwrap_or_else(|_| {
            godot_error!("ZN_SpotNoise.count_spots: result does not fit i32");
            -1
        })
    }

    /// Density threshold in [0,1] (finite unit float).
    #[func]
    fn get_density(&self) -> f32 {
        self.density_value
    }

    #[func]
    fn set_density(&mut self, value: f32) {
        if validate_unit_float(value).is_err() {
            godot_error!("ZN_SpotNoise.set_density: value must be finite and between zero and one");
            return;
        }
        self.density_value = value;
    }

    /// Spot radius (strictly positive finite).
    #[func]
    fn get_radius(&self) -> f32 {
        self.radius_value
    }

    #[func]
    fn set_radius(&mut self, value: f32) {
        if validate_positive_finite_float(value).is_err() {
            godot_error!("ZN_SpotNoise.set_radius: value must be finite and positive");
            return;
        }
        self.radius_value = value;
    }

    // -----------------------------------------------------------------
    // Pinned ZN_SpotNoise methods (upstream 5828cbeb: ZN_SpotNoise.xml).
    // -----------------------------------------------------------------

    /// Get the raw 2D spot-noise value at `(x, y)`. Returns 1.0 when the point
    /// is inside a spot, 0.0 otherwise. Matches upstream's pinned `get_noise_2d`.
    #[func]
    fn get_noise_2d(&self, x: f32, y: f32) -> f32 {
        self.spot_noise_2d(x, y)
    }

    /// Get the raw 2D spot-noise value at `pos`. Matches upstream's pinned
    /// `get_noise_2dv`.
    #[func]
    fn get_noise_2dv(&self, pos: Vector2) -> f32 {
        self.spot_noise_2d(pos.x, pos.y)
    }

    /// Get the raw 3D spot-noise value at `(x, y, z)`. Matches upstream's pinned
    /// `get_noise_3d`.
    #[func]
    fn get_noise_3d(&self, x: f32, y: f32, z: f32) -> f32 {
        self.spot_noise_3d(x, y, z)
    }

    /// Get the raw 3D spot-noise value at `pos`. Matches upstream's pinned
    /// `get_noise_3dv`.
    #[func]
    fn get_noise_3dv(&self, pos: Vector3) -> f32 {
        self.spot_noise_3d(pos.x, pos.y, pos.z)
    }

    /// Get the center positions of spots contained in `rect` (2D). Matches
    /// upstream's pinned `get_spot_positions_in_area_2d`: every grid cell
    /// owns exactly one spot whose (jittered) center is reported when it lies
    /// inside the rect. The visited-cell workload is bounded like
    /// `count_spots`; an over-large rect logs an error and returns an empty
    /// array.
    #[func]
    fn get_spot_positions_in_area_2d(&self, rect: Rect2) -> PackedVector2Array {
        let Ok(cfg) = self.spot_grid_config() else {
            godot_error!("ZN_SpotNoise.get_spot_positions_in_area_2d: cell_size and spot_radius must be finite and positive, jitter in [0,1]");
            return PackedVector2Array::new();
        };
        let bounds = (rect.position.x, rect.position.y, rect.end().x, rect.end().y);
        match spot_centers_in_rect(cfg, bounds) {
            Ok(centers) => {
                let positions: Vec<Vector2> = centers
                    .into_iter()
                    .map(|(x, y)| Vector2::new(x, y))
                    .collect();
                PackedVector2Array::from(positions.as_slice())
            }
            Err(message) => {
                godot_error!("ZN_SpotNoise.get_spot_positions_in_area_2d: {message}");
                PackedVector2Array::new()
            }
        }
    }

    /// Get the center positions of spots contained in `aabb` (3D). Matches
    /// upstream's pinned `get_spot_positions_in_area_3d` under upstream's
    /// true-3D spot grid (`get_noise_3d` floors on all three axes): every 3D
    /// cell overlapping the aabb owns exactly one spot whose jittered center
    /// is reported when it lies inside the aabb. Workload-bounded like the 2D
    /// variant.
    #[func]
    fn get_spot_positions_in_area_3d(&self, aabb: Aabb) -> PackedVector3Array {
        let Ok(cfg) = self.spot_grid_config() else {
            godot_error!("ZN_SpotNoise.get_spot_positions_in_area_3d: cell_size and spot_radius must be finite and positive, jitter in [0,1]");
            return PackedVector3Array::new();
        };
        let bounds = (
            aabb.position.x,
            aabb.position.y,
            aabb.position.z,
            aabb.end().x,
            aabb.end().y,
            aabb.end().z,
        );
        match spot_centers_in_aabb(cfg, bounds) {
            Ok(centers) => {
                let positions: Vec<Vector3> = centers
                    .into_iter()
                    .map(|(x, y, z)| Vector3::new(x, y, z))
                    .collect();
                PackedVector3Array::from(positions.as_slice())
            }
            Err(message) => {
                godot_error!("ZN_SpotNoise.get_spot_positions_in_area_3d: {message}");
                PackedVector3Array::new()
            }
        }
    }

    // -----------------------------------------------------------------
    // Pinned ZN_SpotNoise properties (transactional get/set pairs).
    // -----------------------------------------------------------------

    /// Noise seed (upstream default 1337).
    #[func]
    fn get_seed(&self) -> i32 {
        self.seed_value
    }

    #[func]
    fn set_seed(&mut self, seed: i32) {
        self.seed_value = seed;
    }

    /// Cell size of the spot grid (strictly positive finite; default 32.0).
    #[func]
    fn get_cell_size(&self) -> f32 {
        self.cell_size_value
    }

    #[func]
    fn set_cell_size(&mut self, value: f32) {
        if validate_positive_finite_float(value).is_err() {
            godot_error!("ZN_SpotNoise.set_cell_size: value must be finite and positive");
            return;
        }
        self.cell_size_value = value;
    }

    /// Jitter applied to spot centers within their cell (unit float in [0,1];
    /// default 0.9).
    #[func]
    fn get_jitter(&self) -> f32 {
        self.jitter_value
    }

    #[func]
    fn set_jitter(&mut self, value: f32) {
        if validate_unit_float(value).is_err() {
            godot_error!("ZN_SpotNoise.set_jitter: value must be finite and between zero and one");
            return;
        }
        self.jitter_value = value;
    }

    /// Radius of each spot (strictly positive finite; default 3.0).
    #[func]
    fn get_spot_radius(&self) -> f32 {
        self.spot_radius_value
    }

    #[func]
    fn set_spot_radius(&mut self, value: f32) {
        if validate_positive_finite_float(value).is_err() {
            godot_error!("ZN_SpotNoise.set_spot_radius: value must be finite and positive");
            return;
        }
        self.spot_radius_value = value;
    }
}

impl SpotNoiseGD {
    /// Validated engine-free snapshot of the pinned spot-grid configuration.
    /// `Ok` iff `cell_size`/`spot_radius` are finite and positive and `jitter`
    /// is a unit float.
    fn spot_grid_config(&self) -> Result<SpotGridConfig, &'static str> {
        SpotGridConfig::new(
            self.cell_size_value,
            self.jitter_value,
            self.spot_radius_value,
            self.seed_value,
        )
    }

    /// Evaluate the 2D spot field at `(x, y)` (upstream `spot_noise_2d`):
    /// 1.0 when the point lies inside its own cell's spot, 0.0 otherwise.
    fn spot_noise_2d(&self, x: f32, y: f32) -> f32 {
        match self.spot_grid_config() {
            Ok(cfg) if x.is_finite() && y.is_finite() => spot_grid_noise_2d(cfg, x, y),
            _ => {
                godot_error!("ZN_SpotNoise: cell_size/spot_radius must be finite and positive");
                0.0
            }
        }
    }

    /// Evaluate the 3D spot field at `(x, y, z)` (upstream `spot_noise_3d`):
    /// true 3D cells — floor on all three axes, a 3-component cell hash and a
    /// 3D squared-distance test against `spot_radius`.
    fn spot_noise_3d(&self, x: f32, y: f32, z: f32) -> f32 {
        match self.spot_grid_config() {
            Ok(cfg) if [x, y, z].iter().all(|value| value.is_finite()) => {
                spot_grid_noise_3d(cfg, x, y, z)
            }
            _ => {
                godot_error!("ZN_SpotNoise: cell_size/spot_radius must be finite and positive");
                0.0
            }
        }
    }
}

/// A 2D noise pattern resource. `sample_2d` returns the raw noise value at a
/// `(x, z)` point scaled by the resource's `scale`, delegating to the
/// voxel-core noise sampler.
#[derive(GodotClass)]
#[class(base = Resource, tool, rename = NoisePattern2D)]
pub struct NoisePattern2DGD {
    base: Base<Resource>,
    /// Scale (backing field; strictly positive finite).
    scale_value: f32,
    /// Deterministic seed.
    #[export]
    seed: i32,
    #[export]
    #[var(get = get_scale, set = set_scale)]
    scale: PhantomVar<f32>,
}
#[godot_api]
impl IResource for NoisePattern2DGD {
    fn init(base: Base<Resource>) -> Self {
        Self {
            base,
            scale_value: 1.0,
            seed: 0,
            scale: PhantomVar::default(),
        }
    }
}

#[godot_api]
impl NoisePattern2DGD {
    /// Sample the 2D noise pattern at `(x, z)`, scaled by `scale`.
    #[func]
    fn sample_2d(&self, x: f32, z: f32) -> f32 {
        if validate_positive_finite_float(self.scale_value).is_err()
            || [x, z].iter().any(|value| !value.is_finite())
        {
            godot_error!(
                "NoisePattern2D.sample_2d: scale must be positive and coordinates must be finite"
            );
            return 0.0;
        }
        let mut gen = voxel_core::generators::simple::Noise::default();
        // The borrow of the noise ends before the generator is sampled.
        {
            let mut noise = gen.noise_mut();
            noise.set_seed(Some(self.seed));
            noise.set_frequency(Some(1.0 / self.scale_value.max(0.0001)));
        }
        gen.sample_noise_3d(x, 0.0, z)
    }

    /// Scale (strictly positive finite).
    #[func]
    fn get_scale(&self) -> f32 {
        self.scale_value
    }

    #[func]
    fn set_scale(&mut self, value: f32) {
        if validate_positive_finite_float(value).is_err() {
            godot_error!("NoisePattern2D.set_scale: value must be finite and positive");
            return;
        }
        self.scale_value = value;
    }
}

/// A baked curve resource. Wraps [`voxel_core::generators::simple::Curve`] —
/// `sample` returns the linearly-interpolated value at parameter `t ∈ [0,1]`,
/// and `set_identity` rebuilds an identity curve with `count` points.
#[derive(GodotClass)]
#[class(base = Resource, tool, rename = ZN_Curve)]
pub struct CurveGD {
    base: Base<Resource>,
    /// Number of baked sample points. Plain field exposed via
    /// `get/set_point_count` #[func]s.
    point_count: i32,
    /// The real baked curve.
    curve: voxel_core::generators::simple::Curve,
}
impl CurveGD {
    /// A copy of the baked curve for a core generator.
    pub fn core_curve(&self) -> voxel_core::generators::simple::Curve {
        self.curve.clone()
    }
}

#[godot_api]
impl IResource for CurveGD {
    fn init(base: Base<Resource>) -> Self {
        Self {
            base,
            point_count: 2,
            curve: voxel_core::generators::simple::Curve::identity(2),
        }
    }
}

#[godot_api]
impl CurveGD {
    /// Sample the curve at `t ∈ [0,1]` (clamped). For an identity curve,
    /// `sample(t) == t`.
    #[func]
    fn sample(&self, t: f32) -> f32 {
        if validate_finite_float(t).is_err() {
            godot_error!("ZN_Curve.sample: parameter must be finite");
            return 0.0;
        }
        self.curve.sample(t)
    }

    /// Rebuild an identity curve (`sample(t) == t`) with `count` points.
    /// `count` is clamped to at least 2.
    #[func]
    fn set_identity(&mut self, count: i32) {
        let Ok((point_count, curve)) = prepare_identity_curve(count) else {
            godot_error!("ZN_Curve.set_identity: point count exceeds the script allocation limit");
            return;
        };
        self.point_count = point_count;
        self.curve = curve;
    }

    /// Number of baked points.
    #[func]
    fn get_point_count(&self) -> i32 {
        self.point_count
    }

    /// Build a curve from explicit `[0,1]`-spaced values. The array length
    /// becomes the point count (clamped to ≥ 2). The first and last values
    /// map to t=0 and t=1.
    #[func]
    fn set_points(&mut self, values: PackedFloat32Array) {
        let Ok(point_count) = validate_curve_points(values.as_slice()) else {
            godot_error!(
                "ZN_Curve.set_points: points must be finite and within the script allocation limit"
            );
            return;
        };
        let v = values.to_vec();
        self.point_count = i32::try_from(point_count).unwrap_or(i32::MAX);
        self.curve = voxel_core::generators::simple::Curve::from_points(v);
    }
}

#[cfg(test)]
mod input_validation_tests {
    use super::*;

    #[test]
    fn curve_identity_workload_is_bounded_before_allocation() {
        assert_eq!(validate_curve_point_count(2), Ok(2));
        assert_eq!(
            validate_curve_point_count(MAX_CURVE_POINTS as i32),
            Ok(MAX_CURVE_POINTS)
        );
        assert!(validate_curve_point_count(MAX_CURVE_POINTS as i32 + 1).is_err());
        assert!(validate_curve_point_count(i32::MAX).is_err());
    }

    #[test]
    fn rejected_curve_identity_preserves_the_complete_previous_state() {
        let mut point_count = 4;
        let mut curve = voxel_core::generators::simple::Curve::identity(4);
        let before = [curve.sample(0.0), curve.sample(0.25), curve.sample(1.0)];

        if let Ok((next_count, next_curve)) = prepare_identity_curve(i32::MAX) {
            point_count = next_count;
            curve = next_curve;
        }

        assert_eq!(point_count, 4);
        assert_eq!(
            [curve.sample(0.0), curve.sample(0.25), curve.sample(1.0)],
            before
        );
    }

    #[test]
    fn explicit_curve_points_reject_nonfinite_values_and_oversized_tables() {
        assert!(validate_curve_points(&[0.0, 1.0]).is_ok());
        assert!(validate_curve_points(&[0.0, f32::NAN]).is_err());
        assert!(validate_curve_points(&[f32::NEG_INFINITY, 1.0]).is_err());
        assert!(validate_curve_point_count(MAX_CURVE_POINTS as i32 + 1).is_err());
    }

    #[test]
    fn spot_grid_work_is_nonnegative_checked_and_bounded() {
        assert_eq!(validate_spot_grid_work(0), Ok(0));
        assert_eq!(validate_spot_grid_work(256), Ok(65_536));
        assert!(validate_spot_grid_work(-1).is_err());
        assert!(validate_spot_grid_work(257).is_err());
        assert!(validate_spot_grid_work(i32::MAX).is_err());
        assert!(checked_square_work(u64::MAX).is_err());
    }

    #[test]
    fn spot_grid_compound_coordinates_must_stay_finite() {
        assert!(validate_spot_coordinate_work(256, 2.0).is_ok());
        assert!(validate_spot_coordinate_work(256, f32::MAX).is_err());
        assert!(validate_spot_coordinate_work(1, f32::MAX).is_ok());
    }

    #[test]
    fn noise_float_validation_rejects_nonfinite_and_nonpositive_scales() {
        for invalid in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert!(validate_finite_float(invalid).is_err());
            assert!(validate_positive_finite_float(invalid).is_err());
        }
        assert!(validate_positive_finite_float(0.0).is_err());
        assert!(validate_positive_finite_float(-0.01).is_err());
        assert_eq!(
            validate_positive_finite_float(f32::MIN_POSITIVE),
            Ok(f32::MIN_POSITIVE)
        );
        assert_eq!(validate_positive_finite_float(0.01), Ok(0.01));
    }

    #[test]
    fn rejected_noise_float_assignment_preserves_previous_state() {
        let mut frequency = 0.01;
        if let Ok(next) = validate_positive_finite_float(f32::NAN) {
            frequency = next;
        }
        assert_eq!(frequency, 0.01);

        let mut density = 0.5;
        if let Ok(next) = validate_unit_float(1.5) {
            density = next;
        }
        assert_eq!(density, 0.5);
    }

    // Setter-transaction tests. `Gd<T>` cannot be constructed in pure unit
    // tests (it requires a live Godot engine; `Gd::from_init_fn` panics with
    // "Godot binding accessed before initialization"). Each `#[func] set_*`
    // body applies the exact transaction under test — validate first, assign
    // only on success, log `godot_error!` and leave all state untouched on
    // reject — so we exercise that transaction directly against a backing
    // field, mirroring `rejected_noise_float_assignment_preserves_previous_state`.

    #[test]
    fn fast_noise_lite_frequency_setter_rejects_nonpositive_and_preserves_state() {
        let mut frequency_value = 0.01;
        if validate_positive_finite_float(0.02).is_ok() {
            frequency_value = 0.02;
        }
        assert_eq!(frequency_value, 0.02);
        for invalid in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            if validate_positive_finite_float(invalid).is_ok() {
                frequency_value = invalid;
            }
        }
        assert_eq!(frequency_value, 0.02);
    }

    #[test]
    fn spot_noise_density_setter_rejects_out_of_unit_and_preserves_state() {
        let mut density_value = 0.5;
        // Valid unit-float assignments accepted at the boundaries.
        if validate_unit_float(0.0).is_ok() {
            density_value = 0.0;
        }
        assert_eq!(density_value, 0.0);
        if validate_unit_float(1.0).is_ok() {
            density_value = 1.0;
        }
        assert_eq!(density_value, 1.0);
        // Out-of-range and non-finite rejected; previous state preserved.
        for invalid in [-0.01, 1.5, f32::NAN, f32::INFINITY] {
            if validate_unit_float(invalid).is_ok() {
                density_value = invalid;
            }
        }
        assert_eq!(density_value, 1.0);
    }

    #[test]
    fn spot_noise_radius_setter_rejects_nonpositive_and_preserves_state() {
        let mut radius_value = 2.0;
        if validate_positive_finite_float(4.0).is_ok() {
            radius_value = 4.0;
        }
        assert_eq!(radius_value, 4.0);
        for invalid in [0.0, -2.0, f32::NAN, f32::NEG_INFINITY] {
            if validate_positive_finite_float(invalid).is_ok() {
                radius_value = invalid;
            }
        }
        assert_eq!(radius_value, 4.0);
    }

    #[test]
    fn noise_pattern_scale_setter_rejects_nonpositive_and_preserves_state() {
        let mut scale_value = 1.0;
        if validate_positive_finite_float(3.0).is_ok() {
            scale_value = 3.0;
        }
        assert_eq!(scale_value, 3.0);
        for invalid in [0.0, -3.0, f32::NAN, f32::INFINITY] {
            if validate_positive_finite_float(invalid).is_ok() {
                scale_value = invalid;
            }
        }
        assert_eq!(scale_value, 3.0);
    }
}

/// Behavioral tests for the noise resources. GD-backed structs cannot be
/// constructed without a live Godot engine, so these exercise the extracted
/// engine-free helpers that the `#[func]` methods delegate to (mirroring
/// `input_validation_tests`).
#[cfg(test)]
mod noise_behavioral_tests {
    use super::*;
    use voxel_core::generators::spot_noise::{
        spot_center_2d, spot_center_3d, spot_hash_2d, spot_hash_3d, spot_hash_to_vec2,
        spot_hash_to_vec3, spot_position_norm_2d, spot_position_norm_3d, SPOT_HASH_MULTIPLIER,
        SPOT_PRIME_X, SPOT_PRIME_Y, SPOT_PRIME_Z,
    };

    // === ZN_SpotNoise: spot-grid enumeration (upstream model) ===

    #[test]
    fn spot_noise_area_2d_returns_expected_centers() {
        // Every covered cell owns exactly one spot whose center is the
        // upstream formula (`lerp(0.5, hash_to_vec2(hash2(cell, seed)),
        // jitter) * cell_size`), always inside its own cell.
        let cfg = SpotGridConfig::new(8.0, 0.9, 4.0, 1337).expect("valid config");
        let rect = (0.0, 0.0, 32.0, 32.0);
        let centers = spot_centers_in_rect(cfg, rect).expect("bounded workload");
        // The rect's cell range is exactly floor(min/cs)..=floor(max/cs)
        // (5×5 here); cells whose center falls outside the rect contribute
        // nothing, so the enumeration equals the per-cell oracle over that
        // range.
        let mut expected = Vec::new();
        for cell_y in 0..=4i32 {
            for cell_x in 0..=4i32 {
                let (x, y) = spot_center_2d(cfg, cell_x, cell_y);
                if x >= rect.0 && x < rect.2 && y >= rect.1 && y < rect.3 {
                    expected.push((x, y));
                }
            }
        }
        assert_eq!(centers.len(), expected.len());
        let mut sorted = centers.clone();
        sorted.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        expected.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        assert_eq!(sorted, expected, "one exact center per covered cell");
        for &(x, y) in &centers {
            // The center stays inside its own cell (upstream's jitter bound).
            let cell_x = (x / cfg.cell_size).floor() as i32;
            let cell_y = (y / cfg.cell_size).floor() as i32;
            assert_eq!(spot_center_2d(cfg, cell_x, cell_y), (x, y));
            // The center is inside its own spot: noise is 1 there.
            assert_eq!(spot_grid_noise_2d(cfg, x, y), 1.0);
        }
        // jitter = 0 pins every spot exactly to its cell center: a clean
        // 4×4 block of cells under [0, 32] reports 16 exact centers.
        let centered = SpotGridConfig::new(8.0, 0.0, 4.0, 1337).expect("valid config");
        let exact = spot_centers_in_rect(centered, rect).expect("bounded workload");
        assert_eq!(exact.len(), 16);
        for (cell_y, row) in exact.chunks(4).enumerate() {
            for (cell_x, &(x, y)) in row.iter().enumerate() {
                assert_eq!(
                    (x, y),
                    ((cell_x as f32 + 0.5) * 8.0, (cell_y as f32 + 0.5) * 8.0)
                );
            }
        }
    }

    #[test]
    fn spot_noise_area_end_edge_is_exclusive_like_upstream_has_point() {
        // Upstream filters area results with Rect2/AABB `has_point`, which is
        // end-exclusive: a center exactly on the end edge is NOT inside, so
        // adjacent rects tiling an area report each boundary spot exactly
        // once. With jitter 0 the center of cell 0 at cell_size 8 is exactly
        // (4.0, 4.0) — on the end edge of [0, 4) × [0, 4).
        let cfg = SpotGridConfig::new(8.0, 0.0, 4.0, 1337).expect("valid config");
        let centers = spot_centers_in_rect(cfg, (0.0, 0.0, 4.0, 4.0)).expect("bounded workload");
        assert!(
            centers.is_empty(),
            "end-edge centers must be excluded (upstream has_point), got {centers:?}"
        );
        // A rect extended past the edge includes it exactly once.
        let centers = spot_centers_in_rect(cfg, (0.0, 0.0, 4.5, 4.5)).expect("bounded workload");
        assert_eq!(centers, vec![(4.0, 4.0)]);
    }

    #[test]
    fn spot_noise_area_workload_is_bounded() {
        let cfg = SpotGridConfig::new(1.0, 0.5, 0.5, 1).expect("valid config");
        // ~1000×1000 cells far exceeds the 65 536-cell budget.
        assert!(spot_centers_in_rect(cfg, (0.0, 0.0, 1000.0, 1000.0)).is_err());
        // Huge aabb rejected through the X*Y*Z cell budget (true 3D cells).
        assert!(spot_centers_in_aabb(cfg, (0.0, 0.0, 0.0, 1000.0, 10.0, 1000.0)).is_err());
        // A tall-but-thin aabb still exceeds the budget through its Y cells.
        assert!(spot_centers_in_aabb(cfg, (0.0, 0.0, 0.0, 4.0, 1_000_000.0, 4.0)).is_err());
        // A small aabb fits the budget and yields at most one center per 3D
        // cell (a [0, 4]³ box at cell size 1 spans a 5×5×5 cell block).
        let small = spot_centers_in_aabb(cfg, (0.0, 0.0, 0.0, 4.0, 4.0, 4.0))
            .expect("125-cell aabb is within budget");
        assert!(!small.is_empty());
        assert!(small.len() <= 125, "one center per 3D cell at most");
        // Inverted (empty) areas return no centers without erroring.
        assert!(spot_centers_in_rect(cfg, (10.0, 10.0, -10.0, -10.0))
            .expect("inverted rect is empty, not an error")
            .is_empty());
        assert!(spot_centers_in_aabb(cfg, (0.0, 5.0, 0.0, 10.0, -5.0, 10.0))
            .expect("inverted aabb is empty, not an error")
            .is_empty());
        // Non-finite bounds are rejected.
        assert!(spot_centers_in_rect(cfg, (f32::NAN, 0.0, 1.0, 1.0)).is_err());
        assert!(spot_centers_in_aabb(cfg, (0.0, 0.0, 0.0, f32::INFINITY, 1.0, 1.0)).is_err());
    }

    #[test]
    fn spot_noise_get_noise_agrees_with_area_membership() {
        // Containing-cell semantics (upstream spot_noise_2d): noise(p) == 1
        // ⟺ p's own cell's spot center is within spot_radius of p. The
        // enumeration reports exactly one center per cell, so both views of
        // the field agree.
        let cfg = SpotGridConfig::new(8.0, 0.9, 4.0, 1337).expect("valid config");
        let rect = (0.0, 0.0, 64.0, 64.0);
        let centers = spot_centers_in_rect(cfg, rect).expect("bounded workload");
        assert!(!centers.is_empty());

        let radius_squared = cfg.spot_radius * cfg.spot_radius;
        let mut sampled = 0usize;
        let mut inside = 0usize;
        let mut y = rect.1;
        while y < rect.3 {
            let mut x = rect.0;
            while x < rect.2 {
                sampled += 1;
                let cell_x = (x / cfg.cell_size).floor() as i32;
                let cell_y = (y / cfg.cell_size).floor() as i32;
                let center = spot_center_2d(cfg, cell_x, cell_y);
                let ds = (x - center.0) * (x - center.0) + (y - center.1) * (y - center.1);
                if spot_grid_noise_2d(cfg, x, y) == 1.0 {
                    inside += 1;
                    assert!(
                        ds < radius_squared,
                        "noise=1 but the own-cell center is beyond the radius at ({x},{y})"
                    );
                    assert!(
                        centers.contains(&center),
                        "the deciding own-cell center is not enumerated at ({x},{y})"
                    );
                } else {
                    assert!(
                        ds >= radius_squared,
                        "noise=0 but the own-cell center is within the radius at ({x},{y})"
                    );
                }
                x += 1.0;
            }
            y += 1.0;
        }
        assert!(sampled > 100, "expected a meaningful sample count");
        assert!(inside > 0, "expected at least one spot interior point");

        // Determinism: identical config → identical enumeration; a different
        // seed must move the spots.
        let centers_again = spot_centers_in_rect(cfg, rect).expect("bounded workload");
        assert_eq!(centers, centers_again);
        let other_seed = SpotGridConfig::new(8.0, 0.9, 4.0, 1338).expect("valid config");
        let centers_other = spot_centers_in_rect(other_seed, rect).expect("bounded workload");
        assert_ne!(
            centers, centers_other,
            "a different seed must move the spots"
        );

        // 3D: true 3D cells. Every enumerated center is the center of its own
        // 3D cell, the noise is 1 exactly there, and each sample point's
        // noise is decided by its own cell's center.
        let aabb = (0.0, 0.0, 0.0, 64.0, 64.0, 64.0);
        let positions = spot_centers_in_aabb(cfg, aabb).expect("bounded workload");
        assert!(!positions.is_empty());
        for &(x, y, z) in &positions {
            assert!(x >= aabb.0 && x <= aabb.3, "x inside aabb");
            assert!(y >= aabb.1 && y <= aabb.4, "y inside aabb");
            assert!(z >= aabb.2 && z <= aabb.5, "z inside aabb");
            let cell_x = (x / cfg.cell_size).floor() as i32;
            let cell_y = (y / cfg.cell_size).floor() as i32;
            let cell_z = (z / cfg.cell_size).floor() as i32;
            assert_eq!(spot_center_3d(cfg, cell_x, cell_y, cell_z), (x, y, z));
            assert_eq!(spot_grid_noise_3d(cfg, x, y, z), 1.0);
        }
        for &(x, y, z) in &[
            (3.5, 12.25, 40.0),
            (60.0, 0.5, 7.75),
            (33.3, 33.3, 33.3),
            (8.0, 8.0, 8.0),
        ] {
            let cell_x = (x / cfg.cell_size).floor() as i32;
            let cell_y = (y / cfg.cell_size).floor() as i32;
            let cell_z = (z / cfg.cell_size).floor() as i32;
            let (cx, cy, cz) = spot_center_3d(cfg, cell_x, cell_y, cell_z);
            let ds = (x - cx) * (x - cx) + (y - cy) * (y - cy) + (z - cz) * (z - cz);
            let expected = if ds < cfg.spot_radius * cfg.spot_radius {
                1.0
            } else {
                0.0
            };
            assert_eq!(spot_grid_noise_3d(cfg, x, y, z), expected);
        }

        // The 3D field responds to Y (no more Y-ignoring columns): with
        // jitter 0 every spot sits exactly at its cell center, so a column
        // through the XZ cell centers alternates inside/outside across Y
        // cell boundaries.
        let centered = SpotGridConfig::new(8.0, 0.0, 1.5, 1337).expect("valid config");
        let mut saw_inside = false;
        let mut saw_outside = false;
        let mut y = 0.0f32;
        while y < 64.0 {
            let value = spot_grid_noise_3d(centered, 4.0, y, 4.0);
            if value == 1.0 {
                saw_inside = true;
            } else {
                saw_outside = true;
            }
            y += 1.0;
        }
        assert!(
            saw_inside && saw_outside,
            "the 3D field must vary along Y within one (x, z) column"
        );
    }

    #[test]
    fn spot_noise_hash_mirrors_upstream_constants() {
        // The exact upstream hash construction (spot_noise.h): wrapping
        // 32-bit arithmetic over the pinned PRIME constants.
        assert_eq!(SPOT_PRIME_X, 501_125_321);
        assert_eq!(SPOT_PRIME_Y, 1_136_930_381);
        assert_eq!(SPOT_PRIME_Z, 1_720_413_743);
        assert_eq!(SPOT_HASH_MULTIPLIER, 0x27d4eb2d);
        // A seed-only hash (cell 0,0) is exactly the multiplier: with
        // seed=1 the pre-multiply hash is 1, and 1 * 0x27d4eb2d = itself.
        assert_eq!(spot_hash_2d(0, 0, 1), 0x27d4eb2d);
        // The lane decoders produce values in [0, 1] with upstream's
        // resolutions (2^16 and 2^10 locations per axis).
        for cell in -3..=3i32 {
            let h = spot_hash_2d(cell, cell * 2, 42);
            let (a, b) = spot_hash_to_vec2(h);
            assert!((0.0..=1.0).contains(&a) && (0.0..=1.0).contains(&b));
            let h3 = spot_hash_3d(cell, -cell, cell + 7, 42);
            let (a, b, c) = spot_hash_to_vec3(h3);
            assert!(
                (0.0..=1.0).contains(&a) && (0.0..=1.0).contains(&b) && (0.0..=1.0).contains(&c)
            );
        }
        // jitter = 0 pins the spot to the cell center on every axis.
        assert_eq!(spot_position_norm_2d(5, -9, 0.0, 7), (0.5, 0.5));
        assert_eq!(spot_position_norm_3d(5, -9, 2, 0.0, 7), (0.5, 0.5, 0.5));
        // jitter keeps the spot inside its own cell for any hash.
        for cell in -2..=2i32 {
            let (nx, ny) = spot_position_norm_2d(cell, cell, 1.0, 1337);
            assert!((0.0..=1.0).contains(&nx) && (0.0..=1.0).contains(&ny));
        }
    }

    // === ZN_FastNoiseLite ===

    #[test]
    fn fast_noise_lite_get_noise_3dv_equivalent_to_get_noise_3d() {
        let cfg = FastNoiseLiteConfig::pinned_defaults();
        for &(x, y, z) in &[(0.0, 0.0, 0.0), (12.5, -3.25, 7.0), (-100.0, 55.5, 0.25)] {
            assert_eq!(
                cfg.to_core().sample_3d(x, y, z),
                cfg.to_core().sampler().get_noise_3d(x, y, z)
            );
        }
        // The 2D overload pairs the same way.
        for &(x, y) in &[(0.0, 0.0), (31.7, -4.2)] {
            assert_eq!(
                cfg.to_core().sample_2d(x, y),
                cfg.to_core().sampler().get_noise_2d(x, y)
            );
        }
    }

    #[test]
    fn fast_noise_lite_2d_matches_crate_true_2d_sampler() {
        use voxel_core::fastnoise_lite::{
            CellularDistanceFunction, CellularReturnType, FastNoiseLite, FractalType, NoiseType,
            RotationType3D,
        };
        let cfg = FastNoiseLiteConfig::pinned_defaults();
        // Reference sampler built straight from the crate, configured to the
        // pinned defaults.
        let mut reference = FastNoiseLite::new();
        reference.set_seed(Some(cfg.seed));
        reference.set_frequency(Some(cfg.frequency));
        reference.set_noise_type(Some(NoiseType::OpenSimplex2));
        reference.set_rotation_type_3d(Some(RotationType3D::None));
        reference.set_fractal_type(Some(FractalType::FBm));
        reference.set_fractal_octaves(Some(cfg.fractal_octaves));
        reference.set_fractal_lacunarity(Some(cfg.fractal_lacunarity));
        reference.set_fractal_gain(Some(cfg.fractal_gain));
        reference.set_fractal_weighted_strength(Some(cfg.fractal_weighted_strength));
        reference.set_fractal_ping_pong_strength(Some(cfg.fractal_ping_pong_strength));
        reference.set_cellular_distance_function(Some(CellularDistanceFunction::EuclideanSq));
        reference.set_cellular_return_type(Some(CellularReturnType::Distance));
        reference.set_cellular_jitter(Some(cfg.cellular_jitter));

        let mut differs_from_3d_slice = false;
        for y in 0..8i32 {
            for x in 0..8i32 {
                let (px, py) = (x as f32 * 71.3, y as f32 * 33.7);
                let v2 = cfg.to_core().sampler().get_noise_2d(px, py);
                assert_eq!(v2, reference.get_noise_2d(px, py), "true 2D at ({px},{py})");
                differs_from_3d_slice |= v2 != reference.get_noise_3d(px, 0.0, py);
            }
        }
        assert!(
            differs_from_3d_slice,
            "2D sampling must not delegate to the (x, 0, y) 3D slice"
        );
    }

    #[test]
    fn fast_noise_lite_constants_match_pinned_enum_values() {
        use FastNoiseLiteGD as C;
        // NoiseType (6).
        assert_eq!(C::TYPE_OPEN_SIMPLEX_2, 0);
        assert_eq!(C::TYPE_OPEN_SIMPLEX_2S, 1);
        assert_eq!(C::TYPE_CELLULAR, 2);
        assert_eq!(C::TYPE_PERLIN, 3);
        assert_eq!(C::TYPE_VALUE_CUBIC, 4);
        assert_eq!(C::TYPE_VALUE, 5);
        // FractalType (4).
        assert_eq!(C::FRACTAL_NONE, 0);
        assert_eq!(C::FRACTAL_FBM, 1);
        assert_eq!(C::FRACTAL_RIDGED, 2);
        assert_eq!(C::FRACTAL_PING_PONG, 3);
        // RotationType3D (3).
        assert_eq!(C::ROTATION_3D_NONE, 0);
        assert_eq!(C::ROTATION_3D_IMPROVE_XY_PLANES, 1);
        assert_eq!(C::ROTATION_3D_IMPROVE_XZ_PLANES, 2);
        // CellularDistanceFunction (4).
        assert_eq!(C::CELLULAR_DISTANCE_EUCLIDEAN, 0);
        assert_eq!(C::CELLULAR_DISTANCE_EUCLIDEAN_SQ, 1);
        assert_eq!(C::CELLULAR_DISTANCE_MANHATTAN, 2);
        assert_eq!(C::CELLULAR_DISTANCE_HYBRID, 3);
        // CellularReturnType (7).
        assert_eq!(C::CELLULAR_RETURN_CELL_VALUE, 0);
        assert_eq!(C::CELLULAR_RETURN_DISTANCE, 1);
        assert_eq!(C::CELLULAR_RETURN_DISTANCE_2, 2);
        assert_eq!(C::CELLULAR_RETURN_DISTANCE_2_ADD, 3);
        assert_eq!(C::CELLULAR_RETURN_DISTANCE_2_SUB, 4);
        assert_eq!(C::CELLULAR_RETURN_DISTANCE_2_MUL, 5);
        assert_eq!(C::CELLULAR_RETURN_DISTANCE_2_DIV, 6);
    }

    #[test]
    fn fast_noise_lite_defaults_match_pinned_xml() {
        let d = FastNoiseLiteConfig::pinned_defaults();
        assert_eq!(d.seed, 0);
        assert_eq!(d.noise_type, 0); // OpenSimplex2
        assert_eq!(d.fractal_type, 1); // FBm
        assert_eq!(d.fractal_octaves, 3);
        assert_eq!(d.fractal_lacunarity, 2.0);
        assert_eq!(d.fractal_gain, 0.5);
        assert_eq!(d.fractal_weighted_strength, 0.0);
        assert_eq!(d.fractal_ping_pong_strength, 2.0);
        assert_eq!(d.cellular_distance_function, 1); // EuclideanSq
        assert_eq!(d.cellular_jitter, 1.0);
        assert_eq!(d.cellular_return_type, 1); // Distance
        assert_eq!(d.rotation_type_3d, 0); // None
                                           // period default 64.0 (frequency == 1/period).
        assert!((1.0 / d.frequency - 64.0).abs() < 1e-4);
    }

    // === ZN_FastNoiseLiteGradient ===

    #[test]
    fn fast_noise_lite_gradient_defaults_match_pinned_xml() {
        let d = FastNoiseLiteGradientConfig::pinned_defaults();
        assert_eq!(d.seed, 0);
        assert_eq!(d.noise_type, 2); // Value
        assert_eq!(d.fractal_type, 0); // None
        assert_eq!(d.fractal_octaves, 3);
        assert_eq!(d.fractal_lacunarity, 2.0);
        assert_eq!(d.fractal_gain, 0.5);
        assert_eq!(d.period, 64.0);
        assert_eq!(d.rotation_type_3d, 0); // None
        assert_eq!(d.amplitude, 30.0);
    }

    #[test]
    fn fast_noise_lite_gradient_constants_match_pinned_enum_values() {
        use FastNoiseLiteGradientGD as C;
        // NoiseType (3).
        assert_eq!(C::TYPE_OPEN_SIMPLEX_2, 0);
        assert_eq!(C::TYPE_OPEN_SIMPLEX_2_REDUCED, 1);
        assert_eq!(C::TYPE_VALUE, 2);
        // FractalType (3).
        assert_eq!(C::FRACTAL_NONE, 0);
        assert_eq!(C::FRACTAL_DOMAIN_WARP_PROGRESSIVE, 1);
        assert_eq!(C::FRACTAL_DOMAIN_WARP_INDEPENDENT, 2);
        // RotationType3D (3).
        assert_eq!(C::ROTATION_3D_NONE, 0);
        assert_eq!(C::ROTATION_3D_IMPROVE_XY_PLANES, 1);
        assert_eq!(C::ROTATION_3D_IMPROVE_XZ_PLANES, 2);
    }

    #[test]
    fn fast_noise_lite_gradient_is_the_domain_warp_of_its_settings() {
        use voxel_core::fastnoise_lite::{
            DomainWarpType, FastNoiseLite, FractalType, RotationType3D,
        };
        // A warp of each type with each fractal and each rotation. The
        // reference is built straight from the crate, the way upstream builds
        // its own from the same properties.
        let warps: [(DomainWarpType, FractalType, RotationType3D, i32, i32, i32); 3] = [
            (
                DomainWarpType::OpenSimplex2,
                FractalType::None,
                RotationType3D::None,
                0,
                0,
                0,
            ),
            (
                DomainWarpType::OpenSimplex2Reduced,
                FractalType::DomainWarpProgressive,
                RotationType3D::ImproveXYPlanes,
                1,
                1,
                1,
            ),
            (
                DomainWarpType::BasicGrid,
                FractalType::DomainWarpIndependent,
                RotationType3D::ImproveXZPlanes,
                2,
                2,
                2,
            ),
        ];
        for (warp_type, fractal_type, rotation, noise_type, fractal, turned) in warps {
            let config = FastNoiseLiteGradientConfig {
                seed: 8,
                period: 20.0,
                noise_type,
                fractal_type: fractal,
                fractal_octaves: 4,
                fractal_lacunarity: 5.5,
                fractal_gain: 0.45,
                amplitude: 25.0,
                rotation_type_3d: turned,
            };
            let mut reference = FastNoiseLite::new();
            reference.set_domain_warp_type(Some(warp_type));
            reference.set_seed(Some(8));
            reference.set_frequency(Some(1.0 / 20.0));
            reference.set_domain_warp_amp(Some(25.0));
            reference.set_fractal_type(Some(fractal_type));
            reference.set_fractal_octaves(Some(4));
            reference.set_fractal_lacunarity(Some(5.5));
            reference.set_fractal_gain(Some(0.45));
            reference.set_rotation_type_3d(Some(rotation));
            let port = config.to_core().build();
            for step in 0..40 {
                let (x, y, z) = (
                    step as f32 * 71.3 - 1400.0,
                    step as f32 * 33.7 - 500.0,
                    1000.0 - step as f32 * 12.25,
                );
                assert_eq!(
                    port.domain_warp_2d(x, y),
                    reference.domain_warp_2d(x, y),
                    "2D: {warp_type:?} {fractal_type:?}"
                );
                assert_eq!(
                    port.domain_warp_3d(x, y, z),
                    reference.domain_warp_3d(x, y, z),
                    "3D: {warp_type:?} {fractal_type:?}"
                );
            }
        }
    }

    #[test]
    fn fast_noise_lite_gradient_keeps_its_settings_within_their_bounds() {
        let base = FastNoiseLiteGradientConfig::pinned_defaults();
        // A period below its least value is that value, as upstream's setter
        // has it: the frequency is at most 1 / 0.0001.
        let tiny = FastNoiseLiteGradientConfig {
            period: 0.0,
            ..base
        }
        .to_core();
        assert_eq!(tiny.frequency, Some(1.0 / 0.0001));
        let none = FastNoiseLiteGradientConfig {
            fractal_octaves: 0,
            ..base
        }
        .to_core();
        assert_eq!(none.fractal_octaves, Some(1));
        // A value the enums do not count is left to the library.
        let unknown = FastNoiseLiteGradientConfig {
            noise_type: 7,
            fractal_type: 9,
            rotation_type_3d: 4,
            ..base
        }
        .to_core();
        assert_eq!(unknown.noise_type, None);
        assert_eq!(unknown.fractal_type, None);
        assert_eq!(unknown.rotation_type_3d, None);
        // The defaults are read as they are.
        let defaults = base.to_core();
        assert_eq!(defaults.frequency, Some(1.0 / 64.0));
        assert_eq!(defaults.amplitude, Some(30.0));
        assert_eq!(defaults.fractal_lacunarity, Some(2.0));
        assert_eq!(defaults.fractal_gain, Some(0.5));
        assert_eq!(defaults.fractal_octaves, Some(3));
    }

    // === FastNoise2 ===

    #[test]
    fn fastnoise2_constants_match_pinned_enum_values() {
        use FastNoise2GD as C;
        // NoiseType (7).
        assert_eq!(C::TYPE_OPEN_SIMPLEX_2, 0);
        assert_eq!(C::TYPE_SIMPLEX, 1);
        assert_eq!(C::TYPE_PERLIN, 2);
        assert_eq!(C::TYPE_VALUE, 3);
        assert_eq!(C::TYPE_CELLULAR, 4);
        assert_eq!(C::TYPE_ENCODED_NODE_TREE, 5);
        assert_eq!(C::TYPE_CELLULAR_VALUE, 6);
        // FractalType (4).
        assert_eq!(C::FRACTAL_NONE, 0);
        assert_eq!(C::FRACTAL_FBM, 1);
        assert_eq!(C::FRACTAL_RIDGED, 2);
        assert_eq!(C::FRACTAL_PING_PONG, 3);
        // CellularDistanceFunction (5).
        assert_eq!(C::CELLULAR_DISTANCE_EUCLIDEAN, 0);
        assert_eq!(C::CELLULAR_DISTANCE_EUCLIDEAN_SQ, 1);
        assert_eq!(C::CELLULAR_DISTANCE_MANHATTAN, 2);
        assert_eq!(C::CELLULAR_DISTANCE_HYBRID, 3);
        assert_eq!(C::CELLULAR_DISTANCE_MAX_AXIS, 4);
        // CellularReturnType (5).
        assert_eq!(C::CELLULAR_RETURN_INDEX_0, 0);
        assert_eq!(C::CELLULAR_RETURN_INDEX_0_ADD_1, 1);
        assert_eq!(C::CELLULAR_RETURN_INDEX_0_SUB_1, 2);
        assert_eq!(C::CELLULAR_RETURN_INDEX_0_MUL_1, 3);
        assert_eq!(C::CELLULAR_RETURN_INDEX_0_DIV_1, 4);
        // SIMDLevel (12).
        assert_eq!(C::SIMD_NULL, 0);
        assert_eq!(C::SIMD_SCALAR, 1);
        assert_eq!(C::SIMD_SSE, 2);
        assert_eq!(C::SIMD_SSE2, 4);
        assert_eq!(C::SIMD_SSE3, 8);
        assert_eq!(C::SIMD_SSSE3, 16);
        assert_eq!(C::SIMD_SSE41, 32);
        assert_eq!(C::SIMD_SSE42, 64);
        assert_eq!(C::SIMD_AVX, 128);
        assert_eq!(C::SIMD_AVX2, 256);
        assert_eq!(C::SIMD_AVX512, 512);
        assert_eq!(C::SIMD_NEON, 65_536);
    }

    #[test]
    fn fastnoise2_config_carries_every_setting_to_the_engine() {
        use voxel_core::fastnoise_lite::{
            CellularDistanceFunction, CellularReturnType, FractalType, NoiseType,
        };
        use voxel_core::generators::fast_noise2::{Remap, Terrace};
        let mut config = FastNoise2Config::pinned_defaults();
        // Created as upstream creates it: a period of 64 and nothing else.
        let core = config.to_core().unwrap();
        assert_eq!(core.seed, Some(1337));
        assert!((core.frequency.unwrap() * 64.0 - 1.0).abs() < 1.0e-4);
        assert_eq!(core.noise_type, Some(NoiseType::OpenSimplex2));
        assert_eq!(core.fractal_type, Some(FractalType::None));
        assert_eq!(core.fractal_octaves, Some(3));
        assert_eq!(core.fractal_ping_pong_strength, Some(2.0));
        assert_eq!(
            core.cellular_distance_function,
            Some(CellularDistanceFunction::Euclidean)
        );
        assert_eq!(
            core.cellular_return_type,
            Some(CellularReturnType::CellValue)
        );
        assert_eq!(core.cellular_jitter, Some(1.0));
        assert_eq!((core.remap, core.terrace), (None, None));
        // Every kind the resource counts, as the engine counts it.
        for (of_resource, of_engine) in [
            (0, NoiseType::OpenSimplex2),
            (1, NoiseType::OpenSimplex2S),
            (2, NoiseType::Perlin),
            (3, NoiseType::Value),
            (4, NoiseType::Cellular),
            (6, NoiseType::Cellular),
        ] {
            config.noise_type = of_resource;
            assert_eq!(config.to_core().unwrap().noise_type, Some(of_engine));
        }
        config.noise_type = 5;
        assert!(config.to_core().is_none());
        config.noise_type = 0;
        for (of_resource, of_engine) in [
            (0, FractalType::None),
            (1, FractalType::FBm),
            (2, FractalType::Ridged),
            (3, FractalType::PingPong),
        ] {
            config.fractal_type = of_resource;
            assert_eq!(config.to_core().unwrap().fractal_type, Some(of_engine));
        }
        for (of_resource, of_engine) in [
            (0, CellularDistanceFunction::Euclidean),
            (1, CellularDistanceFunction::EuclideanSq),
            (2, CellularDistanceFunction::Manhattan),
            (3, CellularDistanceFunction::Hybrid),
            (4, CellularDistanceFunction::Euclidean),
        ] {
            config.cellular_distance_function = of_resource;
            assert_eq!(
                config.to_core().unwrap().cellular_distance_function,
                Some(of_engine)
            );
        }
        for (of_resource, of_engine) in [
            (0, CellularReturnType::CellValue),
            (1, CellularReturnType::Distance2Add),
            (2, CellularReturnType::Distance2Sub),
            (3, CellularReturnType::Distance2Mul),
            (4, CellularReturnType::Distance2Div),
        ] {
            config.cellular_return_type = of_resource;
            assert_eq!(
                config.to_core().unwrap().cellular_return_type,
                Some(of_engine)
            );
        }
        // The two transforms, once the resource enables them, and applied by
        // what samples the engine: a remap onto 0..100 lands every value there.
        config.remap = Some([-1.0, 1.0, 0.0, 100.0]);
        config.terrace = Some([6.0, 0.25]);
        let core = config.to_core().unwrap();
        assert_eq!(
            core.remap,
            Some(Remap {
                in_min: -1.0,
                in_max: 1.0,
                out_min: 0.0,
                out_max: 100.0,
            })
        );
        assert_eq!(
            core.terrace,
            Some(Terrace {
                multiplier: 6.0,
                smoothness: 0.25,
            })
        );
        let sampler = core.sampler();
        let plain = FastNoise2Config::pinned_defaults()
            .to_core()
            .unwrap()
            .sampler();
        let mut differed = false;
        for index in 0..400 {
            let (x, y) = (index as f32 * 3.7 - 700.0, index as f32 * 1.9);
            let value = sampler.get_noise_2d(x, y);
            assert!((0.0..=100.0).contains(&value), "{value} at ({x}, {y})");
            differed |= value != (plain.get_noise_2d(x, y) + 1.0) * 50.0;
        }
        assert!(differed, "the terrace never changed a value");
        // The sampler a generator builds from the resource is the same one.
        assert_eq!(
            config
                .to_core()
                .unwrap()
                .sampler()
                .get_noise_3d(1.5, -2.25, 3.0),
            sampler.get_noise_3d(1.5, -2.25, 3.0)
        );
    }
}
