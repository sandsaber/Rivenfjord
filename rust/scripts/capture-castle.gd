extends SceneTree
## Capture at 60 physics ticks/s. Use a fresh directory. Append --high
## for full detail and --cold to include preparation after the cuts.
## Example from rust/
## godot --path demo --fixed-fps 60 --resolution 1920x1080 --audio-driver Dummy \
##     --script "$PWD/scripts/capture-castle.gd" -- /tmp/castle-frames
const World = preload("res://world.tscn")
const Bench = preload("res://tools/coast_bench.gd")
const FRAMES := 720
const CUT := 45
var _failed := false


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
	fort.failed.connect(func(_reason: String): _failed = true)
	var deadline := Time.get_ticks_msec() + 30000
	while (not world.playing or fort.is_busy()) and Time.get_ticks_msec() < deadline:
		await process_frame
	if not world.playing or fort.is_busy() or _failed:
		world.stop(1)
		return
	world.hud.visible = false
	world.hud.hud_hidden = true
	world.explorer.camera.fov = 49
	world.explorer.place(Vector3(-21, 43, -116), Vector3(-55, 29, -65))
	if not args.has("--cold"):
		for id in Bench.SUPPORTS:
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
		" fps=", Engine.physics_ticks_per_second, " supports=", Bench.SUPPORTS)
	var start := Engine.get_physics_frames()
	for i in FRAMES:
		if i == CUT:
			for id in Bench.SUPPORTS:
				if not fort.break_support(id):
					_failed = true
		await RenderingServer.frame_post_draw
		var frame := root.get_texture().get_image()
		if i == 0:
			print("CAPTURE frames=", FRAMES, " size=", frame.get_size(), " profile=", world.profile,
				" cold=", args.has("--cold"))
		if Engine.get_physics_frames() != start + i or frame.save_jpg(output.path_join("%04d.jpg" % i), .96) != OK:
			printerr("Capture failed at frame ", i)
			world.stop(1)
			return
		await process_frame
	print("CASTLE END ", fort.stats())
	world.stop(1 if _failed or fort.stats().collapsed == 0 else 0)
