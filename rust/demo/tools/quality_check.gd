extends SceneTree
## The profiles of quality.gd: the table of the classifier, by threads, by
## memory and by adapter; the settings a terrain, its viewer and the viewport
## read back after `apply` of each profile; what each profile streams at three
## poses, the one the demo opens with and two of the explore route of
## `tools/coast_bench.gd`, its meshes and its colliders by level of detail, and
## its load there, the vertices of the meshes the terrain shows and the
## instances the flora plants, each as a share of what `high` has; and the
## profile `auto` picks on this machine, with what the machine gave to decide
## it. One `QUALITY` line each, a `QUALITY hold` line for each share at a
## pose, saying of each profile whether it is within the fraction the check
## fails on, and a `QUALITY target` line for the terrain at a pose, saying of
## each profile whether it has reached the share it is to reach one day, which
## fails nothing. The last line counts the checks: `QUALITY PASS` when every
## one holds and the status 0, `QUALITY FAIL` with the number of those that do
## not and the status 1. On a machine with a quota of one CPU on two cores,
## the scope of COAST_BENCH.md, the `auto` line names `low`.
const Quality := preload("res://quality.gd")
## The poses the load is taken at: the one the demo opens with, the shore by
## the grotto and the west of the fortress, the first, second and fifth of the
## nine poses of the explore route: the three at which four levels are the
## largest share of the five of `high`.
const POSES := [Vector3(11, 24, 20), Vector3(7, 9, -23), Vector3(-84, 36, -77)]
const QUIET_USEC := 500_000
const SETTLE_USEC := 60_000_000
const WATCH_SEC := 200
## A machine that is only what the column says: more threads and memory than
## the highest profile needs, and an adapter whose name says nothing.
const PLENTY_THREADS := 128
const PLENTY_MB := 16384
## What each profile asks, written here apart from the tables: `apply` reads
## back as this.
const ASKED := {
	"low": {"lod_count": 4, "lod_distance": 24, "secondary_lod_distance": 24,
		"collision_lod_count": 1, "view_distance": 128},
	"medium": {"lod_count": 4, "lod_distance": 24, "secondary_lod_distance": 24,
		"collision_lod_count": 1, "view_distance": 128},
	"high": {"lod_count": 5, "lod_distance": 24, "secondary_lod_distance": 24,
		"collision_lod_count": 2, "view_distance": 192},
}
const RENDERED := {
	"low": {"scale_3d": 0.75, "screen_space_aa": Viewport.SCREEN_SPACE_AA_DISABLED},
	"medium": {"scale_3d": 1.0, "screen_space_aa": Viewport.SCREEN_SPACE_AA_FXAA},
	"high": {"scale_3d": 1.0, "screen_space_aa": Viewport.SCREEN_SPACE_AA_FXAA},
}
## The most of `high` a profile may have at one pose of the viewer, as a
## fraction: no more than half of the instances the flora plants for `low` and
## than three quarters for `medium`, and no more than four fifths of the
## vertices of the meshes the terrain shows for either. Five levels on
## `medium` again would exceed the last, and fail.
const MOST := {
	"flora_instances": {"low": [1, 2], "medium": [3, 4]},
	"terrain_vertices": {"low": [4, 5], "medium": [4, 5]},
}
## The share of the vertices of the terrain of `high` a profile is to reach
## one day, as a fraction: half for `low` and three quarters for `medium`.
## Not from the settings of a terrain: a level takes at least one chunk of
## distance and the last one at least its chunk around the viewer
## (`lod_clipbox.rs` of voxel-core), so over the nine poses of the route four
## levels are 70 to 77 per cent of the five of `high`, and three, which end
## the terrain within sight, 36 to 56. The check says of each pose whether a
## profile is there and fails on none of it; COAST_BENCH.md has the numbers.
const TARGET := {"low": [1, 2], "medium": [3, 4]}
const BY_THREADS := {1: "low", 2: "low", 4: "low", 8: "medium", 16: "high", 5: "medium",
	15: "medium", 128: "high"}
const BY_MEMORY := {2048: "low", 4095: "low", 4096: "medium", 8191: "medium",
	8192: "high", 32768: "high"}
const BY_ADAPTER := {"": "high", "NVIDIA GeForce RTX 4070": "high",
	"AMD Radeon RX 7800 XT": "high", "llvmpipe (LLVM 19.1.5, 256 bits)": "low",
	"Google SwiftShader": "low", "Intel(R) UHD Graphics 620": "medium",
	"AMD Radeon(TM) Graphics": "medium", "Apple M2 Pro": "medium",
	"Apple M4 Pro (Apple9)": "high", "Apple M4 (Apple9)": "medium",
	"Qualcomm Adreno 740": "medium"}
