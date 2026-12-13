//! VoxelGeneratorGraph resource, graph interchange and generator queries.

use std::sync::Arc;

use crate::graph_function::sample_sdf;
use godot::prelude::*;
use voxel_core::generators::graph::function::FunctionError;
use voxel_core::generators::graph::function::GraphFunction;
use voxel_core::generators::graph::{
    CompiledGraph, Graph, GraphGeneratorSettings, GraphPort, NodeKind,
};

/// A Godot `Resource` wrapping a graph-based terrain generator.
///
/// The graph is the `VoxelGraphFunction` that `get_main_function` hands out;
/// everything the generator does lowers it to what the runtime evaluates. The
/// methods of the port's first graph model (`add_node`, `get_graph_json`, …)
/// build and read that same graph.
#[derive(GodotClass)]
#[class(base = Resource, tool, rename = VoxelGeneratorGraph)]
pub struct VoxelGeneratorGraphGD {
    base: Base<Resource>,
    /// The graph, as the script edits it.
    main_function: Gd<crate::graph_function::VoxelGraphFunctionGD>,
    /// Upstream's `graph_data`: the graph of the main function, saved with
    /// the scene and never shown.
    #[export]
    #[var(usage_flags = [STORAGE], get = _get_graph_data, set = _set_graph_data)]
    graph_data: PhantomVar<VarDictionary>,
    // -----------------------------------------------------------------
    // Pinned VoxelGeneratorGraph members (upstream VoxelGeneratorGraph.xml).
    // -----------------------------------------------------------------
    /// How the generator fills a block: `sdf_clip_threshold`, `use_subdivision`,
    /// `subdivision_size`, `use_xz_caching`, `use_optimized_execution_map`,
    /// `debug_block_clipping` and `texture_mode`, with upstream's defaults. Shared with every generator a
    /// terrain builds from this resource (see `create_core_generator`), which
    /// reads them at each block: one changed while the terrain runs holds from
    /// the next block on.
    settings: Arc<GraphGeneratorSettings>,
    /// Pinned `texture_mode` GDScript property (enum `TextureMode`).
    #[export]
    #[var(hint = ENUM, hint_string = "Mixel4,Single", get = get_texture_mode, set = set_texture_mode)]
    texture_mode: PhantomVar<i64>,
    /// Pinned `sdf_clip_threshold` GDScript property.
    #[export_group(name = "Performance Tuning")]
    #[export]
    #[var(get = get_sdf_clip_threshold, set = set_sdf_clip_threshold)]
    sdf_clip_threshold: PhantomVar<f32>,
    /// Pinned `use_optimized_execution_map` GDScript property.
    #[export]
    #[var(get = is_using_optimized_execution_map, set = set_use_optimized_execution_map)]
    use_optimized_execution_map: PhantomVar<bool>,
    /// Pinned `use_subdivision` GDScript property.
    #[export]
    #[var(get = is_using_subdivision, set = set_use_subdivision)]
    use_subdivision: PhantomVar<bool>,
    /// Pinned `subdivision_size` GDScript property.
    #[export]
    #[var(get = get_subdivision_size, set = set_subdivision_size)]
    subdivision_size: PhantomVar<i64>,
    /// Pinned `use_xz_caching` GDScript property.
    #[export]
    #[var(get = is_using_xz_caching, set = set_use_xz_caching)]
    use_xz_caching: PhantomVar<bool>,
    /// Pinned `debug_block_clipping` GDScript property.
    #[export]
    #[var(get = is_debug_clipped_blocks, set = set_debug_clipped_blocks)]
    debug_block_clipping: PhantomVar<bool>,
}

#[godot_api]
impl IResource for VoxelGeneratorGraphGD {
    fn init(base: Base<Resource>) -> Self {
        Self {
            base,
            main_function: crate::graph_function::VoxelGraphFunctionGD::new_gd(),
            graph_data: PhantomVar::default(),
            // Pinned upstream defaults (VoxelGeneratorGraph.xml).
            settings: Arc::new(GraphGeneratorSettings::new()),
            debug_block_clipping: PhantomVar::default(),
            sdf_clip_threshold: PhantomVar::default(),
            subdivision_size: PhantomVar::default(),
            texture_mode: PhantomVar::default(),
            use_optimized_execution_map: PhantomVar::default(),
            use_subdivision: PhantomVar::default(),
            use_xz_caching: PhantomVar::default(),
        }
    }
}

#[godot_api]
impl VoxelGeneratorGraphGD {
    // Pinned `TextureMode` enum constants (upstream VoxelGeneratorGraph.xml).
    #[constant]
    const TEXTURE_MODE_MIXEL4: i64 = 0;
    #[constant]
    const TEXTURE_MODE_SINGLE: i64 = 1;

    /// A node of the graph was renamed: its id. Emitted when
    /// `get_main_function().set_node_name` renames one, which is also when
    /// the function emits its own.
    #[signal]
    fn node_name_changed(node_id: i64);

    /// Canonical `get_main_function`: the graph this generator generates.
    /// Its nodes, wires and parameters are the generator's.
    #[func]
    fn get_main_function(&self) -> Gd<crate::graph_function::VoxelGraphFunctionGD> {
        let function = self.main_function.clone();
        function.bind().set_owner(&self.to_gd());
        function
    }

    /// Canonical `clear`: erase all nodes and connections from the graph
    /// (alias of [`Self::clear_graph`]).
    #[func]
    fn clear(&mut self) {
        self.clear_graph();
    }

    /// Canonical `compile`: compile the graph and return a report dictionary.
    ///
    /// Layout: `{"success": bool, "node_id": int, "message": String}`.
    /// `node_id` is `-1` on success or when the error is not about a
    /// particular node; otherwise it is the id of the offending node.
    #[func]
    fn compile(&self) -> VarDictionary {
        let mut result = VarDictionary::new();
        let failure = match self.lowered_graph(false) {
            Err(error) => Some((error.node_id.map_or(-1, i64::from), error.message)),
            Ok(graph) => CompiledGraph::compile(&graph)
                .err()
                .map(|error| graph_compile_error_report(&error)),
        };
        match failure {
            None => {
                result.set("success", true);
                result.set("node_id", -1_i64);
                result.set("message", &GString::new());
            }
            Some((node_id, message)) => {
                result.set("success", false);
                result.set("node_id", node_id);
                result.set("message", &message.to_godot());
            }
        }
        result
    }

    /// Generates a block of voxels within the specified world area (pinned
    /// `generate_block`, upstream `VoxelGenerator.xml`). Same pattern as the
    /// other concrete generators: build the core generator, run it into the
    /// buffer, truncate the float origin via the shared helper.
    #[func]
    fn generate_block(
        &self,
        mut out_buffer: Gd<crate::voxel_buffer::VoxelBufferGD>,
        origin_in_voxels: Vector3,
        lod: i32,
    ) {
        let generator = self.create_core_generator();
        crate::generators::generate_core_block_into_gd(
            generator.as_ref(),
            &mut out_buffer,
            origin_in_voxels,
            lod,
        );
    }

    /// Canonical `debug_analyze_range`: estimate the SDF output range over the
    /// axis-aligned box with corners `min_pos`/`max_pos`. Returns
    /// `Vector2(min, max)`; `Vector2(NAN, NAN)` (with an error log) on invalid
    /// input or a graph that does not compile.
    ///
    /// Note: this is interval analysis over the compiled graph — upstream's
    /// variant inspects its optimized execution map instead. For a debug
    /// method the interval estimate is the honest equivalent.
    #[func]
    fn debug_analyze_range(&self, min_pos: Vector3, max_pos: Vector3) -> Vector2 {
        let Some(graph) = self.runtime_graph("debug_analyze_range") else {
            return Vector2::new(f32::NAN, f32::NAN);
        };
        match graph_debug_analyze_range(
            &graph,
            [min_pos.x, min_pos.y, min_pos.z],
            [max_pos.x, max_pos.y, max_pos.z],
        ) {
            Ok((min, max)) => Vector2::new(min, max),
            Err(message) => {
                godot_error!("VoxelGeneratorGraph.debug_analyze_range: {message}");
                Vector2::new(f32::NAN, f32::NAN)
            }
        }
    }

    /// Canonical `raycast_sdf_approx`: march the ray from `ray_origin` to
    /// `ray_end` in steps of `stride`, sampling the compiled SDF. Returns the
    /// distance from the origin at the first sample where the SDF is negative,
    /// or `-1.0` when the ray never enters matter (or the input is invalid /
    /// the graph does not compile). The result is accurate up to `stride`.
    #[func]
    fn raycast_sdf_approx(&self, ray_origin: Vector3, ray_end: Vector3, stride: f32) -> f32 {
        let Some(graph) = self.runtime_graph("raycast_sdf_approx") else {
            return -1.0;
        };
        match graph_raycast_sdf_approx(
            &graph,
            [ray_origin.x, ray_origin.y, ray_origin.z],
            [ray_end.x, ray_end.y, ray_end.z],
            stride,
        ) {
            Ok(Some(distance)) => distance,
            Ok(None) => -1.0,
            Err(message) => {
                godot_error!("VoxelGeneratorGraph.raycast_sdf_approx: {message}");
                -1.0
            }
        }
    }

