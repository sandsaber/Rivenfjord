//! The mesh an edit asked for is applied ahead of what the stream brings,
//! inside the budget in meshes: a player waits for an edit and for no block
//! of the stream.

use super::threaded_update::{generated_core, tick, viewer};
use super::*;

/// How many results of the stream wait ahead of the edit's.
const STREAMING: usize = 20;

fn is_edit_result(completion: &DurableCompletion) -> bool {
    matches!(completion, DurableCompletion::MeshFinished { output, .. } if output.upload().edited())
}

fn mesh_events(events: &[VoxelTerrainEvent]) -> Vec<&VoxelTerrainEvent> {
    events
        .iter()
        .filter(|event| {
            matches!(
                event,
                VoxelTerrainEvent::MeshBlockEntered(_)
                    | VoxelTerrainEvent::MeshBlockUpdated(_)
                    | VoxelTerrainEvent::MeshBlockBecameEmpty(_)
            )
        })
        .collect()
}

/// A core whose viewed blocks all have their mesh, and in its durable inbox
/// the results of [`STREAMING`] requests of the stream and of one edit, the
/// edit's behind the others and none applied. Gives where the requests of
/// the stream were made and which mesh blocks the edit reached.
fn settled_with_waiting_results() -> (
    VoxelTerrainCore,
    Vec<MeshBlockLocation>,
    Vec<MeshBlockLocation>,
) {
    let mut core = generated_core();
    core.set_threaded_update_enabled(true).unwrap();
    for _ in 0..8 {
        tick(&mut core);
    }

    // One voxel in the middle of a mesh block of level 0: the edit reaches
    // that block and the coarser ones above it, and no other.
    let outcome = core
        .try_edit_voxel(42, Vector3i::splat(8), ChannelId::Type.index())
        .unwrap()
        .unwrap();
    let edits = outcome.affected_mesh_blocks;
    assert!(edits.contains(&MeshBlockLocation::new(Vector3i::zero(), 0)));
    for location in &edits {
        assert!(
            core.mesh_maps[usize::from(location.lod_index)][&location.position_in_blocks]
                .edit_is_requested()
        );
    }

    // The stream asks twenty other blocks for their mesh again.
    let mut streaming = Vec::new();
    for lod in 0..core.mesh_maps.len() {
        let positions: Vec<_> = core.mesh_maps[lod].keys().copied().collect();
        for position in positions {
            if streaming.len() == STREAMING {
                break;
            }
            let location = MeshBlockLocation::new(position, lod as u8);
            let entry = &core.mesh_maps[lod][&position];
            if edits.contains(&location)
                || entry.requested_revision.is_none()
                || entry.requested_revision != entry.applied_revision
            {
                continue;
            }
            core.request_mesh_update(position, lod);
            assert!(!core.mesh_maps[lod][&position].edit_is_requested());
            streaming.push(location);
        }
    }
    assert_eq!(streaming.len(), STREAMING);

    // The tasks are made and finish without an update applying anything.
    core.enqueue_ready_mesh_block_tasks().unwrap();
    core.wait_for_pending_tasks();
    core.task_runner
        .try_drain_completed_into(&mut core.raw_completion_inbox)
        .unwrap();
    core.try_normalize_raw_completions().unwrap();
    let inbox = std::mem::take(&mut core.durable_completion_inbox);
    let (streamed, edited): (Vec<_>, Vec<_>) = inbox
        .into_iter()
        .partition(|completion| !is_edit_result(completion));
    let streamed_meshes = streamed
        .iter()
        .filter(|completion| {
            matches!(
                completion,
                DurableCompletion::MeshFinished { output, .. } if !output.dropped()
            )
        })
        .count();
    assert_eq!(streamed_meshes, STREAMING);
    assert_eq!(edited.len(), edits.len());
    core.durable_completion_inbox = streamed.into_iter().chain(edited).collect();
    assert!(core.event_outbox.is_empty());

    (core, streaming, edits)
}