## The lowest of what the three say, and a memory that is not known.
const LOWEST := [[16, 4096, "", "medium"], [16, PLENTY_MB, "Intel(R) UHD Graphics 620", "medium"],
	[4, PLENTY_MB, "NVIDIA GeForce RTX 4070", "low"], [PLENTY_THREADS, 2048, "llvmpipe", "low"],
	[8, 0, "", "medium"], [14, 49152, "Apple M4 Pro (Apple9)", "high"], [14, 49152, "Apple M4 Max", "medium"]]

var failed := false
## The checks made, and how many of them did not hold.
var checks := 0
var failed_checks := 0


func _initialize() -> void:
	_run.call_deferred()


# Not a path to quit: the shutdown of a terrain whose pool never empties
# waits for that pool, so the process is ended where it stands.
func _watchdog() -> void:
	push_error("quality_check: not finished in %d seconds" % WATCH_SEC)
	OS.kill(OS.get_process_id())


func _check(ok: bool, label: String) -> void:
	checks += 1
	if not ok:
		failed = true
		failed_checks += 1
		push_error(label)


# One line a value of the column, the other two those of the highest profile.
func _classify(column: String, expected: Dictionary, asked: Callable) -> void:
	for value in expected:
		var profile: String = asked.call(value)
		print("QUALITY classify %s=%s -> %s" % [column, value, profile])
		_check(profile == expected[value],
			"classify with %s=%s gave %s, not %s" % [column, value, profile, expected[value]])


func _read_back() -> void:
	for profile in Quality.PROFILES:
		var terrain := VoxelLodTerrain.new()
		var viewer := VoxelViewer.new()
		Quality.apply(profile, terrain, viewer, root)
		var read := {"lod_count": terrain.get_lod_count(),
			"lod_distance": int(terrain.get_lod_distance()),
			"secondary_lod_distance": int(terrain.get_secondary_lod_distance()),
			"collision_lod_count": terrain.get_collision_lod_count(),
			"view_distance": viewer.view_distance}
		var scale := root.scaling_3d_scale
		var smoothing := root.screen_space_aa
		var rendered: Dictionary = RENDERED[profile]
		print("QUALITY apply %s lod_count=%d lod_distance=%d secondary_lod_distance=%d collision_lod_count=%d view_distance=%d scale_3d=%.2f screen_space_aa=%d" % [
			profile, read.lod_count, read.lod_distance, read.secondary_lod_distance,
			read.collision_lod_count, read.view_distance, scale, smoothing])
		_check(read == ASKED[profile], "%s reads back %s, not %s" % [profile, read, ASKED[profile]])
		_check(Quality.TERRAIN[profile] == ASKED[profile],
			"the table asks %s of %s, not %s" % [Quality.TERRAIN[profile], profile, ASKED[profile]])
		_check(is_equal_approx(scale, float(rendered.scale_3d)),
			"%s has the viewport render 3D at %.2f, not %s" % [profile, scale, rendered.scale_3d])
		_check(smoothing == int(rendered.screen_space_aa),
			"%s has the viewport smooth edges in screen space with %d, not %d" % [
			profile, smoothing, rendered.screen_space_aa])
		_check(Quality.RENDER[profile] == rendered,
			"the table asks %s of the viewport on %s, not %s" % [Quality.RENDER[profile], profile, rendered])
		_check(is_equal_approx(viewer.view_distance_vertical_ratio, .4),
			"%s moved the vertical ratio of the viewer" % profile)
		terrain.free()
		viewer.free()


# What `profile` streams at `pose`, once the pool is empty and no block has
# come for half a second: its meshes and its colliders, counted by level of
# detail, and the vertices of its meshes.
func _streamed(profile: String, pose: Vector3) -> Dictionary:
	var terrain := VoxelLodTerrain.new()
	var viewer := VoxelViewer.new()
	var field := VoxelGeneratorFjord.new()
	field.seed = 731
	var stream := VoxelStreamRegionFiles.new()
	stream.directory = "user://test-%s/terrain" % OS.get_process_id()
	stream.region_size_po2 = 4
	Quality.apply(profile, terrain, viewer, root)
	terrain.voxel_bounds = AABB(Vector3(-8192, -256, -8192), Vector3(16384, 512, 16384))
	terrain.set_generator(field)
	terrain.set_stream(stream)
	terrain.set_threaded_update_enabled(true)
	terrain.set_collision_update_delay(0)
	viewer.position = pose
	terrain.add_child(viewer)
	root.add_child(terrain)
	var start := Time.get_ticks_usec()
	var busy := start
	var held := 0
	while held == 0 or Time.get_ticks_usec() - busy < QUIET_USEC:
		if Time.get_ticks_usec() - start >= SETTLE_USEC:
			_check(false, "The %s terrain did not calm down at %s in %d seconds" % [
				profile, pose, SETTLE_USEC / 1000000])
			break
		await process_frame
		if VoxelEngine.get_pending_count() > 0 or terrain.get_mesh_block_count() != held:
			busy = Time.get_ticks_usec()
		held = terrain.get_mesh_block_count()
	var meshes := {}
	var colliders := {}
	var vertices := 0
	for node in terrain.get_children():
		if not String(node.name).begins_with("mesh_lod"):
			continue
		var lod := int(String(node.name).get_slice("_", 1).trim_prefix("lod"))
		meshes[lod] = int(meshes.get(lod, 0)) + 1
		vertices += _vertices(node.mesh)
		for child in node.get_children():
			if child is StaticBody3D:
				colliders[lod] = int(colliders.get(lod, 0)) + 1
	terrain.queue_free()
	await process_frame
	return {"meshes": meshes, "colliders": colliders, "vertices": vertices}


