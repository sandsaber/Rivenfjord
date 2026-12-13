extends SceneTree
## Load the Blender fixture from a public glTF file, using no editor import cache.
const Fracture = preload("res://addons/rivenfjord/fracture.gd")
const LAYER := 8
var failures := 0


func _initialize() -> void:
	_run.call_deferred()


func _check(condition: bool, label: String) -> void:
	if not condition:
		failures += 1
		push_error(label)


func _settle(actor: Fracture) -> void:
	var deadline := Time.get_ticks_msec() + 20000
	while actor.is_busy() and Time.get_ticks_msec() < deadline:
		await process_frame
	_check(not actor.is_busy(), "Timed out waiting for the object")
	for i in 3:
		await physics_frame


func _hit(source: Node3D, x: float) -> Dictionary:
	var query := PhysicsRayQueryParameters3D.create(
			source.to_global(Vector3(x, 1.5, 2)), source.to_global(Vector3(x, 1.5, -2)), LAYER)
	return source.get_world_3d().direct_space_state.intersect_ray(query)


func _run() -> void:
	var args := OS.get_cmdline_user_args()
	if args.is_empty():
		push_error("Pass the absolute path to the panel fixture after --")
		quit(1)
		return
	var doc := GLTFDocument.new()
	var state := GLTFState.new()
	if doc.append_from_file(args[0], state) != OK:
		push_error("Could not load the glTF panel")
		quit(1)
		return
	var scene := doc.generate_scene(state)
	root.add_child(scene)
	var sources := scene.find_children("*", "MeshInstance3D", true, false)
	if scene is MeshInstance3D:
		sources.append(scene)
	if sources.size() != 1:
		push_error("Expected one static panel")
		quit(1)
		return
	var source: MeshInstance3D = sources[0]
	source.position = Vector3(3, 1, -6)
	source.rotation.y = 0.53
	source.scale = Vector3(1.3, 1.0, 0.8)
	_check(source.mesh.get_surface_count() == 2, "Two Blender material surfaces required")
	var tile: BaseMaterial3D = source.get_active_material(0)
	var trim: BaseMaterial3D = source.get_active_material(1)
	_check(tile != null and tile.albedo_texture != null, "Missing embedded Blender texture")
	_check(trim != null and trim.albedo_color.r > trim.albedo_color.g and trim.albedo_color.g > trim.albedo_color.b
			and trim.metallic > 0.3, "Missing ochre metal finish")
	var inner := StandardMaterial3D.new()
	inner.albedo_color = Color("734525")
	for mode in [0, 1]:
		var actor := Fracture.new()
		actor.pitch = 0.1
		actor.mode = mode
		actor.interior_material = inner
		actor.support_faces = -1
		actor.max_emitters = 0
		root.add_child(actor)
		_check(actor.setup(source), "Failed to attach to imported mesh")
		await _settle(actor)
		_check(actor.solid_count() == -1 and source.layers != 0, "Converted before first hit")
		var ray := _hit(source, 0)
		if ray.is_empty():
			push_error("Initially missing collision")
			quit(1)
			return
		_check(actor.sculpt(ray.position, ray.normal, 0.85, false), "Cut rejected")
		await _settle(actor)
		_check(source.layers == 0 and _hit(source, 0).is_empty() and not _hit(source, 1.55).is_empty(),
				"Unexpected collision after cut")
		var seen := {}
		var spread := Rect2()
		var first := true
		for node in actor.get_node("Tiles").get_children():
			if node is MeshInstance3D:
				for i in node.mesh.get_surface_count():
					var mat: Material = node.get_active_material(i)
					seen[mat] = true
					if mat == tile:
						var uv: PackedVector2Array = node.mesh.surface_get_arrays(i)[Mesh.ARRAY_TEX_UV]
						for p in uv:
							if first:
								spread = Rect2(p, Vector2.ZERO)
								first = false
							spread = spread.expand(p)
		_check(seen.has(tile) and seen.has(trim) and seen.has(inner), "Missing surface or cut material")
		_check(spread.size.x > 0.85 and spread.size.y > 0.85, "Lost texture coordinates")
		var snapshot := actor.snapshot()
		_check(not snapshot.is_empty(), "Missing saved changes")
		print("IMPORT mode=", mode, " materials=", seen.size(), " uv=", spread, " stats=", actor.stats())
		_check(actor.stroke(2, actor.global_position, Vector3.ONE * 12.0), "Could not restore imported panel")
		await _settle(actor)
		_check(actor.initial_solid_count == actor.solid_count(), "Incomplete panel restoration")
		for node in actor.get_node("Tiles").get_children():
			if node is MeshInstance3D:
				for i in node.mesh.get_surface_count():
					_check(node.get_active_material(i) in [tile, trim], "Unexpected cut material on a repaired edge")
		actor.free()
		await process_frame
		await physics_frame
		actor = Fracture.new()
		actor.pitch = 0.1
		actor.support_faces = -1
		root.add_child(actor)
		_check(actor.setup(source, snapshot), "Could not reload imported object")
		await _settle(actor)
		_check(_hit(source, 0).is_empty() and not _hit(source, 1.55).is_empty(), "Lost opening on reload")
		actor.free()
		await process_frame
		await physics_frame
	scene.free()
	if failures == 0:
		print("IMPORT PASS")
	quit(0 if failures == 0 else 1)
