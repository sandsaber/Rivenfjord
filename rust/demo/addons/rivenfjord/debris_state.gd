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


static func _pose(values: Array) -> Transform3D:
	return Transform3D(Basis(_v(values), _v(values, 3), _v(values, 6)), _v(values, 9))


static func valid_record(entry: Variant) -> bool:
	if not entry is Dictionary or entry.get("version") != 1:
		return false
	var assembly = entry.get("assembly", "")
	if not assembly is String or assembly.length() > 20 \
			or (not assembly.is_empty() and not assembly.is_valid_int()):
		return false
	var depth = entry.get("generation", 0)
	if not (depth is float or depth is int) or not is_finite(depth) or depth < 0 or depth > 4 \
			or depth != int(depth) or not entry.get("spent", false) is bool:
		return false
	if not entry.get("source_id") is String or not entry.get("delta") is String \
			or not entry.get("impact_hull", false) is bool \
			or entry.delta.length() < 24 or entry.delta.length() > 64 * 1024 * 1024:
		return false
	if not _numbers(entry.get("pose"), 12) or not _numbers(entry.get("linear"), 3) \
			or not _numbers(entry.get("angular"), 3) or not entry.get("sleeping") is bool \
			or not _numbers([entry.get("remaining"), entry.get("paint")], 2):
		return false
	return valid_pose(_pose(entry.pose)) and _v(entry.linear).is_finite() and _v(entry.angular).is_finite() \
		and entry.remaining >= 0 and entry.paint >= 1 and entry.paint <= 6 and entry.paint == int(entry.paint)


static func decode(entry: Variant, resolver: Callable) -> Dictionary:
	if not resolver.is_valid() or not valid_record(entry):
		return {}
	var pose := _pose(entry.pose)
	var linear := _v(entry.linear)
	var angular := _v(entry.angular)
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
		"linear": linear, "angular": angular, "sleeping": entry.sleeping,
		"impact_hull": entry.get("impact_hull", false),
		"assembly": entry.get("assembly", ""),
		"generation": int(entry.get("generation", 0)), "spent": entry.get("spent", false)}