func _vertices(mesh: Mesh) -> int:
	var count := 0
	for surface in mesh.get_surface_count():
		count += mesh.surface_get_array_len(surface)
	return count


# What the flora plants for `share` of its rows and range at `pose`, once
# every cell around it is published: the instances of its batches.
func _planted(share: float, pose: Vector3) -> int:
	var flora := preload("res://flora/flora.gd").new()
	flora.setup(VoxelGeneratorFjord.new(), 731, share)
	root.add_child(flora)
	var start := Time.get_ticks_usec()
	while not flora.ready_near(pose):
		if Time.get_ticks_usec() - start >= SETTLE_USEC:
			_check(false, "The flora of share %s did not plant the cells around %s in %d seconds" % [
				share, pose, SETTLE_USEC / 1000000])
			break
		flora.advance(pose)
		await process_frame
	var instances := 0
	for cell in flora.get_children():
		for batch in cell.get_children():
			instances += batch.multimesh.instance_count
	flora.queue_free()
	await process_frame
	return instances


func _total(counts: Dictionary) -> int:
	var sum := 0
	for count in counts.values():
		sum += int(count)
	return sum


func _by_level(counts: Dictionary, levels: int) -> Array:
	var by_level := []
	for lod in range(levels):
		by_level.append(int(counts.get(lod, 0)))
	return by_level


func _stream() -> void:
	for index in POSES.size():
		await _load_at(index, POSES[index])


# What the three profiles stream and plant at the pose `index` of `POSES`, and
# the share of `high` in each of the two.
func _load_at(index: int, pose: Vector3) -> void:
	var streamed := {}
	var loads := {}
	for profile in Quality.PROFILES:
		streamed[profile] = await _streamed(profile, pose)
		var asked: Dictionary = Quality.TERRAIN[profile]
		var meshes: Dictionary = streamed[profile].meshes
		var colliders: Dictionary = streamed[profile].colliders
		loads[profile] = {"terrain_vertices": streamed[profile].vertices,
			"flora_instances": await _planted(float(Quality.FLORA[profile]), pose)}
		print("QUALITY stream pose=%d %s meshes=%s colliders=%s" % [index, profile,
			_by_level(meshes, asked.lod_count), _by_level(colliders, asked.lod_count)])
		print("QUALITY load pose=%d %s terrain_vertices=%d flora_instances=%d" % [
			index, profile, loads[profile].terrain_vertices, loads[profile].flora_instances])
		_check(meshes.size() == asked.lod_count, "%s streamed meshes of the levels %s, not 0..%d" % [
			profile, meshes.keys(), asked.lod_count - 1])
		_check(colliders.size() == asked.collision_lod_count and colliders.size() > 0,
			"%s streamed colliders of the levels %s, not 0..%d" % [
			profile, colliders.keys(), asked.collision_lod_count - 1])
		for lod in asked.collision_lod_count:
			_check(int(colliders.get(lod, 0)) > 0 and colliders[lod] <= meshes[lod],
				"%s has %d colliders on LOD %d for %d meshes" % [profile, colliders.get(lod, 0), lod, meshes.get(lod, 0)])
	var low: Dictionary = streamed.low
	var medium: Dictionary = streamed.medium
	var high: Dictionary = streamed.high
	_check(_total(low.meshes) < _total(high.meshes), "low streams %d meshes, high %d" % [
		_total(low.meshes), _total(high.meshes)])
	_check(_total(medium.meshes) < _total(high.meshes), "medium streams %d meshes, high %d" % [
		_total(medium.meshes), _total(high.meshes)])
	_check(_total(medium.colliders) < _total(high.colliders),
		"medium streams %d colliders, high %d" % [_total(medium.colliders), _total(high.colliders)])
	_check(_total(low.colliders) <= _total(medium.colliders),
		"low streams %d colliders, medium %d" % [_total(low.colliders), _total(medium.colliders)])
	for counter in loads.high:
		var high_load: int = loads.high[counter]
		print("QUALITY share pose=%d %s low=%.1f%% medium=%.1f%% of high" % [index, counter,
			100.0 * loads.low[counter] / high_load, 100.0 * loads.medium[counter] / high_load])
	for counter in MOST:
		_hold(counter, MOST[counter], loads, index)
	_target("terrain_vertices", TARGET, loads, index)


