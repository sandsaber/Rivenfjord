extends "res://addons/rivenfjord/fracture.gd"
## Keep a single authored rock intact until an excavation removes its last
## terrain contact. Call after preparation and after nearby terrain edits.
var _anchored := false


## Returns remaining anchors, or -1 while waiting for terrain or capacity.
## Zero on a rock that never touched the terrain leaves it in place.
func check_excavation() -> int:
	if not ground or is_busy() or not volume or not volume.is_ready() or solid_count() == 0:
		return -1
	var terrain := ground.get_ref() as VoxelLodTerrain
	if not terrain:
		return -1
	var local := terrain.global_transform.affine_inverse() * global_transform
	var probe: RivenVolume = volume.fork_edit()
	if not probe or not probe.stage_ground(terrain, local):
		return -1
	var count := probe.ground_anchors(terrain)
	if count > 0:
		_anchored = true
	elif count == 0 and _anchored:
		if not debris_pool or debris_pool.available_count() < 1 or max_fragments < 1:
			return -1
		if not release_supports():
			return -1
	return count


func _dispatch(faces: int) -> bool:
	# A second excavation or backfill can arrive during an asynchronous
	# handoff. Recheck on retries before the ordinary support split runs.
	if _release_once and _ground_input:
		var terrain := ground.get_ref() as VoxelLodTerrain
		if not terrain or volume.ground_anchors(terrain) != 0:
			return _abort("Rock regained ground contact", false)
	return super._dispatch(faces)