fn applied(core: &VoxelTerrainCore, location: &MeshBlockLocation) -> Option<u64> {
    core.mesh_maps[usize::from(location.lod_index)][&location.position_in_blocks].applied_revision
}

fn requested(core: &VoxelTerrainCore, location: &MeshBlockLocation) -> Option<u64> {
    core.mesh_maps[usize::from(location.lod_index)][&location.position_in_blocks].requested_revision
}

#[test]
fn edit_completion_is_applied_before_streaming_completions() {
    let (mut core, streaming, edits) = settled_with_waiting_results();
    core.set_mesh_upload_budget(1);

    // The one slot of the update goes to the edit, wherever its result waits.
    let events = core.try_process(&[viewer()]).unwrap();
    let meshes = mesh_events(&events);
    assert_eq!(meshes.len(), 1, "a budget of one uploads one mesh");
    let mesh = mesh_event_upload(meshes[0]);
    assert!(mesh.edited());
    assert!(edits.contains(&mesh.key().location));
    assert_eq!(
        applied(&core, &mesh.key().location),
        Some(mesh.key().revision)
    );
    for location in &streaming {
        assert_ne!(applied(&core, location), requested(&core, location));
    }

    // Without a budget the rest of the edit comes first too, then the stream
    // in its order.
    core.set_mesh_upload_budget(0);
    let events = core.try_process(&[viewer()]).unwrap();
    let meshes = mesh_events(&events);
    assert_eq!(meshes.len(), STREAMING + edits.len() - 1);
    let first_of_the_stream = meshes
        .iter()
        .position(|event| !mesh_event_upload(event).edited())
        .unwrap();
    assert_eq!(first_of_the_stream, edits.len() - 1);
    for location in streaming.iter().chain(edits.iter()) {
        assert_eq!(applied(&core, location), requested(&core, location));
    }

    core.try_process(&[]).unwrap();
    core.shutdown_and_flush().unwrap();
}

#[test]
fn an_edit_result_is_applied_first_without_a_budget() {
    let (mut core, streaming, edits) = settled_with_waiting_results();

    let events = core.try_process(&[viewer()]).unwrap();
    let meshes = mesh_events(&events);
    assert_eq!(meshes.len(), STREAMING + edits.len());
    let first_of_the_stream = meshes
        .iter()
        .position(|event| !mesh_event_upload(event).edited())
        .unwrap();
    assert_eq!(first_of_the_stream, edits.len());
    for location in streaming.iter().chain(edits.iter()) {
        assert_eq!(applied(&core, location), requested(&core, location));
    }

    core.try_process(&[]).unwrap();
    core.shutdown_and_flush().unwrap();
}

#[test]
fn only_the_revision_an_edit_asked_for_comes_of_it() {
    let mut core = generated_core();
    core.set_threaded_update_enabled(true).unwrap();
    for _ in 0..8 {
        tick(&mut core);
    }
    let location = MeshBlockLocation::new(Vector3i::zero(), 0);
    let position = location.position_in_blocks;

    // An edit asks for a revision: that one is the edit's.
    core.try_edit_voxel(42, Vector3i::splat(8), ChannelId::Type.index())
        .unwrap()
        .unwrap();
    let edit_revision = mesh_entry(&core, position).requested_revision;
    assert!(mesh_entry(&core, position).edit_is_requested());

    // The stream asks for the block before a mesh of the edit is applied:
    // its revision replaces the edit's and does not come of it.
    core.request_mesh_update(position, 0);
    assert_ne!(
        mesh_entry(&core, position).requested_revision,
        edit_revision
    );
    assert!(!mesh_entry(&core, position).edit_is_requested());

    // Every mesh is applied: what the stream asks after is not the edit's.
    for _ in 0..8 {
        tick(&mut core);
    }
    assert_eq!(applied(&core, &location), requested(&core, &location));
    core.request_mesh_update(position, 0);
    assert!(!mesh_entry(&core, position).edit_is_requested());

    core.try_process(&[]).unwrap();
    core.shutdown_and_flush().unwrap();
}

fn mesh_entry(core: &VoxelTerrainCore, position: Vector3i) -> &MeshBlockEntry {
    &core.mesh_maps[0][&position]
}

