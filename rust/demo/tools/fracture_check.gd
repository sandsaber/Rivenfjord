extends SceneTree
## Standalone native actor integration check. Run from the demo project with
## godot --headless --path . --script res://tools/fracture_check.gd

const Fracture = preload("res://addons/rivenfjord/fracture.gd")
const Tiles = preload("res://addons/rivenfjord/fracture_tiles.gd")
const Debris = preload("res://addons/rivenfjord/debris.gd")
const LAYER := 8

var _failures := 0
var _changed := 0
var _prepared := 0
var _errors: Array[String] = []
var _parts: Array = []
var _early_actor: Fracture
var _early_point := Vector3.ZERO
var _early_budget := -1


func _initialize() -> void:
	# Ahead of the frame notes of the add-on, which the first stroke connects.
	physics_frame.connect(_stroke_ahead_of_the_frame)
	_run.call_deferred()


func _ok(condition: bool, label: String) -> void:
	if not condition:
		_failures += 1
		push_error(label)


func _actor() -> Fracture:
	var actor := Fracture.new()
	actor.pitch = 0.125
	actor.margin = 3
	actor.support_faces = -1
	actor.tiles_per_frame = 1
	actor.changed.connect(func(): _changed += 1)
	actor.prepared.connect(func(): _prepared += 1)
	actor.failed.connect(func(reason: String): _errors.append(reason))
	actor.fragments_ready.connect(func(parts: Array): _parts.append_array(parts))
	root.add_child(actor)
	return actor


func _wait(actor: Fracture) -> void:
	var deadline := Time.get_ticks_msec() + 20000
	while actor.is_busy() and Time.get_ticks_msec() < deadline:
		await process_frame
	_ok(not actor.is_busy(), "Native preparation or tile publication stalled")
	for i in 3:
		await physics_frame


func _ray(actor: Fracture, x: float) -> Dictionary:
	return _cast(actor, Vector3(x, 0.031, 2), Vector3(x, 0.031, -2))


## A ray in the actor's own coordinates.
func _cast(actor: Fracture, from: Vector3, to: Vector3) -> Dictionary:
	var query := PhysicsRayQueryParameters3D.create(actor.to_global(from), actor.to_global(to), LAYER)
	return actor.get_world_3d().direct_space_state.intersect_ray(query)


func _check_finish(actor: Fracture, finish: Material, inner: Material) -> void:
	var exterior := false
	var interior := false
	for node in actor.get_node("Tiles").get_children():
		if node is MeshInstance3D:
			for i in node.mesh.get_surface_count():
				var material: Material = node.get_active_material(i)
				if material == finish:
					var arrays: Array = node.mesh.surface_get_arrays(i)
					var count: int = arrays[Mesh.ARRAY_VERTEX].size()
					_ok(arrays[Mesh.ARRAY_TEX_UV].size() == count and arrays[Mesh.ARRAY_COLOR].size() == count,
						"Remeshed exterior must keep UV and color arrays")
					exterior = true
				interior = interior or material == inner
	_ok(exterior and interior, "Expected both a textured override and a distinct cut finish")


func _shared_collision() -> void:
	var mesh := BoxMesh.new()
	var holders: Array[Node3D] = []
	var shapes: Array[Shape3D] = []
	for scale in [Vector3.ONE, Vector3.ONE, Vector3(2, 1, 1)]:
		var source := MeshInstance3D.new()
		source.mesh = mesh
		root.add_child(source)
		var holder := Node3D.new()
		root.add_child(holder)
		var tiles := Fracture.Tiles.new()
		_ok(tiles.attach(holder, source, scale, LAYER, []).is_empty(), "Original collider unavailable")
		shapes.append(holder.get_node("Intact").get_child(0).shape)
		holders.append(holder)
		holders.append(source)
	_ok(shapes[0] == shapes[1] and shapes[0] != shapes[2], "Incorrect collider cache key")
	for dust in [true, false]:
		Fracture.Effects.burst(holders[0], Vector3.ZERO, 2, 0.5, 6, dust)
	_ok(holders[0].get_child_count() == 3, "Missing dust or chip emitter")
	for holder in holders:
		holder.free()


func _wall() -> void:
	var body := StaticBody3D.new()
	body.position = Vector3(7, 3, -5)
	body.rotation = Vector3(0.13, 0.75, -0.07)
	root.add_child(body)
	var original := CollisionShape3D.new()
	original.shape = BoxShape3D.new()
	body.add_child(original)
	var source := MeshInstance3D.new()
	var box := BoxMesh.new()
	box.size = Vector3(4, 4, 1.5)
	source.mesh = box
	source.position = Vector3(0.3, 0.7, -0.4)
	source.scale = Vector3(1.5, 0.75, 0.5)
	var finish := StandardMaterial3D.new()
	finish.albedo_texture = GradientTexture1D.new()
	source.set_surface_override_material(0, finish)
	body.add_child(source)
	var attachment := Node3D.new()
	source.add_child(attachment)
	var initial_pose := source.global_transform
	var actor := _actor()
	var inner := StandardMaterial3D.new()
	actor.interior_material = inner
	actor.effect_budget_us = 10000
	if not actor.setup(source):
		_ok(false, "BoxMesh setup failed %s" % [_errors])
		actor.free()
		body.free()
		return
	_ok(original.disabled and actor.solid_count() == -1, "First-hit mode eagerly replaced the source")
	_ok(actor.global_basis.get_scale().is_equal_approx(Vector3.ONE) and
			actor.global_position.is_equal_approx(initial_pose.origin), "Incorrect world pose")
	_ok(actor.material_count() == 1 and actor.material_for(0) == finish, "Lost surface override")
	await _wait(actor)
	var hit := _ray(actor, -1.0)
	if hit.is_empty():
		_ok(false, "Missing intact wall collider")
		actor.free()
		body.free()
		return
	var before := _changed
	_ok(not actor.sculpt(hit.position, hit.normal, -1, false), "Negative radius accepted")
	_ok(actor.sculpt(hit.position, hit.normal, 0.91, false), "First-hit sphere rejected")
	_ok(actor.stroke(0, actor.to_global(Vector3(1, 0, 0)), Vector3(0.45, 0.45, 1.0), 1),
			"Second stroke rejected during first preparation")
	_ok(actor.is_busy() and actor.snapshot().is_empty(), "Published an incomplete save")
	_ok(source.layers != 0 and not _ray(actor, -1.).is_empty(), "Original vanished before upload")
	await _wait(actor)
	if _changed == before:
		_ok(false, "Missing first publication %s" % [_errors])
		actor.free()
		body.free()
		return
	_ok(_prepared == 1 and source.layers == 0 and attachment.is_visible_in_tree(),
			"Original render layers or attachment visibility are wrong")
	_ok(_ray(actor, -1.).is_empty() and _ray(actor, 1.).is_empty() and not _ray(actor, 2.4).is_empty(),
			"Both queued cuts must pass through the wall, leaving its edges intact")
	_ok(actor.solid_count() < actor.initial_solid_count, "No material removed")
	_ok(actor.stats().tiles > 1 and actor.stats().collider_us > 0, "Missing upload timings")
	_check_finish(actor, finish, inner)
	_ok(actor.switch_mode(1), "Could not switch to cubes")
	await _wait(actor)
	_ok(actor.volume.get_mode() == 1 and _ray(actor, -1.).is_empty(), "Mode switch lost the cut")
	var saved: Dictionary = JSON.parse_string(JSON.stringify(actor.snapshot()))
	var remaining := actor.solid_count()
	actor.free()
	_ok(not original.disabled and source.layers != 0 and source.global_transform == initial_pose,
			"Actor teardown changed source pose, render layers or original body")
	actor = _actor()
	actor.threaded = false
	_ok(actor.setup(source, saved), "JSON reload failed")
	await _wait(actor)
	_ok(actor.solid_count() == remaining and actor.mode == 1 and _ray(actor, -1.).is_empty(),
			"Reload did not restore damage, mode and collision")
	_ok(actor.stroke(2, actor.global_position, Vector3(4, 2, 1), 1), "Full restore failed")
	await _wait(actor)
	_ok(actor.solid_count() == actor.initial_solid_count and not _ray(actor, -1.).is_empty(),
			"Restored wall is not intact")
	actor.support_faces = 4
	_ok(actor.stroke(0, actor.global_position, Vector3(4, 0.21, 1), 1), "Separating cut failed")
	await _wait(actor)
	_ok(_parts.size() == 1 and _parts[0].tiles_left() > 0 and _parts[0].solid_count() > 0,
			"Expected one detached upper wall with ready geometry")
	_parts.clear()
	actor.free()
	body.free()


