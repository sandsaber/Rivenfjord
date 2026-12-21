extends SceneTree
## Source geometry and walking regression. Run from the demo directory with
## godot --headless --fixed-fps 60 --script res://fortress/check.gd
## This isolates the authored solids and terrain from damage and saved games.
## The exit code covers the checks of this script. The packager, which runs it
## too, also fails on any engine error in the log.

const ROUTE := [
	Vector3(-73, 5, -34), Vector3(-86, 5, -39), Vector3(-95, 5, -40),
	Vector3(-97, 5, -37), Vector3(-102, 5, -36.5), Vector3(-112.5, 11.9, -36.5),
	Vector3(-112.5, 11.9, -39), Vector3(-101.5, 19.4, -39), Vector3(-101.5, 28, -60),
	Vector3(-64, 28, -60), Vector3(-56, 28, -60), Vector3(-56, 28, -50),
	Vector3(-56, 28, -56), Vector3(-32, 20, -56), Vector3(-32, 5.5, -75.5),
	Vector3(-21, 1.65, -75.5)
]
const Attachments = preload("res://fortress/attachments.gd")

class AlternatingOwner:
	var parity: int

	func _init(index: int) -> void:
		parity = index

	func attachment_distances(points: PackedVector3Array) -> PackedFloat32Array:
		var distances := PackedFloat32Array()
		for i in points.size():
			distances.append(0.0 if i % 2 == parity else 1.0)
		return distances

var _field := VoxelGeneratorFjord.new()
var _fort := preload("res://fortress/citadel.gd").new()
var _player := preload("res://explorer.gd").new()
var _terrain := VoxelLodTerrain.new()
var _failed := false


func _initialize() -> void:
	_run.call_deferred()


func _check(ok: bool, label: String) -> void:
	if not ok:
		push_error("CITADEL FAIL " + label)
		_failed = true


func _run() -> void:
	_field.seed = 731
	root.add_child(_fort)
	_fort.setup(_field)
	_validate_parts()
	_validate_masonry()
	root.add_child(_player)
	_player.position = Vector3(-68, 7, -32)
	await _load_coast()
	if not _failed:
		var step := InputEventKey.new()
		step.physical_keycode = KEY_W
		step.pressed = true
		Input.parse_input_event(step)
		await physics_frame
		await _walk(ROUTE)
		var home := ROUTE.duplicate()
		home.reverse()
		await _walk(home)
		_player.position = Vector3(-63, 29, -63.25)
		await _walk([Vector3(-51.5, 34, -63.25), Vector3(-51.5, 34, -66), Vector3(-44, 34, -66)])
		await _walk_towers()
		step.pressed = false
		Input.parse_input_event(step)
	print("CITADEL ", "FAIL" if _failed else "PASS", " ", _fort.get_child_count(), " solids")
	_terrain.queue_free()
	_fort.queue_free()
	_player.queue_free()
	await process_frame
	await process_frame
	quit(1 if _failed else 0)


func _check_trim_split(trim: MeshInstance3D) -> void:
	var original: ArrayMesh = trim.mesh
	var source := original.surface_get_arrays(0)
	var indices: PackedInt32Array = source[Mesh.ARRAY_INDEX]
	var cached: Array = original.get_meta("joinery_arrays")
	_check(cached[Mesh.ARRAY_INDEX] == indices and cached[Mesh.ARRAY_VERTEX] == source[Mesh.ARRAY_VERTEX],
		"joinery CPU geometry differs from the original mesh")
	var ends: PackedInt32Array = trim.get_meta("ends")
	if ends.size() < 2:
		return
	var expected := [PackedInt32Array(), PackedInt32Array()]
	var first := 0
	for i in ends.size():
		expected[i % 2].append_array(indices.slice(first, ends[i]))
		first = ends[i]
	var holders: Array[Node3D] = [trim.get_parent(), Node3D.new()]
	for i in 2:
		Attachments._split(trim, [AlternatingOwner.new(i), AlternatingOwner.new(1 - i)], holders)
		var piece := holders[1].get_child(0) as MeshInstance3D
		_check(trim.mesh.surface_get_arrays(0)[Mesh.ARRAY_INDEX] == expected[i]
			and piece.mesh.surface_get_arrays(0)[Mesh.ARRAY_INDEX] == expected[1 - i]
			and piece.material_override == trim.material_override, "split trim changed ownership")
		_check(cached[Mesh.ARRAY_INDEX] == indices, "split mutated shared joinery indices")
		piece.free()
		Attachments.reset(holders[0])
		_check(trim.mesh == original and trim.visible, "reset lost the intact trim")
	holders[1].free()