# Holds the `counter` of each profile of `most` to its fraction of what `high`
# has at the pose `index`: `[3, 4]` is three quarters. One line says of each
# profile whether it is within.
func _hold(counter: String, most: Dictionary, loads: Dictionary, index: int) -> void:
	var high_load: int = loads.high[counter]
	var held := PackedStringArray()
	for profile in most:
		var fraction: Array = most[profile]
		var load: int = loads[profile][counter]
		var within: bool = load * int(fraction[1]) <= high_load * int(fraction[0])
		held.append("%s=%s" % [profile, "within" if within else "over"])
		_check(within, "at pose %d %s has %d %s for the %d of high, more than %d in %d" % [
			index, profile, load, counter, high_load, fraction[0], fraction[1]])
	print("QUALITY hold pose=%d %s %s" % [index, counter, " ".join(held)])


# Says of the `counter` of each profile of `target` at the pose `index`
# whether it has reached its fraction of what `high` has. One line, and
# information: the status does not depend on it.
func _target(counter: String, target: Dictionary, loads: Dictionary, index: int) -> void:
	var high_load: int = loads.high[counter]
	var reached := PackedStringArray()
	for profile in target:
		var fraction: Array = target[profile]
		var load: int = loads[profile][counter]
		var met: bool = load * int(fraction[1]) <= high_load * int(fraction[0])
		reached.append("%s=%s, %.1f%% of high against %d in %d" % [profile,
			"met" if met else "not met", 100.0 * load / high_load, fraction[0], fraction[1]])
	print("QUALITY target pose=%d %s %s" % [index, counter, " ".join(reached)])


func _run() -> void:
	create_timer(WATCH_SEC).timeout.connect(_watchdog)
	_classify("threads", BY_THREADS, func(threads): return Quality.classify(threads, PLENTY_MB, ""))
	_classify("memory_mb", BY_MEMORY,
		func(memory): return Quality.classify(PLENTY_THREADS, memory, ""))
	_classify("adapter", BY_ADAPTER,
		func(adapter): return Quality.classify(PLENTY_THREADS, PLENTY_MB, adapter))
	for row in LOWEST:
		var profile: String = Quality.classify(row[0], row[1], row[2])
		print("QUALITY classify threads=%d memory_mb=%s adapter=[%s] -> %s" % [row[0], row[1], row[2], profile])
		_check(profile == row[3], "classify(%s) gave %s, not %s" % [row, profile, row[3]])
	var ultra := "Adreno (TM) 840"
	_check(Quality.castle_profile("auto",true,"SM-S948B",ultra) == "high", "S26 Ultra high")
	_check(Quality.castle_profile("auto",true,"SM-A166B","Mali-G68") == "low", "A16 low")
	_check(Quality.castle_profile("auto",true,"SM-S948B","SwiftShader") == "low", "GPU mismatch")
	_check(Quality.castle_profile("auto",true,"other",ultra) == "low", "unknown phone")
	var android := OS.has_feature("android")
	_check(Quality.castle_profile("auto", android, OS.get_model_name() if android else "",
		RenderingServer.get_video_adapter_name()) == Quality.resolve("auto"), "shared automatic profile")
	for choice in Quality.PROFILES:
		_check(Quality.castle_profile(choice,true,"SM-S948B",ultra) == choice, "explicit " + choice)
	_read_back()
	_check(Quality.from_arguments([]) == "auto"
		and Quality.from_arguments(PackedStringArray(["--threads=4", "--profile=low"])) == "low"
		and Quality.from_arguments(PackedStringArray(["--profile=medium", "--profile=high"])) == "high",
		"--profile= is not the last one asked for, or auto without one")
	_check(Quality.is_choice("auto") and Quality.is_choice("high") and not Quality.is_choice("")
		and not Quality.is_choice("ulo"), "a choice is not one of low, medium, high and auto")
	await _stream()
	var auto := Quality.automatic()
	print("QUALITY auto profile=%s %s processor_count=%d" % [
		auto, Quality.describe(), OS.get_processor_count()])
	_check(Quality.PROFILES.has(auto) and auto == Quality.resolve("auto"),
		"auto resolves to %s" % Quality.resolve("auto"))
	if not failed:
		print("QUALITY PASS %d checks" % checks)
	else:
		print("QUALITY FAIL %d of %d checks failed, the rest hold" % [failed_checks, checks])
	quit(int(failed))