func _cylinder() -> void:
	var mount := Node3D.new()
	root.add_child(mount)
	var source := MeshInstance3D.new()
	var tube := CylinderMesh.new()
	tube.radial_segments = 48
	tube.rings = 2
	tube.height = 3
	tube.bottom_radius = 1
	tube.top_radius = 1
	source.mesh = tube
	source.scale = Vector3(-1.25, 1, 0.75)
	source.material_override = StandardMaterial3D.new()
	mount.add_child(source)
	var actor := _actor()
	var resource := actor.bake_resource(source)
	if not resource:
		_ok(false, "Cylinder editor bake failed %s" % [_errors])
		actor.free()
		mount.free()
		return
	var path := "user://fracture-test-%d.res" % OS.get_process_id()
	_ok(ResourceSaver.save(resource, path) == OK, "Could not save editor resource")
	actor.prepared_resource = ResourceLoader.load(path, "", ResourceLoader.CACHE_MODE_IGNORE)
	DirAccess.remove_absolute(ProjectSettings.globalize_path(path))
	_ok(actor.prepared_resource.baked_scale == Vector3(-1.25, 1, 0.75), "Lost signed bake scale on disk")
	mount.rotation.y = 0.16
	actor.activation = Fracture.Activation.EAGER
	_ok(actor.setup(source), "Reflected CylinderMesh setup failed")
	await _wait(actor)
	_ok(actor.stats().prepared_resource and actor.solid_count() > 0 and source.layers != 0,
			"Warm setup must load the inspector grid and retain the original")
	_ok(actor.global_basis.determinant() > 0 and actor.material_for(0) == source.material_override,
			"Reflected scale or global material override lost")
	var a := actor.to_global(Vector3(0, 0, 1))
	var b := actor.to_global(Vector3(0, 0, -1))
	_ok(actor.stroke(0, a, Vector3.ONE * 0.35, 2, b), "Capsule cut rejected")
	await _wait(actor)
	_ok(_ray(actor, 0).is_empty(), "Capsule did not make a hole")
	actor.material_id = 5
	_ok(actor.stroke(1, actor.global_position, Vector3(0.8, 0.8, 1.8), 3, Vector3.ZERO, BoxMesh.new()),
			"Mesh stamp rejected")
	await _wait(actor)
	_ok(not _ray(actor, 0).is_empty(), "Construction stamp failed to fill the hole")
	var intact := actor.solid_count()
	actor.threaded = false
	_ok(not actor.stroke(0, actor.global_position, Vector3.ONE, 3, Vector3.ZERO, _fan()),
			"A stamp whose faces take one edge the same way must be rejected")
	_ok(actor.solid_count() == intact and not actor.is_busy(), "Invalid stamp damaged live volume")
	_ok(_errors.size() == 1, "Expected exactly one error for invalid stamp %s" % [_errors])
	_errors.clear()
	# An open sheet is a slab behind its drawn side, as deep as its pitch allows.
	_ok(actor.stroke(0, actor.global_position, Vector3.ONE, 3, Vector3.ZERO, PlaneMesh.new()),
			"Sheet stamp was rejected")
	await _wait(actor)
	_ok(actor.solid_count() < intact and _errors.is_empty() \
			and _cast(actor, Vector3(0, -0.05, 2), Vector3(0, -0.05, -2)).is_empty(),
			"Sheet stamp did not slice the solid behind its drawn side %s" % [_errors])
	_ok(not _cast(actor, Vector3(0, 0.05, 2), Vector3(0, 0.05, -2)).is_empty(),
			"Sheet stamp cut in front of its drawn side")
	_errors.clear()
	actor.free()
	var broken := _actor()
	broken.activation = Fracture.Activation.EAGER
	broken.prepared_resource = resource.duplicate()
	broken.prepared_resource.data[0] ^= 1
	_ok(not broken.setup(source) and not broken.is_busy() and source.layers != 0,
			"Corrupt inspector data must fail without publishing a replacement")
	_ok(_errors.size() == 1, "Corrupt inspector data did not report failure")
	_errors.clear()
	broken.free()
	actor = _actor()
	actor.activation = Fracture.Activation.MANUAL
	_ok(actor.setup(source) and not actor.stroke(0, Vector3.ZERO, Vector3.ONE),
			"Manual mode automatically activated")
	_ok(_errors.size() == 1, "Manual request did not report the missing prepare call")
	_errors.clear()
	_ok(actor.prepare(), "Manual preparation rejected")
	actor.free()
	_ok(source.layers != 0, "Freeing an actor during preparation hid the original")
	mount.free()


func _scale_roundtrip() -> void:
	var source := MeshInstance3D.new()
	source.mesh = BoxMesh.new()
	root.add_child(source)
	var actor := _actor()
	actor.threaded = false
	actor.max_emitters = 0
	var resource := actor.bake_resource(source)
	if not resource:
		_ok(false, "BoxMesh bake failed %s" % [_errors])
		actor.free()
		source.free()
		return
	var legacy := resource.duplicate() as Fracture.Template
	legacy.baked_scale = Vector3.ZERO
	actor.prepared_resource = legacy
	_ok(actor.setup(source, {}) and actor.stroke(0, Vector3.ZERO, Vector3(0.25, 0.25, 1), 1),
			"Could not edit an older prepared resource")
	await _wait(actor)
	var remaining := actor.solid_count()
	var saved: Dictionary = JSON.parse_string(JSON.stringify(actor.snapshot()))
	_ok(saved.get("baked_scale") == [1.0, 1.0, 1.0] and remaining > 0 and _ray(actor, 0).is_empty(),
			"Missing saved scale or opening")
	actor.free()

	var old := saved.duplicate()
	old.erase("baked_scale")
	actor = _actor()
	actor.threaded = false
	actor.prepared_resource = legacy
	_ok(actor.setup(source, old), "A legacy snapshot stopped loading at its original pose")
	await _wait(actor)
	_ok(actor.solid_count() == remaining and actor.stats().prepared_resource, "Legacy grid changed")
	actor.free()

	# A pure rotation can change the last bit of the basis column lengths.
	source.rotation.y = 0.16
	for with_resource in [false, true]:
		actor = _actor()
		if with_resource:
			actor.compute_bake = true
			actor.prepared_resource = actor.bake_resource(source)
			_ok(actor.prepared_resource and actor.prepared_resource.baked_scale == Fracture.Compute.scale_of(source.global_transform),
					"Compute baker lost the exact source scale")
		_ok(actor.setup(source, saved), "Rotation invalidated a snapshot")
		await _wait(actor)
		_ok(actor.solid_count() == remaining and actor.snapshot().get("delta") == saved.get("delta")
				and _ray(actor, 0).is_empty() and not _ray(actor, 0.375).is_empty(),
				"Rotated snapshot lost its opening or surrounding collision")
		actor.free()

	_ok(_errors.is_empty(), "Unexpected scale round-trip errors %s" % [_errors])
	for invalid in [null, [], [1, 1], [1, 1, 1, 1], [1, true, 1], [1, "1", 1],
			[1, INF, 1], [NAN, 1, 1], [0, 1, 1], [-1, 1, 1], [1, 1.001, 1]]:
		var bad := saved.duplicate()
		bad.baked_scale = invalid
		actor = _actor()
		_ok(not actor.setup(source, bad) and _errors.size() == 1 and not actor.is_busy(),
				"Accepted invalid snapshot scale %s" % [invalid])
		_errors.clear()
		actor.free()
	source.rotation = Vector3.ZERO
	source.scale = Vector3(1, 1, 1.01)
	actor = _actor()
	actor.activation = Fracture.Activation.EAGER
	actor.prepared_resource = resource
	_ok(not actor.setup(source) and _errors.size() == 1, "Scale change accepted for a prepared grid")
	_errors.clear()
	_ok(not actor.setup(source, saved) and _errors.size() == 1, "Scale change accepted for a snapshot")
	_errors.clear()
	actor.free()
	source.free()


