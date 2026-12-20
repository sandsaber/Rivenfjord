extends SceneTree
## Exercise the same keys, picking, coordinated handoff and district restore as play.
const World = preload("res://world.tscn")
var world
var failed := false
var focus := Vector3.ZERO


func _initialize() -> void:
	_run.call_deferred()


func _check(ok: bool, label: String) -> void:
	if not ok:
		failed = true
		push_error(label)


func _idle() -> void:
	while not world.playing or world.fortress.is_busy():
		await process_frame
	await physics_frame


func _pulse(key: int) -> void:
	world.explorer.place(focus + Vector3.FORWARD * 2.0, focus)
	var event := InputEventKey.new()
	event.physical_keycode = key
	event.pressed = true
	world._input(event)
	for i in 30:
		await physics_frame
		if world.action == 0:
			break
	await _idle()
	_check(world.action == 0 and world.dirty, "Element key was not applied")


func _run() -> void:
	create_timer(90.0).timeout.connect(func(): quit(2))
	world = World.instantiate()
	world.set_meta("test_controls", true)
	root.add_child(world)
	await _idle()
	var district = world.fortress
	var panel = district.actor("DoorL")
	focus = panel.to_global(Vector3(0.75, 0.75, 0.0))
	world.radius_index = 1
	var probe: Vector3 = panel.to_local(focus) + Vector3.FORWARD * .125
	_check(panel.substrate() == 2, "Expected timber")
	await _pulse(KEY_Y)
	if not panel.volume or not panel.volume.is_ready():
		push_error("No timber field at the target")
		world.stop(1)
		return
	var initial: int = panel.solid_count()
	_check(panel.volume.stats().element_samples > 0, "Water did not reach wood")
	var saved: Dictionary = district.snapshot()
	_check(district.restore(saved), "Could not reload wet wood")
	await _idle()
	panel = district.actor("DoorL")
	_check(panel.volume.stats().element_samples > 0, "Moisture lost on reload")
	await _pulse(KEY_T)
	await _pulse(KEY_T)
	_check(panel.volume.material_at(probe, 2) == 2, "Wet wood charred too early")
	await _pulse(KEY_T)
	_check(panel.volume.material_at(probe, 2) == 7, "Heat failed to char the panel")
	_check(panel.solid_count() == initial, "Heat changed occupied geometry")
	_check(panel.volume.relative_mass(2) < initial * pow(panel.pitch, 3) * RivenVolume.material_density_scale(2),
		"Charred material retained its original mass")
	_check(panel.material_for(-8) == district.citadel.charred_wood(), "Missing charred finish")
	var delta: PackedByteArray = panel.volume.delta()
	_check(RivenVolume.delta_mode(delta, false) == 0, "Checkpoint validation rejected the panel")
	_check(district.restore(district.snapshot()), "Could not reload charred wood")
	await _idle()
	panel = district.actor("DoorL")
	_check(panel.volume.delta() == delta, "Reload changed the charred wood")
	_check(panel.stroke(2, focus, Vector3.ONE * 1.2), "Repair rejected")
	await _idle()
	_check(panel.volume.material_at(probe, 2) == 2 and panel.volume.stats().element_samples == 0,
		"Repair left damaged samples")
	_check(district.stats().failed == 0 and district.stats().handoff.max_skew == 0, "Invalid handoff")
	if not failed:
		print("ELEMENTS PASS ", root.world_3d.direct_space_state.get_class(), " samples=", initial)
	world.stop(int(failed))
