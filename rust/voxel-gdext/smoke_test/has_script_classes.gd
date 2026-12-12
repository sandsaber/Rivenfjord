extends SceneTree

# The editor has not created extension_list.cfg in a clean checkout.
const EXTENSION := preload("res://voxel_gdext.gdextension")
## Require the exact opt-in class set even when no editor import has run.

func _initialize() -> void:
	var expected := OS.get_cmdline_user_args()
	var present: bool = (
		ClassDB.class_exists("VoxelGeneratorScript")
		and ClassDB.class_exists("VoxelStreamScript")
	)
	print("script-classes: ", "present" if present else "absent")
	if expected.size() == 1:
		for class_name_ in ["VoxelGeneratorScript", "VoxelStreamScript"]:
			if ClassDB.class_exists(class_name_) != (expected[0] == "present"):
				push_error("Unexpected registration of %s for this build" % class_name_)
				quit(1)
				return
	quit(0)