    /// Canonical `debug_load_waves_preset`: replace the graph with the
    /// built-in sin-waves terrain preset
    /// (`sin(0.1 * x) + cos(0.1 * z)` → SDF).
    #[func]
    fn debug_load_waves_preset(&mut self) {
        match GraphFunction::from_legacy_graph(&waves_preset_graph()) {
            Ok(function) => self.replace_main_function(function),
            Err(message) => godot_error!("VoxelGeneratorGraph.debug_load_waves_preset: {message}"),
        }
    }

    /// Canonical `debug_measure_microseconds_per_voxel`: indicative timing of
    /// the compiled graph. With `use_singular_queries = false` it times whole
    /// Y-slice generation; with `true` it times the same volume as one query
    /// per voxel. Returns microseconds per voxel, or `-1.0` if the graph has
    /// no SDF output or does not compile.
    #[func]
    fn debug_measure_microseconds_per_voxel(&self, use_singular_queries: bool) -> f32 {
        let Some(graph) = self.runtime_graph("debug_measure_microseconds_per_voxel") else {
            return -1.0;
        };
        graph_measure_microseconds_per_voxel(&graph, use_singular_queries)
    }

    /// Canonical `generate_image_from_sdf`: sample the compiled SDF on the
    /// plane spanned by the transform's X/Y axes (span `size` in world units,
    /// centered on the transform origin) and store each sample into the
    /// corresponding image pixel (samples centered on pixels). The image
    /// should have a 32-bit float format and must not be compressed. The
    /// written pixel count is bounded by the shared
    /// `MAX_GENERATED_IMAGE_PIXELS` script workload budget.
    #[func]
    fn generate_image_from_sdf(
        &self,
        mut im: Gd<godot::classes::Image>,
        transform: Transform3D,
        size: Vector2,
    ) {
        let width = im.get_width();
        let height = im.get_height();
        if width <= 0 || height <= 0 {
            godot_error!("VoxelGeneratorGraph.generate_image_from_sdf: image must not be empty");
            return;
        }
        let pixel_count = i64::from(width) * i64::from(height);
        if pixel_count > crate::noise::MAX_GENERATED_IMAGE_PIXELS {
            godot_error!(
                "VoxelGeneratorGraph.generate_image_from_sdf: pixel count exceeds the script workload limit"
            );
            return;
        }
        if !size.x.is_finite() || !size.y.is_finite() || size.x <= 0.0 || size.y <= 0.0 {
            godot_error!(
                "VoxelGeneratorGraph.generate_image_from_sdf: size components must be finite and positive"
            );
            return;
        }
        if im.is_compressed() {
            godot_error!(
                "VoxelGeneratorGraph.generate_image_from_sdf: image must not be compressed"
            );
            return;
        }
        let Some(graph) = self.runtime_graph("generate_image_from_sdf") else {
            return;
        };
        let Ok(compiled) = CompiledGraph::compile(&graph) else {
            godot_error!("VoxelGeneratorGraph.generate_image_from_sdf: graph does not compile");
            return;
        };
        if !compiled.nodes().iter().any(|n| n.kind.is_output()) {
            godot_error!(
                "VoxelGeneratorGraph.generate_image_from_sdf: graph has no SDF output node"
            );
            return;
        }
        let mut scratch = voxel_core::generators::graph::CompiledScratch::new();
        for py in 0..height {
            for px in 0..width {
                // Pixel-center samples; +Y up in the plane like upstream.
                let u = ((px as f32 + 0.5) / width as f32 - 0.5) * size.x;
                let v = (0.5 - (py as f32 + 0.5) / height as f32) * size.y;
                let local = Vector3::new(u, v, 0.0);
                let world = transform.basis * local + transform.origin;
                let sdf = sample_compiled_sdf(&compiled, world.x, world.y, world.z, &mut scratch);
                im.set_pixel(px, py, Color::from_rgb(sdf, sdf, sdf));
            }
        }
    }

    /// Canonical `bake_sphere_bumpmap`: fill `im` with a height map of the
    /// graph's signed distance on the sphere of `ref_radius` around the
    /// origin, in panorama projection (the image wraps the sphere once along
    /// its width; its top row is the south pole). Each pixel is the distance
    /// brought from `sdf_min..sdf_max` to `0..1` and turned around: the
    /// brighter, the closer the surface. The image must not be compressed and
    /// may have at most as many pixels as `generate_image_from_sdf` accepts.
    /// Nothing is written when the graph does not compile or has no SDF
    /// output.
    #[func]
    fn bake_sphere_bumpmap(
        &self,
        mut im: Gd<godot::classes::Image>,
        ref_radius: f32,
        sdf_min: f32,
        sdf_max: f32,
    ) {
        let Some((width, height)) = sphere_bake_image_size(&im, "bake_sphere_bumpmap") else {
            return;
        };
        let Some(graph) = self.runtime_graph("bake_sphere_bumpmap") else {
            return;
        };
        let baked = bake_sphere(&graph, |compiled| {
            voxel_core::generators::graph::bake_sphere_bumpmap(
                compiled, width, height, ref_radius, sdf_min, sdf_max,
            )
        });
        match baked {
            Ok(pixels) => {
                for (i, value) in pixels.iter().enumerate() {
                    im.set_pixel(
                        (i % width) as i32,
                        (i / width) as i32,
                        Color::from_rgb(*value, *value, *value),
                    );
                }
            }
            Err(message) => {
                godot_error!("VoxelGeneratorGraph.bake_sphere_bumpmap: {message}");
            }
        }
    }

    /// Canonical `bake_sphere_normalmap`: fill `im` with a normal map of the
    /// same surface over the same panorama, for a generator that makes a
    /// planet. `strength` says how much the distance tilts the normals, and
    /// its sign which way is out; a normal pointing straight out of the
    /// sphere is `(0.5, 0.5, 1)`. Same image requirements and failures as
    /// [`Self::bake_sphere_bumpmap`].
    #[func]
    fn bake_sphere_normalmap(
        &self,
        mut im: Gd<godot::classes::Image>,
        ref_radius: f32,
        strength: f32,
    ) {
        let Some((width, height)) = sphere_bake_image_size(&im, "bake_sphere_normalmap") else {
            return;
        };
        let Some(graph) = self.runtime_graph("bake_sphere_normalmap") else {
            return;
        };
        let baked = bake_sphere(&graph, |compiled| {
            voxel_core::generators::graph::bake_sphere_normalmap(
                compiled, width, height, ref_radius, strength,
            )
        });
        match baked {
            Ok(pixels) => {
                for (i, color) in pixels.iter().enumerate() {
                    im.set_pixel(
                        (i % width) as i32,
                        (i / width) as i32,
                        Color::from_rgb(color[0], color[1], color[2]),
                    );
                }
            }
            Err(message) => {
                godot_error!("VoxelGeneratorGraph.bake_sphere_normalmap: {message}");
            }
        }
    }

    // -----------------------------------------------------------------
    // Pinned VoxelGeneratorGraph members (upstream VoxelGeneratorGraph.xml).
    // -----------------------------------------------------------------

    /// Pinned `debug_block_clipping` getter.
    #[func]
    fn is_debug_clipped_blocks(&self) -> bool {
        self.settings.debug_block_clipping()
    }

    #[func]
    fn set_debug_clipped_blocks(&mut self, enabled: bool) {
        self.settings.set_debug_block_clipping(enabled);
    }

    /// Pinned `sdf_clip_threshold` getter: how far from the surface a block
    /// section must lie to be filled as air or matter without being sampled.
    #[func]
    fn get_sdf_clip_threshold(&self) -> f32 {
        self.settings.sdf_clip_threshold()
    }

    /// A negative threshold is taken as zero, as upstream does. One that is
    /// not a number is refused.
    #[func]
    fn set_sdf_clip_threshold(&mut self, threshold: f32) {
        if validate_graph_finite_float(threshold).is_err() {
            godot_error!("VoxelGeneratorGraph.set_sdf_clip_threshold: value must be finite");
            return;
        }
        self.settings.set_sdf_clip_threshold(threshold);
    }

    /// Pinned `subdivision_size` getter.
    #[func]
    fn get_subdivision_size(&self) -> i64 {
        self.settings.subdivision_size()
    }

    /// Any integer, as upstream takes it: a block is subdivided only when its
    /// size is a multiple of this. One below 1 never subdivides.
    #[func]
    fn set_subdivision_size(&mut self, size: i64) {
        self.settings.set_subdivision_size(size);
    }