func _validate_parts() -> void:
	var bounds: Dictionary[String, AABB] = {}
	var seen := {}
	var kinds := {}
	for part: MeshInstance3D in _fort.get_children():
		var label := String(part.name)
		var anchored: bool = part.get_meta("foundation", false)
		var supports: PackedStringArray = part.get_meta("supports", PackedStringArray())
		var box := part.transform * part.get_aabb()
		_check(anchored == supports.is_empty(), label + " anchor")
		if anchored:
			_check(_on_ground(box), label + " does not touch terrain")
		for support in supports:
			_check(bounds.has(support) and bounds[support].grow(.001).intersects(box),
				label + " unsupported by " + support)
		bounds[label] = box
		_check(part.scale.is_equal_approx(Vector3.ONE) and part.material_override != null, label + " transform or finish")
		kinds[part.get_meta("destructible")] = true
		if not seen.has(part.mesh):
			_check(_closed(part.mesh), label + " open, degenerate or reversed surface")
			seen[part.mesh] = true
		for child in part.get_children():
			if child.has_meta("original"):
				var ends: PackedInt32Array = child.get_meta("ends")
				var points: PackedVector3Array = child.get_meta("points")
				_check(not ends.is_empty() and ends.size() == points.size()
						and ends[-1] == child.mesh.surface_get_array_index_len(0),
						label + " incomplete trim groups")
				_check_trim_split(child)
		var body := StaticBody3D.new()
		body.collision_layer = 2
		part.add_child(body)
		var collider := CollisionShape3D.new()
		var shape := part.mesh.create_trimesh_shape()
		shape.backface_collision = true
		collider.shape = shape
		body.add_child(collider)
	for kind in ["wood", "stone", "brick", "concrete", "metal", "glass"]:
		_check(kinds.has(kind), "missing " + kind)


# Measure the horizontal faces independently of the courtyard clipping
# code. These foundation meshes are vertical prisms with a common top.
func _validate_masonry() -> void:
	var worst := 0.0
	for tower: String in ["Raven", "Watch", "Crown", "Salt", "Beacon"]:
		var base := _fort.get_node(tower + "Base") as MeshInstance3D
		var points := PackedVector2Array()
		for vertex in base.mesh.get_faces():
			var p := base.to_global(vertex)
			points.append(Vector2(p.x, p.z))
		var footprint := Geometry2D.convex_hull(points)
		for neighbour: MeshInstance3D in _fort.get_children():
			if neighbour == base or not neighbour.get_meta("foundation", false):
				continue
			if not (base.transform * base.get_aabb()).intersects(neighbour.transform * neighbour.get_aabb()):
				continue
			var overlap := 0.0
			var faces := neighbour.mesh.get_faces()
			for i in range(0, faces.size(), 3):
				var triangle := PackedVector2Array()
				for j in 3:
					var v := neighbour.to_global(faces[i + j])
					if absf(v.y - _fort.COURT) < .001:
						triangle.append(Vector2(v.x, v.z))
				if triangle.size() != 3:
					continue
				for poly in Geometry2D.intersect_polygons(footprint, triangle):
					var area := 0.0
					for j in range(2, poly.size()):
						area += (poly[j - 1] - poly[0]).cross(poly[j] - poly[0])
					overlap += absf(area) * .5
			worst = maxf(worst, overlap)
			_check(overlap < .001, "%s intersects %s by %.6f m2" % [base.name, neighbour.name, overlap])
	print("CITADEL worst shared plinth area ", worst, " m2")


func _on_ground(box: AABB) -> bool:
	for i in 12:
		for j in 12:
			var p := box.position + box.size * Vector3(i / 11.0, 0, j / 11.0)
			if _field.sdf_at(p.x, p.y, p.z) < 0:
				return true
	return false