func _vertex_channels() -> void:
	var box := BoxMesh.new()
	box.size = Vector3(4, 3, 0.5)
	var arrays := box.surface_get_arrays(0)
	var colors := PackedColorArray()
	var secondary := PackedVector2Array()
	for p: Vector3 in arrays[Mesh.ARRAY_VERTEX]:
		colors.append(Color(p.x / 4.0 + 0.5, p.y / 3.0 + 0.5, 0.0, 1.0))
	for uv: Vector2 in arrays[Mesh.ARRAY_TEX_UV]:
		secondary.append(uv * 0.5 + Vector2(0.1, 0.2))
	arrays[Mesh.ARRAY_COLOR] = colors
	arrays[Mesh.ARRAY_TEX_UV2] = secondary
	var source := ArrayMesh.new()
	source.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	var field = ClassDB.instantiate("RivenVolume")
	_ok(field.prepare(source, Vector3.ONE, 0.25, 0, false, false), "Vertex channel bake failed")
	for mode in 2:
		field.set_mode(mode)
		field.invalidate_all()
		_ok(field.rebuild(false, -1, 0, 0, []), "Vertex channel rebuild failed")
		var seen := {}
		while field.tiles_left():
			for tile in field.take_tiles(8):
				for i in tile.slots.size():
					_ok(tile.slots[i] == 0, "Intact surface was assigned an interior finish")
					var data: Array = tile.mesh.surface_get_arrays(i)
					var vertices: PackedVector3Array = data[Mesh.ARRAY_VERTEX]
					if not data[Mesh.ARRAY_TEX_UV2] is PackedVector2Array:
						_ok(false, "Lost secondary UVs")
						return
					for j in vertices.size():
						var expected: Vector2 = data[Mesh.ARRAY_TEX_UV][j] * 0.5 + Vector2(0.1, 0.2)
						_ok(expected.distance_to(data[Mesh.ARRAY_TEX_UV2][j]) < 0.0001, "Wrong secondary UV")
						var value: Color = data[Mesh.ARRAY_COLOR][j]
						_ok(seen.get(vertices[j], value) == value, "Color seam across shared vertex")
						seen[vertices[j]] = value
		_ok(seen.size() > 80, "Missing textured surface")


func _geometry(actor: Fracture) -> Array:
	var out: Array = []
	for node in actor.get_node("Tiles").get_children():
		if node is MeshInstance3D:
			for i in node.mesh.get_surface_count():
				var data: Array = node.mesh.surface_get_arrays(i)
				var positions: PackedVector3Array = data[Mesh.ARRAY_VERTEX]
				var normals: PackedVector3Array = data[Mesh.ARRAY_NORMAL]
				for j in positions.size():
					out.append([node.transform * positions[j], node.transform.basis * normals[j]])
	out.sort_custom(func(a, b): return a[0] < b[0] if a[0] != b[0] else a[1] < b[1])
	return out


## Two closed boxes that share a whole face hold the same material as one box
## of that size: the same samples, the same surface through a cut that crosses
## the shared face and one that comes down on it, the same collision, and no
## wall inside where the boxes meet.
func _joined_blocks() -> void:
	var faces := PackedVector3Array()
	for x in [-0.5, 0.5]:
		var box := BoxMesh.new()
		box.size = Vector3.ONE
		faces.append_array(Transform3D(Basis.IDENTITY, Vector3(x, 0, 0)) * box.get_faces())
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = faces
	var joined := ArrayMesh.new()
	joined.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	var whole := BoxMesh.new()
	whole.size = Vector3(2, 1, 1)
	var actors: Array[Fracture] = []
	var sources: Array[MeshInstance3D] = []
	for i in 2:
		var source := MeshInstance3D.new()
		source.mesh = joined if i == 0 else whole
		source.position = Vector3(1, 0.5 + 3.0 * i, 0.5)
		root.add_child(source)
		var actor := _actor()
		actor.threaded = false
		actor.support_faces = -1
		actor.activation = Fracture.Activation.EAGER
		_ok(actor.setup(source), "Blocks setup failed %s" % [_errors])
		await _wait(actor)
		actors.append(actor)
		sources.append(source)
	_ok(actors[0].solid_count() == 1024,
			"Two joined unit blocks must hold 2 x 8^3 samples, not %d" % actors[0].solid_count())
	_ok(actors[0].solid_count() == actors[1].solid_count(),
			"Joined blocks and one box hold different material")
	# A cut through the front face that crosses the shared face, then one
	# from above that comes down on it.
	var cuts := [[Vector3(0.3, 0.031, 2), Vector3(0.3, 0.031, -2)],
			[Vector3(0, 2, 0), Vector3(0, -2, 0)]]
	var radius := [0.6, 0.5]
	var previous := actors[0].solid_count()
	for i in cuts.size():
		for actor in actors:
			var hit := _cast(actor, cuts[i][0], cuts[i][1])
			_ok(not hit.is_empty() and actor.sculpt(hit.position, hit.normal, radius[i], false),
					"Cut %d rejected %s" % [i, _errors])
		for actor in actors:
			await _wait(actor)
		_ok(actors[0].solid_count() == actors[1].solid_count(),
				"Cut %d removed different material: %d vs %d" % [i, actors[0].solid_count(),
						actors[1].solid_count()])
		var surface := _geometry(actors[1])
		_ok(surface.size() > 100 and _geometry(actors[0]) == surface,
				"Block %d does not mesh like one box" % i)
		_ok(actors[0].solid_count() < previous, "Cut %d removed nothing" % i)
		previous = actors[0].solid_count()
	var rays := []
	for x in [-0.95, -0.6, 0.0, 0.3, 0.6, 0.95]:
		rays.append([Vector3(x, 0.031, 2), Vector3(x, 0.031, -2)])
	for x in [-0.95, -0.4, 0.0, 0.4, 0.95]:
		rays.append([Vector3(x, 2, 0), Vector3(x, -2, 0)])
	# Through the cavity, from the left box into the right one. Tile
	# collision answers front faces, so the ray starts in open material.
	rays.append([Vector3(-0.3, 0.4375, 0.1), Vector3(2, 0.4375, 0.1)])
	var found := []
	for ray: Array in rays:
		var hits: Array[Vector3] = []
		for actor in actors:
			var hit := _cast(actor, ray[0], ray[1])
			hits.append(hit.position - actor.position if not hit.is_empty() else Vector3.INF)
		found.append(hits[0])
		_ok(hits[0].is_finite() and hits[0].distance_to(hits[1]) < 0.001,
				"Ray from %s finds different collision: %s vs %s" % [ray[0], hits[0], hits[1]])
	# The rim of a cut pulls a flat face in by less than a sample step.
	_ok((found[0].distance_to(Vector3(-0.95, 0.031, 0.5)) < 0.05
			and found[5].distance_to(Vector3(0.95, 0.031, 0.5)) < 0.05),
			"Both ends keep their front face")
	_ok(found[3].z < 0.0, "The cut that crosses the shared face is too shallow: %s" % found[3])
	_ok((found[6].distance_to(Vector3(-0.95, 0.5, 0)) < 0.05
			and found[10].distance_to(Vector3(0.95, 0.5, 0)) < 0.05),
			"Both ends keep their top face")
	_ok(found[8].y < 0.1, "The cut from above is too shallow: %s" % found[8])
	_ok(found[11].x > 0.45, "A wall remains where the boxes meet: %s" % found[11])
	for actor in actors:
		actor.free()
	for source in sources:
		source.free()