    /// Pinned `texture_mode` getter (enum `TextureMode`): how the texture
    /// outputs of the graph are stored.
    #[func]
    fn get_texture_mode(&self) -> i64 {
        self.settings.texture_mode().value()
    }

    #[func]
    fn set_texture_mode(&mut self, mode: i64) {
        let Some(mode) = voxel_core::generators::graph::TextureMode::from_value(mode) else {
            godot_error!(
                "VoxelGeneratorGraph.set_texture_mode: value must be TEXTURE_MODE_MIXEL4 (0) or TEXTURE_MODE_SINGLE (1)"
            );
            return;
        };
        self.settings.set_texture_mode(mode);
    }

    /// Pinned `use_optimized_execution_map` getter: whether a section of a
    /// block runs only the nodes the outputs gathered there need. One no
    /// gathered output reads is left out, and one the analysis gives a
    /// single value over the section is computed on its first row only.
    /// This port's map is upstream's in what it leaves out; it keeps a
    /// single-valued node's buffer for the section instead of filling one.
    #[func]
    fn is_using_optimized_execution_map(&self) -> bool {
        self.settings.use_optimized_execution_map()
    }

    /// Pinned `use_optimized_execution_map` setter. Holds from the next
    /// block a terrain generates, whichever thread generates it.
    #[func]
    fn set_use_optimized_execution_map(&mut self, enabled: bool) {
        self.settings.set_use_optimized_execution_map(enabled);
    }

    /// Pinned `use_subdivision` getter: whether `subdivision_size` is used.
    #[func]
    fn is_using_subdivision(&self) -> bool {
        self.settings.use_subdivision()
    }

    #[func]
    fn set_use_subdivision(&mut self, enabled: bool) {
        self.settings.set_use_subdivision(enabled);
    }

    /// Pinned `use_xz_caching` getter: whether the parts of the graph that
    /// read only X and Z are computed on the first slice of a section and kept
    /// for the next ones.
    #[func]
    fn is_using_xz_caching(&self) -> bool {
        self.settings.use_xz_caching()
    }

    #[func]
    fn set_use_xz_caching(&mut self, enabled: bool) {
        self.settings.set_use_xz_caching(enabled);
    }

    /// Upstream's `graph_data`: what the main function saves.
    #[func]
    fn _get_graph_data(&self) -> VarDictionary {
        self.main_function.bind().graph_data()
    }

    /// Read upstream's `graph_data` into the main function.
    #[func]
    fn _set_graph_data(&mut self, data: VarDictionary) {
        self.main_function.bind().load_graph_data_or_clear(&data);
    }

    // -----------------------------------------------------------------
    // The port's first model of the graph
    // -----------------------------------------------------------------

    /// Remove every node from the graph.
    #[func]
    fn clear_graph(&mut self) {
        self.main_function.bind().clear_graph();
    }

    /// Append a node. Port arguments are node ids; `-1` means unconnected.
    /// Returns the new node id, or `-1` for an unknown kind or a refused value.
    #[func]
    fn add_node(&mut self, kind: GString, a: i64, b: i64, c: i64, d: i64, value: f32) -> i64 {
        if !value.is_finite() {
            godot_error!("VoxelGeneratorGraph.add_node: value must be finite");
            return -1;
        }
        let Some(node_kind) = voxel_core::generators::graph::node_kind_from_spec(
            &kind.to_string(),
            a,
            b,
            c,
            d,
            value,
            0.0,
        ) else {
            godot_error!("VoxelGeneratorGraph.add_node: unknown kind '{kind}'");
            return -1;
        };
        self.push_legacy(node_kind, "add_node")
    }

    /// Append an `Expression` node. Variables `x`/`y`/`z` bind to the given
    /// port ids (`-1` = 0.0). Returns the new node id, or `-1` on parse error.
    #[func]
    fn add_expression_node(&mut self, expression: GString, x: i64, y: i64, z: i64) -> i64 {
        let expression = match voxel_core::generators::graph::expression_node::ExpressionNode::new(
            &expression.to_string(),
            &[("x", 0), ("y", 1), ("z", 2)],
        ) {
            Ok(parsed) => std::sync::Arc::new(parsed),
            Err(message) => {
                godot_error!("VoxelGeneratorGraph.add_expression_node: {message}");
                return -1;
            }
        };
        self.push_legacy(
            NodeKind::Expression {
                x: voxel_core::generators::graph::optional_graph_port(x),
                y: voxel_core::generators::graph::optional_graph_port(y),
                z: voxel_core::generators::graph::optional_graph_port(z),
                expr: expression,
            },
            "add_expression_node",
        )
    }

    /// Append an `Image2D` node filled with `fill`, sampled at ports `x`/`y`.
    #[func]
    fn add_image2d_node(&mut self, width: i32, height: i32, fill: f32, x: i64, y: i64) -> i64 {
        if width <= 0 || height <= 0 || width > 4096 || height > 4096 || !fill.is_finite() {
            godot_error!(
                "VoxelGeneratorGraph.add_image2d_node: width/height must be in 1..=4096 and fill finite"
            );
            return -1;
        }
        let image = voxel_core::generators::graph::image::Image2D::new_filled(
            width as u32,
            height as u32,
            fill,
        );
        self.push_legacy(
            NodeKind::Image2D {
                x: voxel_core::generators::graph::optional_graph_port(x),
                y: voxel_core::generators::graph::optional_graph_port(y),
                image: std::sync::Arc::new(image),
            },
            "add_image2d_node",
        )
    }

    /// Number of nodes in the graph.
    #[func]
    fn get_graph_node_count(&self) -> i32 {
        i32::try_from(self.main_function.bind().node_count()).unwrap_or(i32::MAX)
    }

    /// `true` if the current graph compiles (every node lowers, no cycle).
    #[func]
    fn compile_graph(&self) -> bool {
        self.lowered_graph(false)
            .is_ok_and(|graph| CompiledGraph::compile(&graph).is_ok())
    }

    /// The whole graph in the compact interchange `set_graph_json` reads:
    /// `{"nodes":[{id, kind, a, b, c, d, value, expr, …}]}`, a lowered graph
    /// with its function nodes expanded. `{}` for an empty graph.
    #[func]
    fn get_graph_json(&self) -> GString {
        if self.main_function.bind().node_count() == 0 {
            return "{}".to_godot();
        }
        match self.lowered_graph(true) {
            Ok(graph) => voxel_core::generators::graph::graph_to_json(&graph).to_godot(),
            Err(error) => {
                godot_error!("VoxelGeneratorGraph.get_graph_json: {error}");
                "{}".to_godot()
            }
        }
    }

    /// Replace the graph with the one a compact interchange string holds
    /// (`{"nodes":[...]}`, as `get_graph_json` writes). `{}` or an empty
    /// string clears nothing; a string that cannot be read logs an error and
    /// leaves the graph as it was.
    #[func]
    fn set_graph_json(&mut self, json: GString) {
        let text = json.to_string();
        let trimmed = text.trim();
        if trimmed.is_empty() || trimmed == "{}" {
            return;
        }
        match parse_graph_json(trimmed).and_then(|graph| GraphFunction::from_legacy_graph(&graph)) {
            Ok(function) => self.replace_main_function(function),
            Err(message) => godot_error!("VoxelGeneratorGraph.set_graph_json: {message}"),
        }
    }

    /// The signed distance of a sphere (`center`, radius `r`) at world point
    /// `(px,py,pz)`, negative inside. Returns `NaN` for invalid input.
    #[func]
    #[allow(clippy::too_many_arguments)]
    fn sample_sphere_sdf(
        &self,
        cx: f32,
        cy: f32,
        cz: f32,
        r: f32,
        px: f32,
        py: f32,
        pz: f32,
    ) -> f32 {
        if !cx.is_finite()
            || !cy.is_finite()
            || !cz.is_finite()
            || !px.is_finite()
            || !py.is_finite()
            || !pz.is_finite()
            || !r.is_finite()
            || r < 0.0
        {
            godot_error!("VoxelGeneratorGraph.sample_sphere_sdf: inputs must be finite and radius non-negative");
            return f32::NAN;
        }
        sample_sdf(&sphere_at_graph(cx, cy, cz, r, px, py, pz), 0.0, 0.0, 0.0).unwrap_or(f32::NAN)
    }

    /// Returns the number of nodes in the graph.
    #[func]
    fn get_node_count(&self) -> i32 {
        self.get_graph_node_count()
    }

    /// Compile the current graph and sample the SDF at `(x, y, z)`.
    /// Returns `NaN` if the graph is empty or does not compile.
    #[func]
    fn compile_and_sample(&self, x: f32, y: f32, z: f32) -> f32 {
        if !x.is_finite() || !y.is_finite() || !z.is_finite() {
            godot_error!("VoxelGeneratorGraph.compile_and_sample: coordinates must be finite");
            return f32::NAN;
        }
        if self.main_function.bind().node_count() == 0 {
            return f32::NAN;
        }
        self.lowered_graph(false)
            .ok()
            .and_then(|graph| sample_sdf(&graph, x, y, z))
            .unwrap_or(f32::NAN)
    }
}