func _closed(mesh: Mesh) -> bool:
	var edges := {}
	var volume := 0.0
	var vertices := mesh.get_faces()
	for i in range(0, vertices.size(), 3):
		var a := vertices[i]
		var b := vertices[i + 1]
		var c := vertices[i + 2]
		if (b - a).cross(c - a).length_squared() < 1e-10:
			return false
		volume -= a.dot(b.cross(c)) / 6.0
		for j in 3:
			var edge := [vertices[i + j], vertices[i + (j + 1) % 3]]
			if edges.has(edge):
				return false
			edges[edge] = true
	for edge in edges:
		if not edges.has([edge[1], edge[0]]):
			return false
	return volume > 0


func _load_coast() -> void:
	VoxelEngine.set_thread_count(4)
	_terrain.voxel_bounds = AABB(Vector3(-8192, -256, -8192), Vector3(16384, 512, 16384))
	_terrain.set_generator(_field)
	_terrain.set_lod_count(3)
	_terrain.set_lod_distance(54)
	_terrain.set_secondary_lod_distance(36)
	_terrain.set_threaded_update_enabled(true)
	_terrain.set_collision_lod_count(2)
	_terrain.set_collision_update_delay(0)
	var viewer := VoxelViewer.new()
	viewer.view_distance = 118
	viewer.view_distance_vertical_ratio = .63
	viewer.position = Vector3(-70, 24, -55)
	_terrain.add_child(viewer)
	root.add_child(_terrain)
	# At a fixed frame rate the walk runs in a fraction of a second, while the
	# threads build collision in real time and the parts of the route away
	# from the viewer come last. Walking off the first ground that answers
	# dropped the player off the route once in a packaged run, so the pool
	# also has to stand idle.
	var timeout := Time.get_ticks_msec() + 15000
	var idle_since := -1
	while Time.get_ticks_msec() < timeout:
		await physics_frame
		if _player.cast(_player.position, Vector3.DOWN, 4, 1).is_empty() or \
				_player.cast(Vector3(-101, 8, -39), Vector3.DOWN, 6, 1).is_empty() or \
				VoxelEngine.get_stats().thread_pools.general.tasks != 0:
			idle_since = -1
		else:
			if idle_since < 0:
				idle_since = Time.get_ticks_msec()
			# Frames pass in milliseconds, so the idle time is clocked.
			elif Time.get_ticks_msec() - idle_since >= 250:
				return
		OS.delay_msec(1)
	_check(false, "terrain collision timeout")


func _walk(points: Array) -> void:
	for destination: Vector3 in points:
		if _failed:
			return
		for i in 900:
			var offset := destination - _player.position
			offset.y = 0
			if offset.length() < .1:
				_check(absf(_player.position.y - destination.y - .9) < 1.0, "floor at " + str(destination))
				break
			_player.rotation.y = atan2(-offset.x, -offset.z)
			_player.walk(1.0 / 60, false)
			await physics_frame
			if i == 899:
				_check(false, "blocked at %s on approach to %s" % [_player.position, destination])


func _walk_towers() -> void:
	for id in ["Raven", "Watch", "Crown", "Salt", "Beacon"]:
		var wall := _fort.get_node(id) as MeshInstance3D
		var forward := Vector3.RIGHT if id in ["Watch", "Crown"] else Vector3(1, 0, 1).normalized()
		var route := [forward * 4.55, forward * 2.45, Vector3(1.86, 0, -.15),
			Vector3(-1.82, 3.015, -.15), Vector3(-1.82, 3.015, -1.2), Vector3(1.89, 6.03, -1.2)]
		for i in route.size():
			route[i] = wall.to_global(route[i])
		if id == "Crown":
			# Stay on foot from the top of Watch, around the stairwell
			# and across the west wall to the elevated north entrance.
			await _walk([Vector3(-66, 34.03, -53.6), Vector3(-68, 34.03, -51.75)])
		else:
			_player.position = route[0] + Vector3.UP * .93
			_player.velocity = Vector3.ZERO
		await _walk(route)
		if _failed:
			print("Blocked in ", id, " local ", wall.to_local(_player.position))
			return
		print("Walked ", id, " to ", _player.position)