## Three triangles that take the edge they share the same way. No rule makes
## such a fan into a solid.
func _fan() -> ArrayMesh:
	var a := Vector3(-0.5, -0.5, 0)
	var b := Vector3(0.5, -0.5, 0)
	var faces := PackedVector3Array([
		a, b, Vector3(-0.5, 0.5, 0),
		a, b, Vector3(-0.5, -0.5, 0.5),
		a, b, Vector3(-0.5, 0.5, 0.5),
	])
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = faces
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	return mesh


## A unit cube as a modeler exports it: two triangles on every side. With
## `divided`, the +Y side meets the edge it shares with the +X side in two
## triangles, whose common corner lies in the middle of the +X side's edge.
func _divided_cube(divided: bool) -> ArrayMesh:
	var sides := [
		[Vector3.RIGHT, Vector3.FORWARD, Vector3.UP],
		[Vector3.LEFT, Vector3.BACK, Vector3.UP],
		[Vector3.UP, Vector3.BACK, Vector3.RIGHT],
		[Vector3.DOWN, Vector3.RIGHT, Vector3.BACK],
		[Vector3.BACK, Vector3.RIGHT, Vector3.UP],
		[Vector3.FORWARD, Vector3.LEFT, Vector3.UP],
	]
	var faces := PackedVector3Array()
	for i in sides.size():
		var n: Vector3 = sides[i][0]
		var r: Vector3 = sides[i][1]
		var u: Vector3 = sides[i][2]
		var quad := PackedVector3Array()
		for corner: Vector3 in [n - r - u, n + r - u, n + r + u, n - r + u]:
			quad.append(corner * 0.5)
		faces.append_array(PackedVector3Array([quad[0], quad[1], quad[2]]))
		if divided and i == 2:
			var middle := Vector3(0.5, 0.5, 0)
			faces.append_array(PackedVector3Array([quad[0], quad[2], middle]))
			faces.append_array(PackedVector3Array([quad[0], middle, quad[3]]))
		else:
			faces.append_array(PackedVector3Array([quad[0], quad[2], quad[3]]))
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = faces
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	return mesh


## The exported cube with its first triangle wound the other way, as a broken
## export leaves it. That triangle covers the half of the +X side where
## `y + z < 0`.
func _turned_cube() -> ArrayMesh:
	var faces: PackedVector3Array = _divided_cube(false).surface_get_arrays(0)[Mesh.ARRAY_VERTEX]
	var second := faces[1]
	faces[1] = faces[2]
	faces[2] = second
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = faces
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	return mesh


## A triangle that an export wound against its neighbours is turned the way
## they are: the model holds what the intact export holds, answers rays on
## both triangles of that side alike and takes the same cut from it.
func _turned_triangle() -> void:
	var actors: Array[Fracture] = []
	var sources: Array[MeshInstance3D] = []
	var prepared := true
	for i in 2:
		var source := MeshInstance3D.new()
		source.mesh = _turned_cube() if i == 0 else _divided_cube(false)
		source.position = Vector3(1, 0.5 + 3.0 * i, 0.5)
		root.add_child(source)
		var actor := _actor()
		actor.threaded = false
		actor.support_faces = -1
		actor.activation = Fracture.Activation.EAGER
		prepared = actor.setup(source) and prepared
		await _wait(actor)
		actors.append(actor)
		sources.append(source)
	if not prepared:
		_ok(false, "Turned-triangle setup failed %s" % [_errors])
		for actor in actors:
			actor.free()
		for source in sources:
			source.free()
		return
	_ok(actors[0].solid_count() > 0 and actors[0].solid_count() == actors[1].solid_count(),
			"A turned triangle must hold the material of one box: %d vs %d" % [actors[0].solid_count(),
				actors[1].solid_count()])
	# Onto the turned triangle, then onto its neighbour on the same side.
	var rays := [[Vector3(2, 0.2, -0.4), Vector3(-2, 0.2, -0.4)],
		[Vector3(2, 0.4, 0.2), Vector3(-2, 0.4, 0.2)]]
	for ray: Array in rays:
		var hits: Array[Vector3] = []
		for actor in actors:
			var hit := _cast(actor, ray[0], ray[1])
			hits.append(hit.position - actor.position if not hit.is_empty() else Vector3.INF)
		_ok(hits[0].is_finite() and hits[0].distance_to(hits[1]) < 0.001,
				"Ray from %s finds different collision: %s vs %s" % [ray[0], hits[0], hits[1]])
		for actor in actors:
			var hit := _cast(actor, ray[0], ray[1])
			_ok(not hit.is_empty() and actor.sculpt(hit.position, hit.normal, 0.5, false),
					"Cut from %s rejected %s" % [ray[0], _errors])
		for actor in actors:
			await _wait(actor)
		_ok(actors[0].solid_count() == actors[1].solid_count(),
				"Cut from %s removed different material: %d vs %d" % [ray[0], actors[0].solid_count(),
					actors[1].solid_count()])
		var surface := _geometry(actors[1])
		_ok(surface.size() > 100 and _geometry(actors[0]) == surface,
				"Cut from %s does not mesh like one box" % ray[0])
	for actor in actors:
		actor.free()
	for source in sources:
		source.free()


## A side that meets an edge of its neighbour in two triangles, where the
## neighbour meets it in one, is one closed solid: it holds what a box holds,
## meshes like it, answers rays over both halves of its split side, and takes
## the same cuts.
func _split_edge() -> void:
	var whole := BoxMesh.new()
	whole.size = Vector3.ONE
	var actors: Array[Fracture] = []
	var sources: Array[MeshInstance3D] = []
	var prepared := true
	for i in 2:
		var source := MeshInstance3D.new()
		source.mesh = _divided_cube(true) if i == 0 else whole
		source.position = Vector3(1, 0.5 + 3.0 * i, 0.5)
		root.add_child(source)
		var actor := _actor()
		actor.threaded = false
		actor.support_faces = -1
		actor.activation = Fracture.Activation.EAGER
		prepared = actor.setup(source) and prepared
		await _wait(actor)
		actors.append(actor)
		sources.append(source)
	if not prepared:
		_ok(false, "Split-edge setup failed %s" % [_errors])
		for actor in actors:
			actor.free()
		for source in sources:
			source.free()
		return
	_ok(actors[0].solid_count() > 0 and actors[0].solid_count() == actors[1].solid_count(),
			"A split edge must hold the material of one box: %d vs %d" % [actors[0].solid_count(),
				actors[1].solid_count()])
	# Onto the split side, on both halves of it, then a cut from above that
	# comes down across the split edge.
	var rays := [[Vector3(2, 0.3, 0.2), Vector3(-2, 0.3, 0.2)],
		[Vector3(2, 0.3, -0.2), Vector3(-2, 0.3, -0.2)],
		[Vector3(0.3, 2, 0.1), Vector3(0.3, -2, 0.1)]]
	for ray: Array in rays:
		var hits: Array[Vector3] = []
		for actor in actors:
			var hit := _cast(actor, ray[0], ray[1])
			hits.append(hit.position - actor.position if not hit.is_empty() else Vector3.INF)
		_ok(hits[0].is_finite() and hits[0].distance_to(hits[1]) < 0.001,
				"Ray from %s finds different collision: %s vs %s" % [ray[0], hits[0], hits[1]])
		for actor in actors:
			var hit := _cast(actor, ray[0], ray[1])
			_ok(not hit.is_empty() and actor.sculpt(hit.position, hit.normal, 0.5, false),
					"Cut from %s rejected %s" % [ray[0], _errors])
		for actor in actors:
			await _wait(actor)
		_ok(actors[0].solid_count() == actors[1].solid_count(),
				"Cut from %s removed different material: %d vs %d" % [ray[0], actors[0].solid_count(),
					actors[1].solid_count()])
		var surface := _geometry(actors[1])
		_ok(surface.size() > 100 and _geometry(actors[0]) == surface,
				"Cut from %s does not mesh like one box" % ray[0])
	for actor in actors:
		actor.free()
	for source in sources:
		source.free()


