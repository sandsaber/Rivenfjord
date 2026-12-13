#[path = "common/allocations.rs"]
mod allocations;

use std::sync::Arc;
use voxel_core::engine::StreamingDependency;
use voxel_core::math::Vector3i;
use voxel_core::storage::VoxelBuffer;
use voxel_core::streams::{MemoryStream, SaveBlockDataTask, VoxelStream};

#[test]
fn persistence_terminal_take_allocates_nothing() {
    let stream: Arc<dyn VoxelStream> = Arc::new(MemoryStream::new());
    let mut task = SaveBlockDataTask::new_voxels_with_generation_at_revision(
        Vector3i::new(1, 2, 3),
        0,
        VoxelBuffer::with_size(Vector3i::splat(2)),
        StreamingDependency::new(stream),
        None,
        0,
        77,
    );

    let (terminal, calls, bytes) = allocations::measure(|| task.take_terminal());

    assert!(terminal.is_some());
    assert_eq!((calls, bytes), (0, 0));
}