impl VoxelGeneratorGraphGD {
    /// A node of the main function was renamed: the generator says so too.
    ///
    /// Takes a shared reference, so that a handler of either signal may read
    /// the generator, and so that a rename never waits for the generator while
    /// a thread holds the generator and waits for the function. The signal is
    /// sent through the handle, which needs no mutable reference.
    pub(crate) fn emit_node_name_changed(&self, node_id: i64) {
        self.to_gd().signals().node_name_changed().emit(node_id);
    }

    /// The graph as the runtime evaluates it, or an error saying which node
    /// cannot be lowered. With `eager`, every node that can be lowered is,
    /// not only those an output reads.
    pub(crate) fn lowered_graph(
        &self,
        eager: bool,
    ) -> Result<std::sync::Arc<voxel_core::generators::graph::Graph>, FunctionError> {
        self.main_function.bind().lowered(eager)
    }

    /// The same, with the error logged and `None` in its place.
    fn runtime_graph(
        &self,
        method: &str,
    ) -> Option<std::sync::Arc<voxel_core::generators::graph::Graph>> {
        match self.lowered_graph(false) {
            Ok(graph) => Some(graph),
            Err(error) => {
                godot_error!("VoxelGeneratorGraph.{method}: {error}");
                None
            }
        }
    }

    /// Add one node of the port's first model to the graph. Answers the index
    /// the node has there, which the port arguments of `add_node` use.
    fn push_legacy(&mut self, kind: NodeKind, method: &str) -> i64 {
        let function = self.main_function.bind();
        match function.push_legacy(&kind) {
            Ok(index) => i64::from(index),
            Err(message) => {
                godot_error!("VoxelGeneratorGraph.{method}: {message}");
                -1
            }
        }
    }

    fn replace_main_function(&mut self, function: GraphFunction) {
        self.main_function.bind().replace_with(function);
    }

    /// Build the engine-agnostic generator assigned to terrain. An empty graph
    /// becomes a default origin sphere so assigning this resource never
    /// silently turns into Waves. The generator shares the performance tuning
    /// properties, so one changed after it was built holds from the next block.
    pub(crate) fn create_core_generator(&self) -> voxel_core::storage::SharedVoxelGenerator {
        let graph = match self.lowered_graph(false) {
            Ok(graph) if graph.nodes().is_empty() => default_sphere_graph(),
            Ok(graph) => (*graph).clone(),
            Err(error) => {
                // Reported once per terrain: it asks for its generator when it
                // is set up, not for every block.
                godot_error!("VoxelGeneratorGraph: the graph does not lower: {error}");
                voxel_core::generators::graph::Graph::new()
            }
        };
        Arc::new(
            voxel_core::generators::graph::GraphGenerator::new(graph)
                .with_settings(self.settings.clone()),
        )
    }
}

/// The graph of an empty generator: a sphere of radius 32 at the origin, so
/// that assigning the resource never gives an empty world.
fn default_sphere_graph() -> voxel_core::generators::graph::Graph {
    use voxel_core::generators::graph::{Graph, GraphPort, NodeKind};
    let mut graph = Graph::new();
    let nx = graph.push(NodeKind::InputX);
    let ny = graph.push(NodeKind::InputY);
    let nz = graph.push(NodeKind::InputZ);
    let nr = graph.push(NodeKind::Constant(32.0));
    let sphere = graph.push(NodeKind::SdfSphere {
        x: Some(GraphPort::new(nx)),
        y: Some(GraphPort::new(ny)),
        z: Some(GraphPort::new(nz)),
        radius: Some(GraphPort::new(nr)),
    });
    graph.push(NodeKind::OutputSdf {
        a: Some(GraphPort::new(sphere)),
    });
    graph
}

/// The built-in sin-waves terrain preset (`debug_load_waves_preset`):
/// `sdf = sin(0.1 * x) + cos(0.1 * z)`. Built from existing node kinds
/// (InputX/Z, Constant, Multiply, Sin, Cos, Add, OutputSdf) so it exercises
/// the ordinary graph pipeline. Engine-free for unit testing.
fn waves_preset_graph() -> voxel_core::generators::graph::Graph {
    use voxel_core::generators::graph::{Graph, GraphPort, NodeKind};
    const FREQUENCY: f32 = 0.1;
    let mut graph = Graph::new();
    let nx = graph.push(NodeKind::InputX);
    let nz = graph.push(NodeKind::InputZ);
    let frequency = graph.push(NodeKind::Constant(FREQUENCY));
    let scaled_x = graph.push(NodeKind::Multiply {
        a: Some(GraphPort::new(nx)),
        b: Some(GraphPort::new(frequency)),
    });
    let scaled_z = graph.push(NodeKind::Multiply {
        a: Some(GraphPort::new(nz)),
        b: Some(GraphPort::new(frequency)),
    });
    let sin_x = graph.push(NodeKind::Sin {
        a: Some(GraphPort::new(scaled_x)),
    });
    let cos_z = graph.push(NodeKind::Cos {
        a: Some(GraphPort::new(scaled_z)),
    });
    let sum = graph.push(NodeKind::Add {
        a: Some(GraphPort::new(sin_x)),
        b: Some(GraphPort::new(cos_z)),
    });
    graph.push(NodeKind::OutputSdf {
        a: Some(GraphPort::new(sum)),
    });
    graph
}

/// Map a core topology error to the pinned `compile()` report fields:
/// `(node_id, message)`. `node_id` is `-1` when the error is not about a
/// particular node (cycles). Engine-free for unit testing.
pub(crate) fn graph_compile_error_report(
    error: &voxel_core::generators::graph::TopoError,
) -> (i64, String) {
    use voxel_core::generators::graph::TopoError;
    match error {
        TopoError::Cycle => (
            -1,
            "the graph contains a cycle (a node depends on itself)".to_owned(),
        ),
        TopoError::DanglingPort(id) => (
            i64::from(*id),
            format!("an input references node {id}, which does not exist"),
        ),
    }
}

/// A graph holding one sphere: the signed distance of the sphere of radius
/// `r` around `(cx, cy, cz)`, read at `(px, py, pz)`. `SdfSphere` measures
/// from the origin, so the point goes in relative to the center.
fn sphere_at_graph(cx: f32, cy: f32, cz: f32, r: f32, px: f32, py: f32, pz: f32) -> Graph {
    let mut graph = Graph::new();
    let x = graph.push(NodeKind::Constant(px - cx));
    let y = graph.push(NodeKind::Constant(py - cy));
    let z = graph.push(NodeKind::Constant(pz - cz));
    let radius = graph.push(NodeKind::Constant(r));
    let sphere = graph.push(NodeKind::SdfSphere {
        x: Some(GraphPort::new(x)),
        y: Some(GraphPort::new(y)),
        z: Some(GraphPort::new(z)),
        radius: Some(GraphPort::new(radius)),
    });
    graph.push(NodeKind::OutputSdf {
        a: Some(GraphPort::new(sphere)),
    });
    graph
}

/// Sample the first SDF output of a compiled graph at a single world point.
/// Returns `NaN` when the graph produces no SDF output. Engine-free.
fn sample_compiled_sdf(
    compiled: &voxel_core::generators::graph::CompiledGraph,
    x: f32,
    y: f32,
    z: f32,
    scratch: &mut voxel_core::generators::graph::CompiledScratch,
) -> f32 {
    use voxel_core::generators::graph::{GraphInputs, GraphOutput};
    let xs = [x];
    let zs = [z];
    let inputs = GraphInputs { x: &xs, y, z: &zs };
    let mut out = Vec::new();
    compiled.generate_slice(&inputs, 1, scratch, &mut out, false);
    out.into_iter()
        .find(|(kind, _)| *kind == GraphOutput::Sdf)
        .and_then(|(_, values)| values.into_iter().next())
        .unwrap_or(f32::NAN)
}

/// The size of the image a sphere bake writes into, or `None` with an error
/// when it has no pixels, is compressed, or has more pixels than the script
/// workload budget allows.
fn sphere_bake_image_size(im: &Gd<godot::classes::Image>, caller: &str) -> Option<(usize, usize)> {
    let width = usize::try_from(im.get_width()).unwrap_or(0);
    let height = usize::try_from(im.get_height()).unwrap_or(0);
    if width == 0 || height == 0 {
        godot_error!("VoxelGeneratorGraph.{caller}: image must not be empty");
        return None;
    }
    if im.is_compressed() {
        godot_error!("VoxelGeneratorGraph.{caller}: image must not be compressed");
        return None;
    }
    if i64::try_from(width * height).unwrap_or(i64::MAX) > crate::noise::MAX_GENERATED_IMAGE_PIXELS
    {
        godot_error!("VoxelGeneratorGraph.{caller}: pixel count exceeds the script workload limit");
        return None;
    }
    Some((width, height))
}