#[test]
fn a_revision_asked_in_place_of_an_edits_is_the_edits_until_one_is_applied() {
    // Nothing was asked: what is asked is not an edit's.
    let mut entry = MeshBlockEntry {
        requested_revision: Some(3),
        ..MeshBlockEntry::default()
    };
    entry.replace_requested_revision(4);
    assert_eq!(entry.requested_revision, Some(4));
    assert!(!entry.edit_is_requested());

    // An edit asked for 5 and no mesh of it was applied: the revision asked
    // in its place is the edit's too.
    entry.requested_revision = Some(5);
    entry.edit_revision = Some(5);
    entry.replace_requested_revision(6);
    assert_eq!(entry.requested_revision, Some(6));
    assert!(entry.edit_is_requested());

    // A mesh of it was applied: what is asked after is not the edit's.
    entry.applied_revision = Some(6);
    entry.replace_requested_revision(7);
    assert_eq!(entry.requested_revision, Some(7));
    assert!(!entry.edit_is_requested());
}

/// Where an event of the results of the edit was reported, for the order the
/// gate of the scene keeps them in.
fn reported_edit_order(events: &[VoxelTerrainEvent], edits: &[MeshBlockLocation]) -> Vec<usize> {
    events
        .iter()
        .filter_map(|event| {
            let mesh = mesh_event_upload(event);
            mesh.edited().then(|| {
                edits
                    .iter()
                    .position(|location| *location == mesh.key().location)
                    .expect("an edit result the edit did not reach")
            })
        })
        .collect()
}

#[test]
fn a_stroke_is_reported_finest_block_first_whatever_the_workers_finished_first() {
    // One stroke reaches the finest block and the coarser ones above it, and
    // the workers may finish them in any order: the durable inbox here holds
    // the results of the edit coarsest first, as a race of the tasks makes
    // it. The scene keeps the order the events were reported in, and the
    // meshes of edits keep their order there, so which of them the workers
    // finished first would decide which of them the scene sees first. The
    // finest block comes first whatever they do: that is the one a player
    // waits for.
    let (mut core, _streaming, edits) = settled_with_waiting_results();
    let inbox = std::mem::take(&mut core.durable_completion_inbox);
    let (streamed, edited): (Vec<_>, Vec<_>) = inbox
        .into_iter()
        .partition(|completion| !is_edit_result(completion));
    assert_eq!(edited.len(), edits.len());
    let mut by_place: Vec<((u8, i32, i32, i32), DurableCompletion)> = edited
        .into_iter()
        .map(|completion| {
            let DurableCompletion::MeshFinished { output, .. } = &completion else {
                unreachable!("an edit result is a finished mesh")
            };
            let location = output.upload().key().location;
            (
                (
                    location.lod_index,
                    location.position_in_blocks.x,
                    location.position_in_blocks.y,
                    location.position_in_blocks.z,
                ),
                completion,
            )
        })
        .collect();
    by_place.sort_by_key(|(place, _)| *place);
    // The finest first is the sorted order; the inbox is staged coarsest
    // first, the reverse, so the race the test stages is the adverse one.
    let staged: Vec<_> = by_place
        .into_iter()
        .rev()
        .map(|(_, completion)| completion)
        .collect();
    core.durable_completion_inbox = streamed.into_iter().chain(staged).collect();

    let events = core.try_process(&[viewer()]).unwrap();
    let order = reported_edit_order(&events, &edits);
    let mut sorted = order.clone();
    sorted.sort_unstable();
    assert_eq!(
        order, sorted,
        "the finest block of the edit is reported first"
    );
    let mut seen = order.clone();
    seen.sort_unstable();
    assert_eq!(
        seen,
        (0..edits.len()).collect::<Vec<_>>(),
        "every block of the edit was reported once"
    );
    for location in &edits {
        assert_eq!(applied(&core, location), requested(&core, location));
    }

    core.try_process(&[]).unwrap();
    core.shutdown_and_flush().unwrap();
}
