extends SceneTree
## Capture at 60 physics ticks/s. Use a fresh directory. Append --high
## for full detail and --cold to include preparation after the cuts.
## Append --notches for eccentric partial cuts under load instead of
## severing the supports. The unchanged script can also record a reference
## with an older checkout by passing --reference together with --notches.
## Append --orbit for a slow camera arc. The first draw number also lets
## a capture with --write-movie align engine audio to the saved frames.
## Example from rust/
## godot --path demo --fixed-fps 60 --resolution 1920x1080 --audio-driver Dummy \
##     --script "$PWD/scripts/capture-castle.gd" -- /tmp/castle-frames
const World = preload("res://world.tscn")
const Bench = preload("res://tools/coast_bench.gd")
const FRAMES := 720
const CUT := 45
var _failed := false
# Leave a connected, off-centre bearing on each part. The same cuts run
# against the previous library for comparison. No impulse is applied.
const NOTCHES := {
	"RavenBase": Vector3.FORWARD,
	"BeaconBase": Vector3.FORWARD,
	"SaltBase": Vector3.RIGHT,
	"WatchBase": Vector3.LEFT,
	"NorthFoot0": Vector3.FORWARD,
	"NorthFoot1": Vector3.FORWARD,
	"Pier1": Vector3.FORWARD,
	"Pier2": Vector3.FORWARD,
}


func _notch(part, side: Vector3) -> bool:
	var box: AABB = part.source_mesh.get_aabb()
	var half := box.size * .5
	var at := box.get_center()
	at.y = box.end.y - 2.625
	# Offset the brush to leave either 33.5% or 44% of the width.
	at += side * half * (.88 if part.debris_source_id in ["RavenBase", "SaltBase", "WatchBase", "Pier2", "NorthFoot1"] else .67)
	half.y = .875
	return part.stroke(0, part.to_global(at), half, 1)


func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	var args := OS.get_cmdline_user_args()
	if args.is_empty() or not args[0].is_absolute_path() or DisplayServer.get_name() == "headless":
		printerr("Capture requires a display and an absolute output directory")
		quit(2)
		return
	var output := args[0]
	if DirAccess.dir_exists_absolute(output) or DirAccess.make_dir_recursive_absolute(output) != OK:
		printerr("Choose a new directory for the recording")
		quit(2)
		return
	var world = World.instantiate()
	world.set_meta("test_controls", true)
	world.args = PackedStringArray(["--profile=high" if args.has("--high") else "--profile=medium"])
	root.add_child(world)
	world.demo_mode = "capture"
	var fort = world.fortress
	fort.failed.connect(func(reason: String):
		printerr("District rejected a change: ", reason)
		_failed = true)
	var notches := args.has("--notches")
	var supports: Array = NOTCHES.keys() if notches else Array(Bench.SUPPORTS)
	var deadline := Time.get_ticks_msec() + 30000
	while (not world.playing or fort.is_busy()) and Time.get_ticks_msec() < deadline:
		await process_frame
	if not world.playing or fort.is_busy() or _failed:
		world.stop(1)
		return
	world.hud.visible = false
	world.hud.hud_hidden = true
	world.explorer.camera.fov = 51 if args.has("--orbit") else 49
	world.explorer.place(Vector3(-21, 43, -116), Vector3(-55, 29, -65))
	if not args.has("--cold"):
		for id in supports:
			if not fort.actor(id).prepare():
				_failed = true
	for i in 120:
		await process_frame
	while fort.is_busy() and Time.get_ticks_msec() < deadline:
		await process_frame
	if fort.is_busy() or _failed:
		world.stop(1)
		return
	print("CASTLE ", root.world_3d.direct_space_state.get_class(), " ", VoxelEngine.get_version_git_hash(),
		" fps=", Engine.physics_ticks_per_second, " supports=", supports)
	var crushed := 0
	var orbit := args.has("--orbit")
	var start := Engine.get_physics_frames()
	for i in FRAMES:
		if orbit:
			var t := smoothstep(0.0, 1.0, float(i) / (FRAMES - 1))
			var target := Vector3(-55, 30, -63)
			var offset := Vector3(34, 13, -53).rotated(Vector3.UP, lerpf(-.22, .28, t))
			world.explorer.place(target + offset * lerpf(.96, .82, t), target - Vector3.UP * (5.0 * t))
		if i == CUT:
			for id in supports:
				var accepted: bool = _notch(fort.actor(id), NOTCHES[id]) if notches else fort.break_support(id)
				if not accepted:
					_failed = true
		if notches:
			var stats: Dictionary = fort.stats()
			if stats.crushed != crushed:
				crushed = stats.crushed
				print("SECTION ", i, " ", stats.get("last_failure", {}))
		await RenderingServer.frame_post_draw
		var frame := root.get_texture().get_image()
		if i == 0:
			print("CAPTURE frames=", FRAMES, " size=", frame.get_size(), " profile=", world.profile,
				" cold=", args.has("--cold"), " first_draw=", Engine.get_frames_drawn(),
				" first_process=", Engine.get_process_frames(), " interpolation=", physics_interpolation)
		if Engine.get_physics_frames() != start + i or frame.save_jpg(output.path_join("%04d.jpg" % i), .96) != OK:
			printerr("Capture failed at frame ", i)
			world.stop(1)
			return
		await process_frame
	print("CASTLE END ", fort.stats())
	if "feedback" in fort and fort.feedback:
		print("FEEDBACK breaks=", fort.feedback.breaks, " contacts=", fort.feedback.contacts,
			" warnings=", fort.feedback.warnings.size())
	var reference := notches and args.has("--reference")
	var end: Dictionary = fort.stats()
	var passed: bool = end.collapsed > 0 and (not notches or crushed > 0)
	if reference:
		passed = end.edits >= supports.size()
	world.stop(1 if _failed or end.failed or end.handoff.rejected or not passed else 0)