/// Compile `graph` and bake from it, with the failures of either as messages.
fn bake_sphere<R>(
    graph: &voxel_core::generators::graph::Graph,
    bake: impl FnOnce(
        &voxel_core::generators::graph::CompiledGraph,
    ) -> Result<R, voxel_core::generators::graph::SphereBakeError>,
) -> Result<R, String> {
    voxel_core::generators::graph::CompiledGraph::compile(graph)
        .map_err(|error| graph_compile_error_report(&error).1)
        .and_then(|compiled| bake(&compiled).map_err(|error| error.to_string()))
}

/// Interval estimate of the graph's SDF output over the axis-aligned box with
/// corners `min_pos`/`max_pos` (corners may be given in any order). Returns
/// `(min, max)`; infinite bounds mean "not analysable" (hard nodes such as
/// noise fall back to a conservative full range). Engine-free for testing.
fn graph_debug_analyze_range(
    graph: &voxel_core::generators::graph::Graph,
    min_pos: [f32; 3],
    max_pos: [f32; 3],
) -> Result<(f32, f32), String> {
    use voxel_core::generators::graph::CompiledGraph;
    use voxel_core::math::Interval;
    if min_pos.iter().chain(max_pos.iter()).any(|v| !v.is_finite()) {
        return Err("box corners must be finite".to_owned());
    }
    let compiled =
        CompiledGraph::compile(graph).map_err(|error| graph_compile_error_report(&error).1)?;
    let interval = compiled.analyze_range(
        Interval::from_unordered(min_pos[0], max_pos[0]),
        Interval::from_unordered(min_pos[1], max_pos[1]),
        Interval::from_unordered(min_pos[2], max_pos[2]),
    );
    Ok((interval.min, interval.max))
}

/// Upper bound on ray-march samples in [`graph_raycast_sdf_approx`]. Keeps a
/// degenerate long-ray / tiny-stride combination from hanging the caller;
/// matching upstream exactly is not attempted.
const MAX_RAYCAST_SAMPLES: u32 = 65_536;

/// March the ray from `ray_origin` towards `ray_end` in steps of `stride`,
/// sampling the compiled SDF at each step.
///
/// * `Ok(Some(distance))` — first sample along the ray where the SDF is
///   negative; `distance` is measured from `ray_origin` and is accurate up to
///   `stride`.
/// * `Ok(None)` — the ray never entered matter (or the march hit the sample
///   cap; see [`MAX_RAYCAST_SAMPLES`]).
/// * `Err(message)` — invalid input (non-finite endpoints, zero-length ray,
///   non-positive stride) or the graph does not compile / has no SDF output.
///
/// Engine-free for unit testing.
fn graph_raycast_sdf_approx(
    graph: &voxel_core::generators::graph::Graph,
    ray_origin: [f32; 3],
    ray_end: [f32; 3],
    stride: f32,
) -> Result<Option<f32>, String> {
    use voxel_core::generators::graph::CompiledGraph;
    if ray_origin
        .iter()
        .chain(ray_end.iter())
        .any(|v| !v.is_finite())
    {
        return Err("ray endpoints must be finite".to_owned());
    }
    if !stride.is_finite() || stride <= 0.0 {
        return Err("stride must be finite and strictly positive".to_owned());
    }
    let delta = [
        ray_end[0] - ray_origin[0],
        ray_end[1] - ray_origin[1],
        ray_end[2] - ray_origin[2],
    ];
    let length = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
    if length == 0.0 {
        return Err("ray has zero length".to_owned());
    }
    if !length.is_finite() {
        return Err("ray is too long (length is not finite)".to_owned());
    }
    let compiled =
        CompiledGraph::compile(graph).map_err(|error| graph_compile_error_report(&error).1)?;
    if !compiled.nodes().iter().any(|n| n.kind.is_output()) {
        return Err("graph has no SDF output node".to_owned());
    }
    let direction = [delta[0] / length, delta[1] / length, delta[2] / length];
    let samples = ((length / stride) + 1.0)
        .min(MAX_RAYCAST_SAMPLES as f32)
        .max(1.0) as u32;
    let mut scratch = voxel_core::generators::graph::CompiledScratch::new();
    for i in 0..samples {
        let d = (i as f32) * stride;
        if d > length {
            break;
        }
        let sdf = sample_compiled_sdf(
            &compiled,
            ray_origin[0] + direction[0] * d,
            ray_origin[1] + direction[1] * d,
            ray_origin[2] + direction[2] * d,
            &mut scratch,
        );
        if sdf < 0.0 {
            return Ok(Some(d));
        }
    }
    Ok(None)
}

/// Indicative microseconds-per-voxel timing of the compiled graph
/// (`debug_measure_microseconds_per_voxel`). With
/// `use_singular_queries = false`, times whole Y-slice generation; with
/// `true`, times one single-voxel query per voxel. Returns `-1.0` when the
/// graph does not compile or has no SDF output. Engine-free for testing.
fn graph_measure_microseconds_per_voxel(
    graph: &voxel_core::generators::graph::Graph,
    use_singular_queries: bool,
) -> f32 {
    use std::time::Instant;
    use voxel_core::generators::graph::{CompiledGraph, CompiledScratch, GraphInputs};
    let Ok(compiled) = CompiledGraph::compile(graph) else {
        return -1.0;
    };
    if !compiled.nodes().iter().any(|n| n.kind.is_output()) {
        return -1.0;
    }
    let mut scratch = CompiledScratch::new();
    let mut outputs = Vec::new();
    const SLICE_SIDE: usize = 32;
    const SLICE_VOXELS: usize = SLICE_SIDE * SLICE_SIDE;
    const SLICE_ITERATIONS: usize = 8;
    const SINGULAR_QUERIES: usize = 512;
    let xs: Vec<f32> = (0..SLICE_VOXELS).map(|i| (i % SLICE_SIDE) as f32).collect();
    let zs: Vec<f32> = (0..SLICE_VOXELS).map(|i| (i / SLICE_SIDE) as f32).collect();
    let start = Instant::now();
    let total_voxels = if use_singular_queries {
        for i in 0..SINGULAR_QUERIES {
            let x = [i as f32];
            let z = [(i / 3) as f32];
            let inputs = GraphInputs {
                x: &x,
                y: (i % 5) as f32,
                z: &z,
            };
            compiled.generate_slice(&inputs, 1, &mut scratch, &mut outputs, false);
        }
        SINGULAR_QUERIES
    } else {
        for _ in 0..SLICE_ITERATIONS {
            let inputs = GraphInputs {
                x: &xs,
                y: 0.0,
                z: &zs,
            };
            compiled.generate_slice(&inputs, SLICE_VOXELS, &mut scratch, &mut outputs, false);
        }
        SLICE_VOXELS * SLICE_ITERATIONS
    };
    let elapsed = start.elapsed();
    (elapsed.as_secs_f64() * 1.0e6 / total_voxels as f64) as f32
}

/// Finite-float validation for the canonical graph float property.
fn validate_graph_finite_float(value: f32) -> Result<f32, &'static str> {
    if !value.is_finite() {
        return Err("value must be finite");
    }
    Ok(value)
}