## An actor that leaves the tree without being freed takes its damage with
## it, and readies itself again when it returns.
func _reentered_actor() -> void:
	var source := MeshInstance3D.new()
	var box := BoxMesh.new()
	box.size = Vector3.ONE
	source.mesh = box
	source.position = Vector3(1, 0.5, 0.5)
	root.add_child(source)
	var actor := _actor()
	actor.threaded = false
	actor.activation = Fracture.Activation.EAGER
	_ok(actor.setup(source), "Re-entry setup failed %s" % [_errors])
	await _wait(actor)
	var hit := _cast(actor, Vector3(2, 0, 0), Vector3(-2, 0, 0))
	_ok(not hit.is_empty() and actor.sculpt(hit.position, hit.normal, 0.5, false),
			"Cut before leaving rejected %s" % [_errors])
	await _wait(actor)
	var damaged := actor.solid_count()
	_ok(damaged > 0 and damaged < 512,
			"The cut before leaving took nothing or all: %d" % damaged)
	var parent := actor.get_parent()
	parent.remove_child(actor)
	_ok(not actor.is_busy() and actor.solid_count() == -1,
			"An actor out of the tree kept its volume")
	parent.add_child(actor)
	await _wait(actor)
	_ok(actor.solid_count() == damaged,
			"The damage was lost on the way back: %d, then %d" % [damaged, actor.solid_count()])
	# The collision of the last visit goes at the end of the frame it left
	# in, so the bodies of this one are the ones not on their way out.
	var live_bodies := func(node: Node) -> bool:
		return node is StaticBody3D and not node.is_queued_for_deletion()
	_ok(actor.get_children().any(live_bodies) and source.layers == 0,
			"Coming back did not replace the source with the grid")
	hit = _cast(actor, Vector3(2, 0, 0), Vector3(-2, 0, 0))
	_ok(not hit.is_empty() and actor.sculpt(hit.position, hit.normal, 0.5, false),
			"Cut after returning rejected %s" % [_errors])
	await _wait(actor)
	_ok(actor.solid_count() < damaged, "The cut after returning took nothing")
	actor.free()
	source.free()


## A stroke is eager from the stroke until the colliders of its publication
## are built and is not held to tiles_per_frame, a stroke that changes
## nothing is not eager, an abort drops the eagerness, and the counters of
## the class end at rest.
func _served_strokes() -> void:
	var publishing: int = Fracture._publishing
	var frame_budget: int = Fracture.frame_budget_us
	var source := MeshInstance3D.new()
	var box := BoxMesh.new()
	box.size = Vector3(3, 1, 1)
	source.mesh = box
	source.position = Vector3(1.5, 0.5, 0.5)
	root.add_child(source)
	var actor := _actor()
	actor.threaded = false
	actor.activation = Fracture.Activation.EAGER
	_ok(actor.setup(source) and not actor.is_eager(), "A prepared actor is eager %s" % [_errors])
	await _wait(actor)
	_ok(Fracture._publishing == publishing, "A publication that ended left the actor counted")
	_ok(not actor.stroke(0, Vector3(50, 50, 50), Vector3.ONE * 0.5) or not actor.is_eager(),
			"A stroke that changes nothing made the actor eager")
	# A slab through the whole box changes a tile at each end. One tile per
	# step is set, and the stroke still shows both before it returns. Its
	# colliders may still be building: the stroke stays eager until they are.
	var seen := _changed
	var accepted := actor.stroke(0, Vector3(1.5, 0.5, 0.5), Vector3(2, 0.3, 0.3), 1)
	var whole: Dictionary = actor.stats()
	_ok(accepted and _changed == seen + 1 and int(whole.tiles) >= 2,
			"A stroke was held to tiles_per_frame %s %s" % [_errors, whole])
	_ok(Fracture._publishing == publishing, "A publication that ended left the actor counted")
	await _wait(actor)
	_ok(not actor.is_busy() and not actor.is_eager() and Fracture._publishing == publishing,
			"A published stroke kept its eagerness or its count")
	# With no budget to spend, a stroke publishes one tile per step like the rest.
	Fracture.frame_budget_us = 1
	actor.apply_budget_us = 1
	seen = _changed
	accepted = actor.stroke(0, Vector3(1.5, 0.85, 0.5), Vector3(2, 0.1, 0.4), 1)
	_ok(accepted and actor.is_busy() and actor.is_eager() and seen == _changed
			and Fracture._publishing == publishing + 1, "A stroke's publication is not eager %s %d" % [_errors, Fracture._publishing])
	await _wait(actor)
	_ok(not actor.is_eager() and Fracture._publishing == publishing,
			"A published stroke kept its eagerness or its count")
	seen = _changed
	accepted = actor.stroke(0, Vector3(1.5, 0.15, 0.5), Vector3(2, 0.1, 0.4), 1)
	_ok(accepted and actor.is_busy() and actor.is_eager(), "The third stroke did not publish in steps %s" % [_errors])
	if _errors.is_empty() and actor.is_busy():
		# The source goes away mid-publication: what is left must be dropped.
		source.free()
		await process_frame
		await process_frame
		_ok(not actor.is_busy() and not actor.is_eager() and Fracture._publishing == publishing,
				"An aborted publication kept its eagerness or its count")
		var shown := _colliders(actor)
		_ok(shown[0] == shown[1], "An aborted publication left the tiles shown without their colliders: %d tiles, %d colliders" % shown)
		_ok(_errors == ["Source mesh was freed"], "A freed source must fail the publication once: %s" % [_errors])
	Fracture.frame_budget_us = frame_budget
	_errors.clear()
	if is_instance_valid(source):
		source.free()
	actor.free()


## Every tile collider under the actor: how many, how many with a shape and enabled.
func _colliders(actor: Fracture) -> Array[int]:
	var out: Array[int] = [0, 0]
	for collider in actor.get_node("Tiles").get_children():
		if collider is CollisionShape3D:
			out[0] += 1
			out[1] += int(collider.shape != null and not collider.disabled)
	return out


