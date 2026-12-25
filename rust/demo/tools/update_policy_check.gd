extends SceneTree
## Check the common switch, isolated controls and existing lab overrides.
const Policy = preload("res://mine/update_policy.gd")


class Probe extends Node3D:
	var hybrid := preload("res://mine/hybrid.gd").new()
	var adaptive_grid := false


func _initialize() -> void:
	var reference := "--reference-updates" in OS.get_cmdline_user_args()
	var updates := Policy.new()
	var drain := Probe.new()
	updates.apply_to_drain(drain)
	var ok := updates.dense_steps == reference and updates.prefetch != reference
	ok = ok and updates.warm_shapes != reference and drain.hybrid.enabled
	ok = ok and drain.hybrid.adaptive != reference and drain.hybrid.upload.full == reference
	ok = ok and not drain.adaptive_grid
	Policy.new(PackedStringArray(["--grid-water", "--adaptive-grid"])).apply_to_drain(drain)
	Policy.new(PackedStringArray()).apply_to_drain(drain)
	ok = ok and not drain.hybrid.enabled and drain.adaptive_grid
	drain.free()
	if ok:
		print("UPDATE POLICY PASS")
	quit(int(not ok))
