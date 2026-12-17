extends SceneTree
## The profiles of quality.gd: the table of the classifier, by threads, by
## memory and by adapter; the settings a terrain and its viewer read back after
## `apply` of each profile; what each profile streams at the pose the demo
## opens with, its meshes and its colliders by level of detail; and the profile
## `auto` picks on this machine, with what the machine gave to decide it. One
## `QUALITY` line each, `QUALITY PASS` when every check holds and the status 1
## otherwise. On a machine with a quota of one CPU on two cores, the scope of
## COAST_BENCH.md, the `auto` line names `low`.
const Quality := preload("res://quality.gd")
const HOME := Vector3(11, 24, 20)
const QUIET_USEC := 500_000
const SETTLE_USEC := 60_000_000
const WATCH_SEC := 200
## A machine that is only what the column says: more threads and memory than
## the highest profile needs, and an adapter whose name says nothing.
const PLENTY_THREADS := 128
const PLENTY_MB := 16384
## What each profile asks, written here apart from the table: `apply` reads
## back as this.
const ASKED := {
	"low": {"lod_count": 4, "collision_lod_count": 1, "view_distance": 80},
	"medium": {"lod_count": 5, "collision_lod_count": 1, "view_distance": 128},
	"high": {"lod_count": 5, "collision_lod_count": 2, "view_distance": 192},
}
const BY_THREADS := {1: "low", 2: "low", 4: "low", 8: "medium", 16: "high", 5: "medium",
	15: "medium", 128: "high"}
const BY_MEMORY := {2048: "low", 4095: "low", 4096: "medium", 8191: "medium",
	8192: "high", 32768: "high"}
const BY_ADAPTER := {"": "high", "NVIDIA GeForce RTX 4070": "high",
	"AMD Radeon RX 7800 XT": "high", "llvmpipe (LLVM 19.1.5, 256 bits)": "low",
	"Google SwiftShader": "low", "Intel(R) UHD Graphics 620": "medium",
	"AMD Radeon(TM) Graphics": "medium", "Apple M2 Pro": "medium",
	"Qualcomm Adreno 740": "medium"}
## The lowest of what the three say, and a memory that is not known.
const LOWEST := [[16, 4096, "", "medium"], [16, PLENTY_MB, "Intel(R) UHD Graphics 620", "medium"],
	[4, PLENTY_MB, "NVIDIA GeForce RTX 4070", "low"], [PLENTY_THREADS, 2048, "llvmpipe", "low"],
	[8, 0, "", "medium"]]

var failed := false


func _initialize() -> void:
	_run.call_deferred()


# Not a path to quit: the shutdown of a terrain whose pool never empties
# waits for that pool, so the process is ended where it stands.
func _watchdog() -> void:
	push_error("quality_check: not finished in %d seconds" % WATCH_SEC)
	OS.kill(OS.get_process_id())


func _check(ok: bool, label: String) -> void:
	if not ok:
		failed = true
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
		Quality.apply(profile, terrain, viewer)
		var read := {"lod_count": terrain.get_lod_count(),
			"collision_lod_count": terrain.get_collision_lod_count(),
			"view_distance": viewer.view_distance}
		print("QUALITY apply %s lod_count=%d collision_lod_count=%d view_distance=%d" % [
			profile, read.lod_count, read.collision_lod_count, read.view_distance])
		_check(read == ASKED[profile], "%s reads back %s, not %s" % [profile, read, ASKED[profile]])
		_check(Quality.TERRAIN[profile] == ASKED[profile],
			"the table asks %s of %s, not %s" % [Quality.TERRAIN[profile], profile, ASKED[profile]])
		_check(terrain.get_lod_distance() == 24 and terrain.get_secondary_lod_distance() == 24,
			"%s moved the distances of the levels" % profile)
		_check(is_equal_approx(viewer.view_distance_vertical_ratio, .4),
			"%s moved the vertical ratio of the viewer" % profile)
		terrain.free()
		viewer.free()


# What `profile` streams at the pose the demo opens with, once the pool is
# empty and no block has come for half a second: its meshes and its colliders,
# counted by level of detail.
func _streamed(profile: String) -> Dictionary:
	var terrain := VoxelLodTerrain.new()
	var viewer := VoxelViewer.new()
	var field := VoxelGeneratorFjord.new()
	field.seed = 731
	var stream := VoxelStreamRegionFiles.new()
	stream.directory = "user://test-%s/terrain" % OS.get_process_id()
	stream.region_size_po2 = 4
	Quality.apply(profile, terrain, viewer)
	terrain.voxel_bounds = AABB(Vector3(-8192, -256, -8192), Vector3(16384, 512, 16384))
	terrain.set_generator(field)
	terrain.set_stream(stream)
	terrain.set_threaded_update_enabled(true)
	terrain.set_collision_update_delay(0)
	viewer.position = HOME
	terrain.add_child(viewer)
	root.add_child(terrain)
	var start := Time.get_ticks_usec()
	var busy := start
	var held := 0
	while held == 0 or Time.get_ticks_usec() - busy < QUIET_USEC:
		if Time.get_ticks_usec() - start >= SETTLE_USEC:
			_check(false, "The %s terrain did not calm down in %d seconds" % [profile, SETTLE_USEC / 1000000])
			break
		await process_frame
		if VoxelEngine.get_pending_count() > 0 or terrain.get_mesh_block_count() != held:
			busy = Time.get_ticks_usec()
		held = terrain.get_mesh_block_count()
	var meshes := {}
	var colliders := {}
	for node in terrain.get_children():
		if not String(node.name).begins_with("mesh_lod"):
			continue
		var lod := int(String(node.name).get_slice("_", 1).trim_prefix("lod"))
		meshes[lod] = int(meshes.get(lod, 0)) + 1
		for child in node.get_children():
			if child is StaticBody3D:
				colliders[lod] = int(colliders.get(lod, 0)) + 1
	terrain.queue_free()
	await process_frame
	return {"meshes": meshes, "colliders": colliders}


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
	var streamed := {}
	for profile in Quality.PROFILES:
		streamed[profile] = await _streamed(profile)
		var asked: Dictionary = Quality.TERRAIN[profile]
		var meshes: Dictionary = streamed[profile].meshes
		var colliders: Dictionary = streamed[profile].colliders
		print("QUALITY stream %s meshes=%s colliders=%s" % [profile,
			_by_level(meshes, asked.lod_count), _by_level(colliders, asked.lod_count)])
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
	_check(_total(medium.colliders) < _total(high.colliders),
		"medium streams %d colliders, high %d" % [_total(medium.colliders), _total(high.colliders)])
	_check(_total(low.colliders) <= _total(medium.colliders),
		"low streams %d colliders, medium %d" % [_total(low.colliders), _total(medium.colliders)])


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
		print("QUALITY PASS")
	quit(int(failed))