## Where a cap says how long a frame is, a stroke waits for its jobs in the
## time the frame has to spare and a fast job publishes before the stroke
## returns; where nothing does, the stroke waits for no worker. A job is held
## fast when it took less than the stroke was allowed to wait. A stroke shows
## its tiles before their colliders are built, and builds them in its steps.
## A tile collider keeps a transparent debug color: in a debug build of the
## engine a collider hands its color to a new concave shape, which answers by
## building its tree again on the main thread.
func _waited_strokes() -> void:
	var publishing: int = Fracture._publishing
	var max_fps := Engine.max_fps
	var frame_budget: int = Fracture.frame_budget_us
	_ok(Engine.max_fps == 0 and Fracture.frame_interval_us() == 0
			and Fracture.stroke_budget_us() == Fracture.frame_budget_us,
			"Without a cap a frame has time to spare for a stroke")
	var source := MeshInstance3D.new()
	var box := BoxMesh.new()
	box.size = Vector3(6, 3, 2)
	source.mesh = box
	source.position = Vector3(3, 1.5, 1)
	root.add_child(source)
	var actor := _actor()
	actor.tiles_per_frame = 1
	_ok(actor.setup(source) and actor.is_busy() == false, "Setup of a first-hit actor prepared it %s" % [_errors])
	# Uncapped: the stroke hands its jobs over and returns at once.
	_ok(actor.stroke(0, Vector3(3, 1.5, 1), Vector3(4, 0.4, 0.4), 1) and actor.is_busy(),
			"Without a cap a stroke waited for a worker %s" % [_errors])
	# What the frame of the publication has left of the stroke builds the
	# colliders in it: the cut is drawn with them.
	var published := _changed
	var frames := 0
	while _changed == published and frames < 200:
		await process_frame
		frames += 1
	var colliders := _colliders(actor)
	_ok(frames < 200 and not actor.is_busy() and not actor.is_eager() and colliders[0] >= 2 and colliders[0] == colliders[1],
			"The colliders of a stroke were not built in the frame of its publication: %d tiles, %d colliders, busy %s" % [
				colliders[0], colliders[1], actor.is_busy()])
	await _wait(actor)
	_ok(int(actor.stats().tiles) >= 2 and _errors.is_empty(), "The first stroke published %s %s" % [actor.stats(), _errors])
	colliders = _colliders(actor)
	_ok(colliders[0] >= 2 and colliders[0] == colliders[1],
			"Tiles were published without their colliders: %d tiles, %d colliders" % colliders)
	var transparent := true
	for collider in actor.get_node("Tiles").get_children():
		if collider is CollisionShape3D:
			transparent = transparent and collider.debug_color == Color(0, 0, 0, 0)
	_ok(transparent, "A tile collider has a debug color the engine would hand to its shape")
	Engine.max_fps = 60
	for i in 2:
		await process_frame
	# A synchronized display makes a frame longer than the cap alone does.
	_ok(Fracture.frame_interval_us() >= 16666, "The length of a capped frame: %d" % Fracture.frame_interval_us())
	var before: Dictionary = actor.stats()
	var budget: int = Fracture.stroke_budget_us()
	_ok(budget > 0 and budget <= Fracture.frame_budget_us * 2, "The budget of a stroke under a cap: %d" % budget)
	# The wait is twice the last meshing and a millisecond, inside the budget.
	var allowed := mini(int(before.mesh_us) * 2 + 1000, budget - actor.apply_budget_us)
	var seen := _changed
	# Until the worker returns, stats().mesh_us still describes the previous
	# stroke. Measure the wait on the calling thread, including queue time.
	var started := Time.get_ticks_usec()
	var accepted := actor.stroke(0, Vector3(3, 2.6, 1), Vector3(4, 0.3, 0.4), 1)
	var elapsed := Time.get_ticks_usec() - started
	_ok(accepted and (_changed == seen + 1 or (actor.is_busy() and elapsed >= allowed)),
			"Warm stroke returned after %d us without publishing or waiting %d us" % [elapsed, allowed])
	await _wait(actor)
	_ok(_changed == seen + 1 and int(actor.stats().tiles) >= 2, "Warm stroke must publish its tiles exactly once")
	# Give the cold stroke a fresh frame so the warm stroke cannot consume its budget.
	await process_frame
	var cold := _actor()
	cold.tiles_per_frame = 1
	_ok(cold.setup(source), "Setup of the second actor failed %s" % [_errors])
	allowed = Fracture.stroke_budget_us() - cold.apply_budget_us
	seen = _changed
	started = Time.get_ticks_usec()
	accepted = cold.stroke(0, Vector3(3, 1.5, 1), Vector3(4, 0.4, 0.4), 1)
	elapsed = Time.get_ticks_usec() - started
	_ok(accepted and (_changed == seen + 1 or (cold.is_busy() and elapsed >= allowed)),
			"Cold stroke returned after %d us without publishing or waiting %d us" % [elapsed, allowed])
	await _wait(cold)
	_ok(_changed == seen + 1 and int(cold.stats().tiles) >= 2, "Cold stroke must publish its tiles exactly once")
	_ok(_errors.is_empty() and not actor.is_busy() and not cold.is_busy() and Fracture._publishing == publishing,
			"A waited stroke left work, an error or a count behind: %s %d" % [_errors, Fracture._publishing])
	Engine.max_fps = max_fps
	cold.free()
	actor.free()
	# With a budget that pays one tile a step, a stroke shows its tiles first
	# and its colliders follow, one a step, until the actor is at rest.
	Fracture.frame_budget_us = 1
	var slow := _actor()
	slow.threaded = false
	slow.tiles_per_frame = 1
	_ok(slow.setup(source), "Setup of the third actor failed %s" % [_errors])
	seen = _changed
	_ok(slow.stroke(0, Vector3(3, 1.5, 1), Vector3(4, 0.4, 0.4), 1) and slow.is_busy() and seen == _changed,
			"A stroke with no budget published in its call %s" % [_errors])
	for i in 4:
		await process_frame
	_ok(seen == _changed and slow.is_eager(), "A stroke in steps published at once or lost its eagerness")
	var guard := 0
	while seen == _changed and guard < 200:
		await process_frame
		guard += 1
	colliders = _colliders(slow)
	_ok(guard < 200 and slow.is_busy() and colliders[0] >= 2 and colliders[1] == 0,
			"The tiles of a stroke were not shown before their colliders: %d tiles, %d colliders, %d frames" % [colliders[0], colliders[1], guard])
	_ok(slow.is_colliding() and slow.is_eager(), "A stroke whose colliders are pending is not colliding")
	# A stroke made meanwhile is taken at once and waits for those colliders.
	_ok(slow.stroke(0, Vector3(3, 0.6, 1), Vector3(4, 0.2, 0.4), 1) and slow.is_busy() and _changed == seen + 1,
			"A stroke made during the colliders was refused or published at once %s" % [_errors])
	await _wait(slow)
	colliders = _colliders(slow)
	_ok(_changed == seen + 2 and not slow.is_colliding() and colliders[0] >= 2 and colliders[0] == colliders[1]
			and not slow.is_busy() and not slow.is_eager(),
			"The colliders of a stroke did not follow its tiles, or the stroke made meanwhile was lost: %d tiles, %d colliders, %d publications" % [
				colliders[0], colliders[1], _changed - seen])
	_ok(_errors.is_empty() and Fracture._publishing == publishing, "A stroke in steps left an error or a count behind: %s %d" % [_errors, Fracture._publishing])
	slow.free()
	# An abort with colliders pending builds them: no step follows an abort.
	var cut := _actor()
	cut.threaded = false
	cut.tiles_per_frame = 1
	_ok(cut.setup(source), "Setup of the fourth actor failed %s" % [_errors])
	seen = _changed
	cut.stroke(0, Vector3(3, 1.5, 1), Vector3(4, 0.4, 0.4), 1)
	guard = 0
	while seen == _changed and guard < 200:
		await process_frame
		guard += 1
	colliders = _colliders(cut)
	var pending: bool = guard < 200 and cut.is_colliding() and colliders[1] == 0
	_ok(pending, "The fourth stroke published no tile without its collider: %d tiles, %d colliders" % colliders)
	if pending:
		source.free()
		await process_frame
		await process_frame
		colliders = _colliders(cut)
		_ok(not cut.is_busy() and colliders[0] >= 2 and colliders[0] == colliders[1] and _errors == ["Source mesh was freed"],
				"An abort left the tiles shown without their colliders: %d tiles, %d colliders, errors %s" % [colliders[0], colliders[1], _errors])
	Fracture.frame_budget_us = frame_budget
	# The freed source failed the actor once, as it must.
	_errors.clear()
	cut.free()
	if is_instance_valid(source):
		source.free()


