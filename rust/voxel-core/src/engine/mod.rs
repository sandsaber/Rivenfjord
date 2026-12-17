//! Engine-level helpers shared by terrain streaming systems.

pub mod meshing_dependency;
pub mod priority_dependency;
pub mod streaming_dependency;
pub mod thread_count;
pub mod voxel_engine;

pub use meshing_dependency::MeshingDependency;
pub use priority_dependency::{PriorityDependency, PriorityEvaluation, PriorityViewersData};
pub use streaming_dependency::StreamingDependency;
pub use thread_count::{
    automatic_thread_count, hardware_threads, set_thread_count, set_thread_count_value,
    thread_count, thread_count_for_hardware,
};
pub use voxel_engine::{ViewerDistances, ViewerId, VolumeId, VoxelEngine};
