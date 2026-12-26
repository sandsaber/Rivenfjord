//! `voxel-gdext` — Godot 4 GDExtension bindings for the Rust voxel engine.
//!
//! This crate is the **thin binding layer**: the only place that depends on the
//! `godot` crate and exposes `#[func]`/`#[base]`/`#[signal]` symbols to GDScript.
//! All engine-agnostic logic lives in [`voxel_core`]; this crate wraps it into
//! Godot classes.
//!
//! ## Loading in Godot
//! Build the `.so`/`.dylib`/`.dll`, then add a `.gdextension` file pointing at
//! it (see `rust/voxel-gdext/voxel_gdext.gdextension.in`). Restart the editor.

mod blocky_model;
mod blocky_types;
// The logic of `build.rs`, shared with it through a `#[path]` include there
// and unit-tested here: this module compiles into the library only in test
// builds.
#[cfg(test)]
mod build_git;
mod cave;
mod crowd_grid;
mod debris_budget;
mod debug_draw;
mod destruction;
mod edit_journal;
mod editor;
mod editor_data;
mod engine;
mod generators;
mod grains;
mod graph_function;
mod graph_generator;
mod hybrid;
mod instance_library;
mod instancer;
mod instancer_body;
mod lod_terrain;
mod mesh_sdf;
mod meshers;
mod mine_levels;
mod mine_stream;
mod modifiers;
mod multipass;
mod noise;
mod queries;
#[cfg(feature = "script-callbacks")]
mod script_callbacks;
mod serialization;
mod staged_saves;
mod streams;
mod surface_scheduler;
mod terrain;
mod timber;
mod vox_loader;
mod voxel_buffer;
mod voxel_tool;
mod wet_deck;

use godot::init::{gdextension, ExtensionLibrary, InitStage};
use godot::obj::Singleton;
use godot::prelude::{Gd, IObject};

/// The GDExtension entry point. Exactly one `ExtensionLibrary` impl per library;
/// `#[gdextension]` generates the four FFI symbols Godot looks for.
///
/// The extension prints nothing on its own, only errors: a game's console is
/// the game's.
struct VoxelGdExt;

/// Registers a `VoxelEngine` as the engine's singleton, as the module of
/// upstream does, so that a script writes `VoxelEngine.get_stats()` for it.
/// The engine keeps a bare pointer: the instance is freed when it goes.
fn register_engine_singleton() {
    let mut engine = godot::classes::Engine::singleton();
    // Asking for a name the engine does not hold is an error it logs.
    if engine.has_singleton("VoxelEngine") {
        if let Some(instance) = engine.get_singleton("VoxelEngine") {
            engine.unregister_singleton("VoxelEngine");
            instance.free();
        }
    }
    let instance: Gd<godot::classes::Object> =
        Gd::from_init_fn(engine::VoxelEngineGD::init).upcast();
    engine.register_singleton("VoxelEngine", &instance);
}

fn unregister_engine_singleton() {
    let mut engine = godot::classes::Engine::singleton();
    if engine.has_singleton("VoxelEngine") {
        if let Some(instance) = engine.get_singleton("VoxelEngine") {
            engine.unregister_singleton("VoxelEngine");
            instance.free();
        }
    }
}

#[gdextension]
unsafe impl ExtensionLibrary for VoxelGdExt {
    /// The singleton is made once the scene is there to use it, as upstream's
    /// is, and freed with it.
    fn on_stage_init(stage: InitStage) {
        if stage == InitStage::Scene {
            register_engine_singleton();
        }
    }

    /// With the scene go the scripts the paging threads kept calling, then
    /// the singleton.
    fn on_stage_deinit(stage: InitStage) {
        if stage == InitStage::Scene {
            // Script generators and streams outlive, on the main thread, the
            // engine objects that call them from the paging threads (see
            // `script_callbacks`).
            #[cfg(feature = "script-callbacks")]
            script_callbacks::release_kept();
            destruction::shutdown();
            unregister_engine_singleton();
        }
    }

    fn on_main_loop_frame() {
        terrain::poll_terrain_io();
        #[cfg(feature = "script-callbacks")]
        script_callbacks::release_kept();
    }
}