## The engine counts a frame after its process step, so the physics ticks
## of a frame and its process step share a number, and a tick comes first.
## A stroke issued in a tick, as the cuts of the player are, is the first to
## ask for the budget of its frame and finds it whole, whatever the frame
## before left in it.
func _budget_in_a_physics_tick() -> void:
	var max_fps := Engine.max_fps
	Engine.max_fps = 60
	for i in 2:
		await process_frame
	# Eight milliseconds into a frame, there is less to spare.
	var began: int = Fracture._frame_began
	Fracture._frame_began = Time.get_ticks_usec() - 8000
	var late: int = Fracture.stroke_budget_us()
	Fracture._frame_began = began
	var guard := 0
	while Fracture._frame_began == began and guard < 20:
		await physics_frame
		guard += 1
	var fresh: int = Fracture.stroke_budget_us()
	_ok(guard < 20 and fresh > late,
			"A stroke in a physics tick budgeted against the frame before: %d us, after %d us" % [fresh, late])
	Engine.max_fps = max_fps


## Under a rate, a stroke that waited in a frame does not take the time of
## the other publishers of that frame: what it waited is already in what the
## frame spent, which is counted from the beginning of the frame.
func _publishers_after_a_wait() -> void:
	var max_fps := Engine.max_fps
	Engine.max_fps = 60
	for i in 2:
		await process_frame
	# As if a stroke had used the whole budget of this frame.
	Fracture._taken_frame = Engine.get_process_frames()
	Fracture._taken_us = Fracture.stroke_budget_us()
	var left: int = Fracture.publishing_left_us()
	_ok(left > Fracture.frame_budget_us / 2,
			"A stroke's wait left the other publishers %d us of the frame" % left)
	Fracture._taken_us = 0
	Fracture._taken_frame = -1
	Engine.max_fps = max_fps


## A source of the given size with an actor over it that hands its fragments
## to a pool, cut by slabs. One tile a step is not held back: the frame
## budget is what stops a stroke here.
func _pooled_actor(size: Vector3) -> Array:
	var source := MeshInstance3D.new()
	var box := BoxMesh.new()
	box.size = size
	source.mesh = box
	root.add_child(source)
	var pool := Debris.new()
	root.add_child(pool)
	var actor := _actor()
	actor.support_faces = 4
	actor.threaded = false
	actor.tiles_per_frame = 128
	actor.apply_budget_us = 50000
	actor.debris_pool = pool
	return [source, actor, pool]


## What the pool holds: the bodies in it and the parts on their way.
func _held(pool: Debris) -> int:
	var stats: Dictionary = pool.stats()
	return pool.active_count() + int(stats.queued) + int(stats.staged)


## A stroke made while the colliders of the stroke before are still built
## takes the debris pool selected then: the fragments it detaches reach the
## pool like those of any stroke.
func _stroke_while_colliding() -> void:
	var publishing: int = Fracture._publishing
	var frame_budget: int = Fracture.frame_budget_us
	Fracture.frame_budget_us = 1
	var fixture := _pooled_actor(Vector3(4, 4, 1.5))
	var actor: Fracture = fixture[1]
	var pool: Debris = fixture[2]
	_ok(actor.setup(fixture[0]), "Setup of the pooled actor failed %s" % [_errors])
	var fragments := _parts.size()
	_ok(actor.stroke(0, Vector3.ZERO, Vector3(4, 0.21, 1), 1), "The first cut was refused %s" % [_errors])
	var guard := 0
	while not actor.is_colliding() and actor.is_busy() and guard < 200:
		await process_frame
		guard += 1
	_ok(guard < 200 and actor.is_colliding() and _parts.size() == fragments + 1 and _held(pool) == 1,
			"The first cut left no colliders to build, or no fragment in the pool: %d frames, %d fragments, %d bodies; %s; %s; budget %d of %d, interval %d, max fps %d" % [
				guard, _parts.size() - fragments, _held(pool), actor.stats(), _errors, Fracture.stroke_budget_us(),
				Fracture.frame_budget_us, Fracture.frame_interval_us(), Engine.max_fps])
	_ok(actor.stroke(0, Vector3(0, -1.0, 0), Vector3(4, 0.21, 1), 1) and actor.is_busy()
			and _parts.size() == fragments + 1,
			"A stroke made while colliding was refused or published at once %s" % [_errors])
	await _wait(actor)
	_ok(_parts.size() == fragments + 2 and _held(pool) == 2,
			"A stroke made while colliding dropped its fragments: %d fragments, %d bodies" % [
				_parts.size() - fragments, _held(pool)])
	_ok(not actor.is_colliding() and not actor.is_busy() and not actor.is_eager()
			and Fracture._publishing == publishing and _errors.is_empty(),
			"A stroke made while colliding left work or an error behind: %s %d" % [_errors, Fracture._publishing])
	Fracture.frame_budget_us = frame_budget
	actor.free()
	pool.free()
	fixture[0].free()


## How many shown tiles have no collider, a disabled one, or one of another
## face count than their mesh.
func _colliders_of_other_faces(actor: Fracture) -> int:
	var other := 0
	for pos: Vector3i in actor._tiles._tiles:
		var nodes: Array = actor._tiles._tiles[pos]
		if nodes[1].shape == null or nodes[1].disabled \
				or nodes[0].mesh.get_faces().size() != nodes[1].shape.get_faces().size():
			other += 1
	return other


## A publication staged for a handoff to the pool that is aborted leaves the
## tiles shown before with the colliders of their own faces: the colliders
## the staged tiles deferred left with them.
func _aborted_handoff_keeps_colliders() -> void:
	var publishing: int = Fracture._publishing
	var frame_budget: int = Fracture.frame_budget_us
	Fracture.frame_budget_us = 1
	var fixture := _pooled_actor(Vector3(4, 4, 1.5))
	var actor: Fracture = fixture[1]
	var pool: Debris = fixture[2]
	_ok(actor.setup(fixture[0]), "Setup of the pooled actor failed %s" % [_errors])
	_ok(actor.stroke(0, Vector3.ZERO, Vector3(4, 0.21, 1), 1), "The first cut was refused %s" % [_errors])
	await _wait(actor)
	var shown: int = actor._tiles._tiles.size()
	# The stroke returns with its publication in steps, its handoff staged.
	_ok(actor.stroke(0, Vector3(0, -1.0, 0), Vector3(4, 0.21, 1), 1) and actor._batch != null,
			"The second cut left no staged handoff to cancel %s" % [_errors])
	pool.cancel(actor._batch)
	await _wait(actor)
	_ok(_errors == ["Debris handoff cancelled"], "The cancelled handoff failed otherwise: %s" % [_errors])
	var other := _colliders_of_other_faces(actor)
	_ok(shown > 0 and actor._tiles._tiles.size() == shown and actor._tiles.collision_left() == 0 and other == 0
			and not actor.is_busy() and not actor.is_eager() and actor.process_priority == 0
			and Fracture._publishing == publishing,
			"An aborted handoff changed the tiles shown or left them other colliders: %d tiles, %d before, %d without their own" % [
				actor._tiles._tiles.size(), shown, other])
	Fracture.frame_budget_us = frame_budget
	# The cancelled handoff failed the actor once, as it must.
	_errors.clear()
	actor.free()
	pool.free()
	fixture[0].free()


