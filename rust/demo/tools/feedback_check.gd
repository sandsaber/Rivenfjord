extends SceneTree
## A real delayed failure, a repair and a contact repeated in the same manifold.
const District = preload("res://fortress/district.gd")
const Effects = preload("res://addons/rivenfjord/fracture_effects.gd")
var district := District.new()
var failed := false
var heard := 0


func _initialize() -> void:
	_run.call_deferred()


func _check(ok: bool, label: String) -> void:
	if not ok:
		failed = true
		push_error(label)


func _settle() -> void:
	while district.is_busy():
		await process_frame
		OS.delay_msec(1)


func _weaken(pier) -> void:
	var box: AABB = pier.source_mesh.get_aabb()
	var half := box.size * .5
	half.y = .22
	for offset in [Vector3(.32, 0, 0), Vector3(0, 0, .32)]:
		_check(pier.stroke(0, pier.to_global(box.get_center() + offset), half, 1), "Partial cut")
	while not district.feedback.warnings.has("Pier1"):
		await process_frame
		OS.delay_msec(1)
	var warning: Dictionary = district.feedback.warnings.Pier1
	_check(not warning.tiles.is_empty(), "No tile at the failure height")
	var previous: float = warning.material.get_shader_parameter("strain")
	await physics_frame
	await physics_frame
	_check(warning.material.get_shader_parameter("strain") > previous, "Crack did not grow")
	for tile in warning.tiles:
		_check(tile.is_visible_in_tree() and tile.material_overlay == warning.material, "Missing crack")


func _run() -> void:
	create_timer(45.0).timeout.connect(func(): quit(2))
	var generator := VoxelGeneratorFjord.new()
	generator.seed = 731
	root.add_child(district)
	district.feedback = District.Feedback.new()
	district.feedback.sound.connect(func(_at, _id, _strength, _landing): heard += 1)
	district.setup(generator, {})
	await _settle()
	var pier := district.actor("Pier1")
	var core := pier.material_for(-1)
	pier.material_id = 5
	_check(pier.material_for(-1) == core and pier.material_for(-6) != core, "Brush changed the cut finish")
	var timber := district.actor("DoorL")
	_check(timber.material_for(-1).normal_enabled and timber.material_for(-1) != core, "Wood lost its grain")
	await _weaken(pier)
	_check(pier.stroke(2, pier.global_position, Vector3.ONE * 12), "Repair rejected")
	await _settle()
	_check(district.feedback.warnings.is_empty() and not heard, "Repair left a crack or played a break")
	await _weaken(pier)
	await _settle()
	_check(district.feedback.warnings.is_empty() and district.feedback.breaks == 1, "Failure cue count")
	_check(district.stats().crushed == 1 and district.stats().handoff.max_skew == 0, "Invalid physical publication")
	_check(heard == district.feedback.contacts + 1, "Repeated sound")
	var before := heard
	var total := district.debris.active_count()
	var point := Vector3(100, 0, 0)
	district.feedback.landing(point, Vector3.UP, 2, 500000)
	district.feedback.landing(point, Vector3.UP, 2, 500000)
	_check(heard == before + 1 and total == district.debris.active_count(), "Duplicate impact or physical particles")
	_check(district.feedback.get_child_count() <= District.Feedback.MAX_EMITTERS, "Particle budget exceeded")
	var saved := district.snapshot()
	_check(district.restore(saved), "Restore rejected")
	await _settle()
	_check(district.feedback.breaks == 1 and district.feedback.warnings.is_empty(), "Restore replayed a break")
	var holder := Node3D.new()
	root.add_child(holder)
	Effects.burst(holder, point, 2, .5, 5, false, Vector3.RIGHT, .9)
	var splinter: CPUParticles3D = holder.get_child(0)
	_check(splinter.direction == Vector3.RIGHT and splinter.mesh.size.x > 3 * splinter.mesh.size.y, "Splinter axis")
	holder.free()
	if not failed:
		print("FEEDBACK PASS ", root.world_3d.direct_space_state.get_class())
	quit(int(failed))