// Parse the compact interchange produced / accepted by `set_graph_json`.
/// Format: `{"nodes":[{"kind":"InputX"},{"kind":"Constant","value":10},
/// {"kind":"SdfSphere","a":0,"b":1,"c":2,"d":3},{"kind":"OutputSdf","a":4}]}`.
fn parse_graph_json(text: &str) -> Result<voxel_core::generators::graph::Graph, String> {
    use voxel_core::generators::graph::{node_kind_from_spec_full, Graph};
    let mut graph = Graph::new();
    let Some(nodes_start) = text.find('[') else {
        return Err("expected a JSON object with a nodes array".to_owned());
    };
    let Some(nodes_end) = text.rfind(']') else {
        return Err("nodes array is not closed".to_owned());
    };
    if nodes_end < nodes_start {
        return Err("nodes array is malformed".to_owned());
    }
    let body = &text[nodes_start + 1..nodes_end];
    for raw_object in body.split('}') {
        let object = raw_object.trim().trim_start_matches(',').trim();
        if object.is_empty() {
            continue;
        }
        let object = object.trim_start_matches('{').trim();
        let Some(kind) = json_string_field(object, "kind") else {
            return Err("each node must have a kind".to_owned());
        };
        let a = json_i64_field(object, "a").unwrap_or(-1);
        let b = json_i64_field(object, "b").unwrap_or(-1);
        let c = json_i64_field(object, "c").unwrap_or(-1);
        let d = json_i64_field(object, "d").unwrap_or(-1);
        let value = json_f32_field(object, "value").unwrap_or(0.0);
        let value2 = json_f32_field(object, "value2").unwrap_or(0.0);
        let node_kind = if kind == "Expression" {
            let expr = json_string_field(object, "expr").unwrap_or_default();
            // An expression over `x`, `y`, `z`, or over the inputs its
            // `vars` and `ports` name.
            match (
                json_string_array_field(object, "vars"),
                json_i64_array_field(object, "ports"),
            ) {
                (Some(names), Some(ports)) if !names.is_empty() => {
                    voxel_core::generators::graph::expression_inputs_from_spec(
                        &expr, &names, &ports,
                    )?
                }
                _ => {
                    let parsed =
                        voxel_core::generators::graph::expression_node::ExpressionNode::new(
                            &expr,
                            &[("x", 0), ("y", 1), ("z", 2)],
                        )?;
                    voxel_core::generators::graph::NodeKind::Expression {
                        x: voxel_core::generators::graph::optional_graph_port(a),
                        y: voxel_core::generators::graph::optional_graph_port(b),
                        z: voxel_core::generators::graph::optional_graph_port(c),
                        expr: std::sync::Arc::new(parsed),
                    }
                }
            }
        } else {
            // The seed of a spots node, or a domain warp's whole settings.
            let ints = json_i64_array_field(object, "ints").unwrap_or_default();
            // A domain warp's other settings.
            let floats = json_f32_array_field(object, "floats").unwrap_or_default();
            let Some(node_kind) =
                node_kind_from_spec_full(&kind, a, b, c, d, value, value2, &ints, &floats)
            else {
                return Err(format!("unknown or invalid node kind '{kind}'"));
            };
            node_kind
        };
        graph.push(node_kind);
    }
    if graph.nodes().is_empty() {
        return Err("nodes array is empty".to_owned());
    }
    Ok(graph)
}

fn json_string_field(object: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let rest = object.split_once(&needle)?.1;
    let rest = rest.trim_start_matches(|c: char| c == ':' || c.is_whitespace());
    let rest = rest.strip_prefix('"')?;
    let end = rest.find('"')?;
    Some(rest[..end].to_owned())
}

fn json_i64_field(object: &str, key: &str) -> Option<i64> {
    json_number_token(object, key)?.parse().ok()
}

fn json_f32_field(object: &str, key: &str) -> Option<f32> {
    json_number_token(object, key)?.parse().ok()
}

fn json_number_token<'a>(object: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("\"{key}\"");
    let rest = object.split_once(&needle)?.1;
    let rest = rest.trim_start_matches(|c: char| c == ':' || c.is_whitespace());
    let end = rest
        .find(|c: char| {
            !(c.is_ascii_digit() || c == '-' || c == '+' || c == '.' || c == 'e' || c == 'E')
        })
        .unwrap_or(rest.len());
    let token = rest[..end].trim();
    if token.is_empty() {
        None
    } else {
        Some(token)
    }
}

/// The items of an array under `key`, between its brackets.
fn json_array_field<'a>(object: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("\"{key}\":");
    let rest = object.split_once(&needle)?.1;
    let rest = rest.trim_start().strip_prefix('[')?;
    let end = rest.find(']')?;
    Some(&rest[..end])
}

fn json_string_array_field(object: &str, key: &str) -> Option<Vec<String>> {
    let items = json_array_field(object, key)?;
    if items.trim().is_empty() {
        return Some(Vec::new());
    }
    Some(
        items
            .split(',')
            .map(|item| item.trim().trim_matches('"').to_owned())
            .collect(),
    )
}

fn json_i64_array_field(object: &str, key: &str) -> Option<Vec<i64>> {
    let items = json_array_field(object, key)?;
    if items.trim().is_empty() {
        return Some(Vec::new());
    }
    items
        .split(',')
        .map(|item| item.trim().parse::<i64>())
        .collect::<Result<Vec<i64>, _>>()
        .ok()
}

fn json_f32_array_field(object: &str, key: &str) -> Option<Vec<f32>> {
    let items = json_array_field(object, key)?;
    if items.trim().is_empty() {
        return Some(Vec::new());
    }
    items
        .split(',')
        .map(|item| item.trim().parse::<f32>())
        .collect::<Result<Vec<f32>, _>>()
        .ok()
        .filter(|values| values.iter().all(|value| value.is_finite()))
}

#[cfg(test)]
mod graph_json_tests {
    use super::parse_graph_json;
    use voxel_core::generators::graph::function::{GraphFunction, NoFunctions};
    use voxel_core::generators::graph::{graph_to_json, lower_everything, GraphPort, NodeKind};
    use voxel_core::generators::spot_noise::SpotNoise;

    /// The text a graph has once it went through the main function of a
    /// generator, as `get_graph_json` writes it after `set_graph_json` read it.
    fn through_main_function(text: &str) -> String {
        let graph = parse_graph_json(text).expect("the interchange reads");
        let function = GraphFunction::from_legacy_graph(&graph).expect("the graph converts");
        graph_to_json(&lower_everything(&function, &NoFunctions).expect("the graph lowers"))
    }

    fn sample(graph: &voxel_core::generators::graph::Graph, x: f32, y: f32, z: f32) -> f32 {
        let compiled = voxel_core::generators::graph::CompiledGraph::compile(graph).unwrap();
        let mut scratch = voxel_core::generators::graph::CompiledScratch::new();
        super::sample_compiled_sdf(&compiled, x, y, z, &mut scratch)
    }

    /// Whether two interchange texts hold graphs that make the same thing.
    /// The main function writes its nodes in the order they feed the outputs,
    /// which is not the order they were written in.
    fn same_values(first: &str, second: &str) -> bool {
        let first = parse_graph_json(first).expect("the first reads");
        let second = parse_graph_json(second).expect("the second reads");
        if first.nodes().len() != second.nodes().len() {
            return false;
        }
        [
            (0.0f32, 0.0f32, 0.0f32),
            (1.0, 2.0, 3.0),
            (-4.0, 0.5, 2.0),
            (10.0, -10.0, 7.0),
            (0.75, 9.0, 9.0),
        ]
        .iter()
        .all(|&(x, y, z)| (sample(&first, x, y, z) - sample(&second, x, y, z)).abs() < 1e-5)
    }