## An overload asked for in a handler of a publication, with the pool freed
## in the same handler, ends in an abort when its turn comes: the actor comes
## to rest instead of waiting on a destination that is gone.
func _overload_without_its_pool() -> void:
	var publishing: int = Fracture._publishing
	var fixture := _pooled_actor(Vector3(4, 3, 1.5))
	var actor: Fracture = fixture[1]
	var pool: Debris = fixture[2]
	pool.max_bodies = 8
	actor.threaded = true
	actor.tiles_per_frame = 1
	var seen := [0]
	var asked := [false]
	actor.changed.connect(func():
		seen[0] += 1
		if seen[0] == 2:
			asked[0] = actor.crush_overload(500000.0)
			pool.free())
	_ok(actor.setup(fixture[0]), "Setup of the pooled actor failed %s" % [_errors])
	_ok(actor.stroke(0, Vector3.ZERO, Vector3(4.0, 0.5, 1.5), 1), "The cut was refused %s" % [_errors])
	await _wait(actor)
	_ok(seen[0] == 1, "The cut published %d times" % seen[0])
	# A change of mode publishes with its colliders built at once, and the
	# actor is at rest while its handlers run.
	_ok(actor.switch_mode(1), "The change of mode was refused")
	await _wait(actor)
	_ok(asked[0] and not is_instance_valid(pool) and seen[0] == 2,
			"The handler of the publication did not ask for an overload: %s, %d publications" % [asked, seen[0]])
	_ok(not actor.is_busy() and not actor.is_eager() and Fracture._publishing == publishing
			and _errors == ["Debris destination was removed"],
			"An overload without its pool left the actor busy or failed otherwise: busy %s, %s" % [
				actor.is_busy(), _errors])
	# The pool that was gone failed the actor once, as it must.
	_errors.clear()
	actor.free()
	fixture[0].free()


## Connected before any actor: this runs ahead of the frame notes of the
## add-on, which the first stroke connects. In the first tick of a frame the
## beginning of that frame is not noted yet.
func _stroke_ahead_of_the_frame() -> void:
	if not is_instance_valid(_early_actor):
		return
	var actor: Fracture = _early_actor
	_early_actor = null
	if Time.get_ticks_usec() - Fracture._frame_began < Fracture.frame_interval_us() - 2000:
		return  # A later tick of a frame that began already.
	actor.stroke(0, _early_point, Vector3(1.2, 0.3, 0.3), 1)
	_early_budget = Fracture.stroke_budget_us()


## A stroke issued before the add-on notes the beginning of its frame, as one
## from a subscriber of the physics frame connected before the first actor,
## finds the budget of its frame whole. The frame before began one interval
## ago: that is not what this frame spent.
func _stroke_ahead_of_the_frame_note() -> void:
	var max_fps := Engine.max_fps
	Engine.max_fps = 60
	for i in 3:
		await process_frame
	var source := MeshInstance3D.new()
	var box := BoxMesh.new()
	box.size = Vector3(1, 1, 1)
	source.mesh = box
	source.position = Vector3(40, 5, 3)
	root.add_child(source)
	var actor := _actor()
	actor.activation = Fracture.Activation.EAGER
	actor.threaded = false
	_ok(actor.setup(source), "Setup of the eager actor failed %s" % [_errors])
	await _wait(actor)
	_early_point = source.position
	var tries := 0
	_early_budget = -1
	while _early_budget < 0 and tries < 30:
		_early_actor = actor
		await physics_frame
		tries += 1
	_ok(_early_budget > 0, "A stroke ahead of its frame's note found a budget of %d us, in %d tries" % [_early_budget, tries])
	await _wait(actor)
	_ok(tries < 30 and not actor.is_busy() and _errors.is_empty(),
			"A stroke ahead of its frame's note left work or an error behind: busy %s, %s" % [actor.is_busy(), _errors])
	Engine.max_fps = max_fps
	actor.free()
	source.free()


## The warm-up draws under the camera of the player a mesh in the layout of
## a tile, in both layouts, under every distinct material of a publication,
## for the game to free with its loading screen.
func _tile_warm_up() -> void:
	var camera := Camera3D.new()
	root.add_child(camera)
	var first := StandardMaterial3D.new()
	var second := StandardMaterial3D.new()
	var holder: Node3D = Tiles.warm_up(camera, [first, first, second, null, "not a material"])
	_ok(holder.get_parent() == camera and holder.get_child_count() == 4,
			"The warm-up draws two samples under each material: %d nodes" % holder.get_child_count())
	var layouts := [0, 0]
	var under := {first: 0, second: 0}
	for visual in holder.get_children():
		if visual is MeshInstance3D and visual.mesh is ArrayMesh and visual.mesh.get_surface_count() == 1:
			layouts[int(visual.mesh.surface_get_format(0) & Mesh.ARRAY_FORMAT_TEX_UV2 != 0)] += 1
			if under.has(visual.material_override):
				under[visual.material_override] += 1
	_ok(layouts == [2, 2] and under[first] == 2 and under[second] == 2,
			"The samples of the warm-up: %s layouts, %s" % [layouts, under])
	holder.free()
	_ok(not is_instance_valid(holder), "The warm-up node is freed with the loading screen")
	camera.free()


func _run() -> void:
	create_timer(60).timeout.connect(func(): quit(2))
	_shared_collision()
	if "--helpers" in OS.get_cmdline_user_args():
		quit(0 if _failures == 0 else 1)
		return
	if not ClassDB.class_exists("RivenVolume"):
		push_error("Build the RivenVolume extension before running this check")
		quit(1)
		return
	await _wall()
	_ok(_errors.is_empty(), "Unexpected wall errors %s" % [_errors])
	await _cylinder()
	_ok(_errors.is_empty(), "Unexpected cylinder errors %s" % [_errors])
	await _scale_roundtrip()
	_ok(_errors.is_empty(), "Unexpected scale round-trip errors %s" % [_errors])
	await _joined_blocks()
	_ok(_errors.is_empty(), "Unexpected joined-block errors %s" % [_errors])
	await _split_edge()
	_ok(_errors.is_empty(), "Unexpected split-edge errors %s" % [_errors])
	await _turned_triangle()
	_ok(_errors.is_empty(), "Unexpected turned-triangle errors %s" % [_errors])
	await _reentered_actor()
	_ok(_errors.is_empty(), "Unexpected re-entry errors %s" % [_errors])
	await _served_strokes()
	_ok(_errors.is_empty(), "Unexpected eager-stroke errors %s" % [_errors])
	await _waited_strokes()
	_ok(_errors.is_empty(), "Unexpected waited-stroke errors %s" % [_errors])
	await _budget_in_a_physics_tick()
	_ok(_errors.is_empty(), "Unexpected physics-tick errors %s" % [_errors])
	await _publishers_after_a_wait()
	_ok(_errors.is_empty(), "Unexpected publisher-budget errors %s" % [_errors])
	await _stroke_while_colliding()
	_ok(_errors.is_empty(), "Unexpected colliding-stroke errors %s" % [_errors])
	await _aborted_handoff_keeps_colliders()
	_ok(_errors.is_empty(), "Unexpected aborted-handoff errors %s" % [_errors])
	await _overload_without_its_pool()
	_ok(_errors.is_empty(), "Unexpected pool-less overload errors %s" % [_errors])
	await _stroke_ahead_of_the_frame_note()
	_ok(_errors.is_empty(), "Unexpected early-stroke errors %s" % [_errors])
	_tile_warm_up()
	_ok(_errors.is_empty(), "Unexpected warm-up errors %s" % [_errors])
	_vertex_channels()
	for i in 5:
		await process_frame
	_ok(Fracture._publishing == 0, "Actors are still counted as publishing: %d" % Fracture._publishing)
	if _failures == 0:
		print("FRACTURE PASS, %d preparations, %d mesh and collision updates" % [_prepared, _changed])
	quit(0 if _failures == 0 else 1)
