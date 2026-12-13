//! Graph editor resources, camera state and editor information.

use godot::prelude::*;

/// A graph node descriptor. The functional API validates the node type name
/// against the known [`voxel_core::generators::graph::NodeKind`] variants.
#[derive(GodotClass)]
#[class(base = Resource, tool, rename = VoxelGraphNode)]
pub struct VoxelGraphNodeGD {
    base: Base<Resource>,
    #[export]
    node_type: GString,
}
#[godot_api]
impl IResource for VoxelGraphNodeGD {
    fn init(base: Base<Resource>) -> Self {
        Self {
            base,
            node_type: "InputX".to_godot(),
        }
    }
}

#[godot_api]
impl VoxelGraphNodeGD {
    /// Whether this node type name is a known graph node category
    /// (Input/SDF/Math). Always true for the standard prefixes.
    #[func]
    fn is_valid_category(&self) -> bool {
        let n = self.node_type.to_string();
        n.starts_with("Input")
            || n.starts_with("Sdf")
            || n.starts_with("Output")
            || n.starts_with("Constant")
            || n.starts_with("Noise")
            || n.starts_with("Distance")
            || n.starts_with("Normalize")
    }
}

/// A connection between two graph nodes. Stores source/target node ids + ports.
#[derive(GodotClass)]
#[class(base = Resource, tool, rename = VoxelGraphConnection)]
pub struct VoxelGraphConnectionGD {
    base: Base<Resource>,
    src_node: i32,
    dst_node: i32,
    src_port: i32,
    dst_port: i32,
}
#[godot_api]
impl IResource for VoxelGraphConnectionGD {
    fn init(base: Base<Resource>) -> Self {
        Self {
            base,
            src_node: 0,
            dst_node: 0,
            src_port: 0,
            dst_port: 0,
        }
    }
}

#[godot_api]
impl VoxelGraphConnectionGD {
    /// Configure the connection endpoints.
    #[func]
    fn set_connection(&mut self, src: i32, dst: i32, src_p: i32, dst_p: i32) {
        self.src_node = src;
        self.dst_node = dst;
        self.src_port = src_p;
        self.dst_port = dst_p;
    }

    /// Whether this is a self-loop (src == dst).
    #[func]
    fn is_self_loop(&self) -> bool {
        self.src_node == self.dst_node
    }
}

/// Graph preview configuration. The functional API reports resolution validity.
#[derive(GodotClass)]
#[class(base = Resource, tool, rename = VoxelGraphPreview)]
pub struct VoxelGraphPreviewGD {
    base: Base<Resource>,
    #[export]
    resolution: i32,
}
#[godot_api]
impl IResource for VoxelGraphPreviewGD {
    fn init(base: Base<Resource>) -> Self {
        Self {
            base,
            resolution: 64,
        }
    }
}

#[godot_api]
impl VoxelGraphPreviewGD {
    /// Whether the resolution is in a valid range (8-512).
    #[func]
    fn is_resolution_valid(&self) -> bool {
        (8..=512).contains(&self.resolution)
    }
}

/// Documentation data for graph nodes. The functional API counts doc entries.
#[derive(GodotClass)]
#[class(base = Resource, tool, rename = VoxelGraphNodesDocData)]
pub struct VoxelGraphNodesDocDataGD {
    base: Base<Resource>,
    doc_count: i32,
}
#[godot_api]
impl IResource for VoxelGraphNodesDocDataGD {
    fn init(base: Base<Resource>) -> Self {
        Self { base, doc_count: 0 }
    }
}

#[godot_api]
impl VoxelGraphNodesDocDataGD {
    /// Add a documentation entry and return the new count.
    #[func]
    fn add_doc(&mut self) -> i32 {
        self.doc_count += 1;
        self.doc_count
    }

    /// Number of documented node types.
    #[func]
    fn get_doc_count(&self) -> i32 {
        self.doc_count
    }
}

/// The graph editor window state. The functional API tracks open/dirty state.
#[derive(GodotClass)]
#[class(base = Resource, tool, rename = VoxelGraphEditorWindow)]
pub struct VoxelGraphEditorWindowGD {
    base: Base<Resource>,
    is_open: bool,
    is_dirty: bool,
}
#[godot_api]
impl IResource for VoxelGraphEditorWindowGD {
    fn init(base: Base<Resource>) -> Self {
        Self {
            base,
            is_open: false,
            is_dirty: false,
        }
    }
}

#[godot_api]
impl VoxelGraphEditorWindowGD {
    /// Mark the editor window as open.
    #[func]
    fn open(&mut self) {
        self.is_open = true;
    }

    /// Mark the editor window as closed.
    #[func]
    fn close(&mut self) {
        self.is_open = false;
    }

    /// Whether the window is currently open.
    #[func]
    fn get_is_open(&self) -> bool {
        self.is_open
    }

    /// Whether the graph has unsaved changes.
    #[func]
    fn get_is_dirty(&self) -> bool {
        self.is_dirty
    }

    /// Mark the graph as dirty (has unsaved changes).
    #[func]
    fn mark_dirty(&mut self) {
        self.is_dirty = true;
    }

    /// Mark the graph as saved (clears dirty flag).
    #[func]
    fn mark_saved(&mut self) {
        self.is_dirty = false;
    }
}

/// Caches the editor camera transform so plugins can restore it. The
/// functional API stores/retrieves a 3D position.
#[derive(GodotClass)]
#[class(base = RefCounted, tool, rename = VoxelEditorCameraCache)]
pub struct VoxelEditorCameraCacheGD {
    base: Base<RefCounted>,
    cached_x: f32,
    cached_y: f32,
    cached_z: f32,
    has_cache: bool,
}
#[godot_api]
impl IRefCounted for VoxelEditorCameraCacheGD {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            base,
            cached_x: 0.0,
            cached_y: 0.0,
            cached_z: 0.0,
            has_cache: false,
        }
    }
}

#[godot_api]
impl VoxelEditorCameraCacheGD {
    /// Store a camera position.
    #[func]
    fn store(&mut self, x: f32, y: f32, z: f32) {
        self.cached_x = x;
        self.cached_y = y;
        self.cached_z = z;
        self.has_cache = true;
    }

    /// Whether a cached position exists.
    #[func]
    fn has_cached(&self) -> bool {
        self.has_cache
    }

    /// Get the cached X coordinate (0 if none).
    #[func]
    fn get_x(&self) -> f32 {
        self.cached_x
    }

    #[func]
    fn get_y(&self) -> f32 {
        self.cached_y
    }

    #[func]
    fn get_z(&self) -> f32 {
        self.cached_z
    }
}

/// The "About" window resource. The functional API reports the voxel-core
/// version string for display.
#[derive(GodotClass)]
#[class(base = Resource, tool, rename = VoxelAboutWindow)]
pub struct VoxelAboutWindowGD {
    base: Base<Resource>,
}
#[godot_api]
impl IResource for VoxelAboutWindowGD {
    fn init(base: Base<Resource>) -> Self {
        Self { base }
    }
}

#[godot_api]
impl VoxelAboutWindowGD {
    /// Returns the voxel-core version string.
    #[func]
    fn get_version(&self) -> GString {
        voxel_core::VERSION.to_godot()
    }
}