    #[test]
    fn graph_json_round_trips_through_the_main_function() {
        let text = r#"{"nodes":[
            {"id":0,"kind":"InputX"},
            {"id":1,"kind":"InputY"},
            {"id":2,"kind":"InputZ"},
            {"id":3,"kind":"Constant","value":2.5},
            {"id":4,"kind":"Add","a":0,"b":3},
            {"id":5,"kind":"Expression","a":4,"b":1,"c":2,"expr":"x + y * z"},
            {"id":6,"kind":"SdfSphere","a":5,"b":1,"c":2},
            {"id":7,"kind":"ImageRepeat","a":0,"b":1,"value":0.75,"value2":1},
            {"id":8,"kind":"Min","a":6,"b":7},
            {"id":9,"kind":"OutputSdf","a":8}
        ]}"#;
        let again = through_main_function(text);
        assert!(same_values(text, &again), "{again}");
        // A second pass changes nothing more.
        assert_eq!(through_main_function(&again), again);

        // The brush a tool uses: a unit sphere unioned with the SDF it reads.
        let brush = r#"{"nodes":[{"id":0,"kind":"InputSdf"},{"id":1,"kind":"InputX"},{"id":2,"kind":"InputY"},{"id":3,"kind":"InputZ"},{"id":4,"kind":"Constant","value":1},{"id":5,"kind":"SdfSphere","a":1,"b":2,"c":3,"d":4},{"id":6,"kind":"Min","a":0,"b":5},{"id":7,"kind":"OutputSdf","a":6}]}"#;
        assert!(same_values(brush, &through_main_function(brush)));

        // The first model's defaults hold: a sphere with no wire to its radius
        // has radius 1, and nothing auto-connects.
        let unit = r#"{"nodes":[{"id":0,"kind":"InputX"},{"id":1,"kind":"InputY"},{"id":2,"kind":"InputZ"},{"id":3,"kind":"SdfSphere","a":0,"b":1,"c":2},{"id":4,"kind":"OutputSdf","a":3}]}"#;
        let graph = parse_graph_json(unit).unwrap();
        let lowered = lower_everything(
            &GraphFunction::from_legacy_graph(&graph).unwrap(),
            &NoFunctions,
        )
        .unwrap();
        assert!((sample(&lowered, 0.0, 0.0, 0.0) + 1.0).abs() < 1e-5);
        // An output nothing feeds gives zero, not y: the first model has no auto-connect.
        let loose = r#"{"nodes":[{"kind":"OutputSdf"}]}"#;
        let graph = parse_graph_json(loose).unwrap();
        let lowered = lower_everything(
            &GraphFunction::from_legacy_graph(&graph).unwrap(),
            &NoFunctions,
        )
        .unwrap();
        assert_eq!(sample(&lowered, 3.0, 5.0, 7.0), 0.0);
    }

    #[test]
    fn graph_json_reads_two_values_and_named_expression_inputs() {
        // A smoothstep keeps both edges, an image its fill and filter, an
        // expression the inputs its names bind to.
        let text = r#"{"nodes":[{"id":0,"kind":"InputX"},{"id":1,"kind":"Constant","value":4},{"id":2,"kind":"Smoothstep","a":0,"value":1.5,"value2":4.25},{"id":3,"kind":"Powi","a":2,"value":3},{"id":4,"kind":"Expression","a":1,"b":3,"c":-1,"d":-1,"expr":"u + v","vars":["u","v"],"ports":[1,3]},{"id":5,"kind":"OutputSdf","a":4}]}"#;
        let graph = parse_graph_json(text).expect("the interchange reads");
        assert!(matches!(
            graph.nodes()[2].kind,
            NodeKind::Smoothstep { edge0, edge1, .. } if edge0 == 1.5 && edge1 == 4.25
        ));
        assert!(matches!(
            &graph.nodes()[4].kind,
            NodeKind::ExpressionInputs { inputs, .. }
                if inputs.len() == 2 && inputs[0] == Some(GraphPort::new(1))
        ));
        let again = through_main_function(text);
        assert!(same_values(text, &again), "{again}");
        assert!(
            again.contains("\"ports\":[0,3],\"vars\":[\"u\",\"v\"]"),
            "{again}"
        );
        // The seed of a spots node travels as `ints`, its cell size as
        // `value` and its jitter as `value2`.
        let spots = r#"{"nodes":[{"id":0,"kind":"InputX"},{"id":1,"kind":"InputZ"},{"id":2,"kind":"Spots2D","a":0,"b":1,"value":16,"value2":0.5,"ints":[7]},{"id":3,"kind":"OutputSdf","a":2}]}"#;
        let graph = parse_graph_json(spots).expect("the interchange reads");
        assert!(matches!(
            &graph.nodes()[2].kind,
            NodeKind::Spot2D { spot, .. }
                if *spot == SpotNoise::new(7, 16.0, 0.5).unwrap()
        ));
        let again = through_main_function(spots);
        assert!(same_values(spots, &again), "{again}");
        assert!(again.contains("\"ints\":[7]"), "{again}");
        // A refused cell size is an error, and so is an unknown kind.
        assert!(parse_graph_json(r#"{"nodes":[{"kind":"Spots3D","value":-2}]}"#).is_err());
        assert!(parse_graph_json(r#"{"nodes":[{"kind":"Nope"}]}"#).is_err());
        assert_eq!(through_main_function(&again), again);
        // A name that is no identifier, or more names than ports, is refused.
        assert!(parse_graph_json(
            r#"{"nodes":[{"kind":"Expression","expr":"u","vars":["2u"],"ports":[0]}]}"#
        )
        .is_err());
        assert!(parse_graph_json(
            r#"{"nodes":[{"kind":"Expression","expr":"u + v","vars":["u","v"],"ports":[0]}]}"#
        )
        .is_err());
        assert!(parse_graph_json(r#"{"nodes":[{"kind":"Nope"}]}"#).is_err());
    }

    #[test]
    fn gradient_nodes_round_trip_with_their_warp() {
        use voxel_core::generators::graph::runtime::WarpAxis;
        use voxel_core::generators::noise::WarpConfig;
        let gradient = r#"{"nodes":[{"id":0,"kind":"InputX"},{"id":1,"kind":"InputZ"},{"id":2,"kind":"NoiseGradient2D","a":0,"b":1,"ints":[1,1,7,2,3,0],"floats":[0.05,30,2.5,0.4]},{"id":3,"kind":"OutputSdf","a":2}]}"#;
        let graph = parse_graph_json(gradient).expect("the interchange reads");
        let Some(NodeKind::NoiseGradient2D { axis, warp, .. }) =
            graph.nodes().iter().find_map(|node| match &node.kind {
                kind @ NodeKind::NoiseGradient2D { .. } => Some(kind),
                _ => None,
            })
        else {
            panic!("no gradient node: {:?}", graph.nodes());
        };
        // The axis, and every setting of the warp.
        assert_eq!(*axis, WarpAxis::Y);
        assert_eq!(
            **warp,
            WarpConfig {
                noise_type: Some(voxel_core::fastnoise_lite::DomainWarpType::OpenSimplex2Reduced),
                seed: Some(7),
                frequency: Some(0.05),
                amplitude: Some(30.0),
                fractal_type: Some(voxel_core::fastnoise_lite::FractalType::Ridged),
                fractal_octaves: Some(3),
                fractal_lacunarity: Some(2.5),
                fractal_gain: Some(0.4),
                rotation_type_3d: Some(voxel_core::fastnoise_lite::RotationType3D::None),
            }
        );
        // Through the main function of a generator: one gradient node, on the
        // output it gives, with everything it had.
        let again = through_main_function(gradient);
        assert!(same_values(gradient, &again), "{again}");
        assert_eq!(through_main_function(&again), again);
        // In 3D, a warp that leaves settings out keeps the library's defaults.
        let three = r#"{"nodes":[{"kind":"NoiseGradient3D","ints":[2,2,-4,5,2,2],"floats":[0.5,12,3,0.25]}]}"#;
        let graph = parse_graph_json(three).expect("the interchange reads");
        assert!(graph.nodes().iter().any(|node| matches!(
            &node.kind,
            NodeKind::NoiseGradient3D { axis: WarpAxis::Z, warp, .. }
                if warp.seed == Some(-4) && warp.amplitude == Some(12.0)
        )));
        // No axis, or a number that is not one: refused.
        assert!(parse_graph_json(r#"{"nodes":[{"kind":"NoiseGradient2D"}]}"#).is_err());
        assert!(parse_graph_json(
            r#"{"nodes":[{"kind":"NoiseGradient2D","ints":[7,0,0,0,1,0],"floats":[0.1,1,2,0.5]}]}"#
        )
        .is_err());
        // A number that is not one leaves its setting to the library, as a
        // seed that is not one leaves the spots node's.
        let loose = parse_graph_json(
            r#"{"nodes":[{"kind":"NoiseGradient3D","ints":[0,0,0,0,1,0],"floats":[NaN,1,2,0.5]}]}"#,
        )
        .expect("the interchange reads");
        assert!(loose.nodes().iter().any(|node| matches!(
            &node.kind,
            NodeKind::NoiseGradient3D { warp, .. } if warp.frequency.is_none() && warp.amplitude.is_none()
        )));
    }
}

#[cfg(test)]
mod graph_generator_tests {
    use super::{
        graph_compile_error_report, graph_debug_analyze_range,
        graph_measure_microseconds_per_voxel, graph_raycast_sdf_approx, sample_compiled_sdf,
        validate_graph_finite_float, waves_preset_graph, VoxelGeneratorGraphGD,
    };
    use voxel_core::generators::graph::function::{GraphFunction, NoFunctions};
    use voxel_core::generators::graph::{
        lower_everything, CompiledGraph, CompiledScratch, Graph, GraphNode, GraphPort, NodeKind,
        TopoError,
    };

    /// Sphere SDF of radius `radius` centred at the origin, fed by the world
    /// coordinate inputs.
    fn sphere_graph(radius: f32) -> Graph {
        let mut graph = Graph::new();
        let nx = graph.push(NodeKind::InputX);
        let ny = graph.push(NodeKind::InputY);
        let nz = graph.push(NodeKind::InputZ);
        let nr = graph.push(NodeKind::Constant(radius));
        let sphere = graph.push(NodeKind::SdfSphere {
            x: Some(GraphPort::new(nx)),
            y: Some(GraphPort::new(ny)),
            z: Some(GraphPort::new(nz)),
            radius: Some(GraphPort::new(nr)),
        });
        graph.push(NodeKind::OutputSdf {
            a: Some(GraphPort::new(sphere)),
        });
        graph
    }

    #[test]
    fn generator_graph_compile_report_maps_topology_errors_to_node_ids() {
        // A valid graph reports success through compile(), not the error map.
        assert!(CompiledGraph::compile(&sphere_graph(10.0)).is_ok());

        // Dangling port: node 0 reads from a node that does not exist (id 99).
        let mut dangling = Graph::new();
        dangling.push(NodeKind::Add {
            a: Some(GraphPort::new(99)),
            b: None,
        });
        let error = CompiledGraph::compile(&dangling).unwrap_err();
        assert_eq!(error, TopoError::DanglingPort(99));
        let (node_id, message) = graph_compile_error_report(&error);
        assert_eq!(node_id, 99, "dangling port should blame its node");
        // {id} in the message is the missing *referenced* node, so the text
        // must describe it as referenced-not-existing (node 0 is the node
        // holding the input; 99 is the one that does not exist).
        assert_eq!(message, "an input references node 99, which does not exist");

        // Cycle: nodes 1 and 2 reference each other; no single node is to
        // blame, so the pinned report uses -1.
        let mut cyclic = Graph::new();
        cyclic.add_node(GraphNode::new(
            1,
            NodeKind::Add {
                a: Some(GraphPort::new(2)),
                b: None,
            },
        ));
        cyclic.add_node(GraphNode::new(
            2,
            NodeKind::Add {
                a: Some(GraphPort::new(1)),
                b: None,
            },
        ));
        let error = CompiledGraph::compile(&cyclic).unwrap_err();
        assert_eq!(error, TopoError::Cycle);
        let (node_id, message) = graph_compile_error_report(&error);
        assert_eq!(node_id, -1, "cycle has no single offending node");
        assert!(!message.is_empty());
    }

    #[test]
    fn generator_graph_raycast_sdf_approx_hits_sphere_within_stride() {
        let graph = sphere_graph(10.0);
        // Straight through the sphere centre: the surface is at distance 20.
        let hit = graph_raycast_sdf_approx(&graph, [0.0, 0.0, -30.0], [0.0, 0.0, 30.0], 1.0)
            .expect("valid input");
        let distance = hit.expect("ray through the sphere must hit");
        assert!(
            (distance - 20.0).abs() <= 1.0,
            "hit distance {distance} should be within one stride of 20"
        );

        // Ray starting inside: immediate hit at distance 0.
        let inside = graph_raycast_sdf_approx(&graph, [0.0, 0.0, 0.0], [0.0, 0.0, 30.0], 1.0)
            .expect("valid input")
            .expect("ray starting inside must hit");
        assert_eq!(inside, 0.0);

        // Parallel ray that never enters the sphere: miss → Ok(None).
        let miss = graph_raycast_sdf_approx(&graph, [0.0, 0.0, 30.0], [0.0, 0.0, 60.0], 1.0)
            .expect("valid input");
        assert!(miss.is_none(), "ray outside the sphere must miss");

        // Invalid input: zero stride, zero-length ray, non-finite endpoints.
        assert!(
            graph_raycast_sdf_approx(&graph, [0.0, 0.0, -30.0], [0.0, 0.0, 30.0], 0.0).is_err()
        );
        assert!(
            graph_raycast_sdf_approx(&graph, [1.0, 1.0, 1.0], [1.0, 1.0, 1.0], 1.0).is_err(),
            "zero-length ray must be rejected"
        );
        assert!(
            graph_raycast_sdf_approx(&graph, [f32::NAN, 0.0, -30.0], [0.0, 0.0, 30.0], 1.0)
                .is_err()
        );
    }

    #[test]
    fn generator_graph_debug_analyze_range_returns_constant_interval() {
        // Constant(2) → OutputSdf: the interval is exactly (2, 2) everywhere.
        let mut constant = Graph::new();
        let two = constant.push(NodeKind::Constant(2.0));
        constant.push(NodeKind::OutputSdf {
            a: Some(GraphPort::new(two)),
        });
        let (min, max) = graph_debug_analyze_range(&constant, [-1.0, -1.0, -1.0], [1.0, 1.0, 1.0])
            .expect("constant graph analyses");
        assert_eq!((min, max), (2.0, 2.0));

        // Plane y = 0 straddling a box that crosses zero: min < 0 < max.
        let mut plane = Graph::new();
        let ny = plane.push(NodeKind::InputY);
        let zero = plane.push(NodeKind::Constant(0.0));
        let sdf = plane.push(NodeKind::SdfPlane {
            y: Some(GraphPort::new(ny)),
            height: Some(GraphPort::new(zero)),
        });
        plane.push(NodeKind::OutputSdf {
            a: Some(GraphPort::new(sdf)),
        });
        let (min, max) = graph_debug_analyze_range(&plane, [-5.0, -5.0, -5.0], [5.0, 5.0, 5.0])
            .expect("plane graph analyses");
        assert!(min < 0.0, "plane over a straddling box must reach negative");
        assert!(max > 0.0, "plane over a straddling box must reach positive");

        // Non-finite corners are rejected.
        assert!(
            graph_debug_analyze_range(&plane, [f32::INFINITY, 0.0, 0.0], [1.0, 1.0, 1.0]).is_err()
        );
    }

    #[test]
    fn generator_graph_waves_preset_compiles_and_produces_wavy_sdf() {
        let graph = waves_preset_graph();
        let compiled = CompiledGraph::compile(&graph).expect("waves preset compiles");
        let mut scratch = CompiledScratch::new();
        // Preset: sdf = sin(0.1 * x) + cos(0.1 * z).
        let cases = [
            (0.0f32, 0.0f32, 0.0f32),
            (10.0, 0.0, 0.0),
            (0.0, 42.0, 10.0),
            (25.0, -7.0, 40.0),
        ];
        for (x, y, z) in cases {
            let expected = (0.1 * x).sin() + (0.1 * z).cos();
            let actual = sample_compiled_sdf(&compiled, x, y, z, &mut scratch);
            assert!(
                (actual - expected).abs() < 1e-5,
                "sdf at ({x},{y},{z}): {actual} vs {expected}"
            );
        }
        // The output must actually vary along X and Z (it is wavy, not flat),
        // and must be independent of Y.
        let flat = sample_compiled_sdf(&compiled, 0.0, 3.0, 0.0, &mut scratch);
        assert!((sample_compiled_sdf(&compiled, 15.0, 3.0, 0.0, &mut scratch) - flat).abs() > 0.1);
        assert!((sample_compiled_sdf(&compiled, 0.0, 3.0, 15.0, &mut scratch) - flat).abs() > 0.1);
        assert!(
            (sample_compiled_sdf(&compiled, 7.0, 3.0, 9.0, &mut scratch)
                - sample_compiled_sdf(&compiled, 7.0, -8.0, 9.0, &mut scratch))
            .abs()
                < 1e-6
        );
    }

    #[test]
    fn generator_graph_waves_preset_goes_through_the_main_function() {
        // The preset is loaded into the generator's main function, and lowered
        // from there: what it makes is what the first model made.
        let function =
            GraphFunction::from_legacy_graph(&waves_preset_graph()).expect("the preset converts");
        let graph = lower_everything(&function, &NoFunctions).expect("the preset lowers");
        let compiled = CompiledGraph::compile(&graph).expect("waves preset compiles");
        let mut scratch = CompiledScratch::new();
        for (x, y, z) in [
            (0.0f32, 0.0f32, 0.0f32),
            (10.0, 0.0, 0.0),
            (0.0, 42.0, 10.0),
            (25.0, -7.0, 40.0),
        ] {
            let expected = (0.1 * x).sin() + (0.1 * z).cos();
            let actual = sample_compiled_sdf(&compiled, x, y, z, &mut scratch);
            assert!(
                (actual - expected).abs() < 1e-5,
                "sdf at ({x},{y},{z}): {actual} vs {expected}"
            );
        }
    }

    #[test]
    fn generator_graph_texture_mode_constants_match_pinned_values() {
        use voxel_core::generators::graph::TextureMode;
        assert_eq!(VoxelGeneratorGraphGD::TEXTURE_MODE_MIXEL4, 0);
        assert_eq!(VoxelGeneratorGraphGD::TEXTURE_MODE_SINGLE, 1);
        // The texture mode is one of exactly those two values.
        assert_eq!(TextureMode::from_value(0), Some(TextureMode::Mixel4));
        assert_eq!(TextureMode::from_value(1), Some(TextureMode::Single));
        assert_eq!(TextureMode::from_value(2), None);
        assert_eq!(TextureMode::from_value(-1), None);
    }

    #[test]
    fn generator_graph_property_round_trips() {
        // sdf_clip_threshold: any finite real.
        assert_eq!(validate_graph_finite_float(1.5), Ok(1.5));
        assert_eq!(validate_graph_finite_float(-3.0), Ok(-3.0));
        assert!(validate_graph_finite_float(f32::NAN).is_err());
        assert!(validate_graph_finite_float(f32::INFINITY).is_err());

        // The timing helper returns a positive value for a usable graph and
        // -1.0 for one without an SDF output.
        let waves = waves_preset_graph();
        let slice_mode = graph_measure_microseconds_per_voxel(&waves, false);
        assert!(
            slice_mode >= 0.0 && slice_mode.is_finite(),
            "slice timing should be a finite non-negative float, got {slice_mode}"
        );
        let singular_mode = graph_measure_microseconds_per_voxel(&waves, true);
        assert!(
            singular_mode >= 0.0 && singular_mode.is_finite(),
            "singular timing should be a finite non-negative float, got {singular_mode}"
        );
        let mut no_output = Graph::new();
        no_output.push(NodeKind::InputX);
        assert_eq!(
            graph_measure_microseconds_per_voxel(&no_output, false),
            -1.0
        );
        assert_eq!(graph_measure_microseconds_per_voxel(&no_output, true), -1.0);
    }
}
