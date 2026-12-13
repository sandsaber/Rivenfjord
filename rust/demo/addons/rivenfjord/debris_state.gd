extends RefCounted
## Transport values use plain JSON arrays. Native deltas carry their own
## grid dimensions, format version and source identity checks.


static func valid_pose(pose: Transform3D) -> bool:
	return pose.is_finite() and pose.basis.determinant() > 0.0 \
		and pose.basis.is_equal_approx(pose.basis.orthonormalized())


static func _numbers(data: Variant, count: int) -> bool:
	if not data is Array or data.size() != count:
		return false
	for value in data:
		if not (value is float or value is int) or not is_finite(value):
			return false
	return true


static func _v(data: Array, i: int = 0) -> Vector3:
	return Vector3(data[i], data[i + 1], data[i + 2])


static func decode(entry: Variant, resolver: Callable) -> Dictionary:
	if not entry is Dictionary or entry.get("version") != 1 or not resolver.is_valid():
		return {}
	if not entry.get("source_id") is String or not entry.get("delta") is String \
			or entry.delta.is_empty() or entry.delta.length() > 64 * 1024 * 1024:
		return {}
	if not _numbers(entry.get("pose"), 12) or not _numbers(entry.get("linear"), 3) \
			or not _numbers(entry.get("angular"), 3) or not entry.get("sleeping") is bool \
			or not _numbers([entry.get("remaining"), entry.get("paint")], 2):
		return {}
	var pose := Transform3D(Basis(_v(entry.pose), _v(entry.pose, 3), _v(entry.pose, 6)), _v(entry.pose, 9))
	var linear := _v(entry.linear)
	var angular := _v(entry.angular)
	if not valid_pose(pose) or not linear.is_finite() or not angular.is_finite() \
			or entry.remaining < 0 or entry.paint < 1 or entry.paint > 6 or entry.paint != int(entry.paint):
		return {}
	var source = resolver.call(entry.source_id)
	if not source is Dictionary or not source.get("volume") is Object \
			or not source.volume.is_class("RivenVolume") or not source.volume.is_ready() \
			or not source.get("materials") is Callable or not source.materials.is_valid() \
			or not source.get("layer") is int or source.layer < 0 or source.layer > 0xffffffff:
		return {}
	var delta := Marshalls.base64_to_raw(entry.delta)
	if delta.is_empty():
		return {}
	var field = source.volume.fork_delta(delta)
	if not field or field.solid_count() == 0 or not field.rebuild(false, -1, 0, 0, []) \
			or field.poll() != 1 or field.tiles_left() == 0:
		return {}
	return {"volume": field, "pose": pose, "materials": source.materials, "layer": source.layer,
		"source_id": entry.source_id, "remaining": entry.remaining, "paint": int(entry.paint),
		"linear": linear, "angular": angular, "sleeping": entry.sleeping}
