extends SceneTree
## Use a fresh test directory. The Linux packager also runs --short-write
## in a child process with a 512-byte file size limit.
const Archive = preload("res://archive.gd")
const District = preload("res://fortress/district.gd")
const NORTH := "NorthWall1"
var _failed := false


func _initialize() -> void:
	_run.call_deferred()


func _check(condition: bool, label: String) -> void:
	if not condition:
		_failed = true
		push_error(label)


func _open(name: String) -> Archive:
	var a := Archive.new()
	a.open("checkpoint-%d-" % OS.get_process_id() + name, 731)
	return a


func _state() -> Dictionary:
	return {"seed":731, "muted":true, "pose":[1,2,3,4,0], "cuts":[], "cabin":{"cells":[]},
		"fortress":{"version":1,"objects":{},"bodies":[]}}


func _short_write() -> void:
	var a := _open("short")
	var state := _state()
	_check(a.start_commit(state) and a.finish_commit(true) == 1, "initial small save")
	for i in 80:
		state.cuts.append([i,0,0,1.5])
	for i in 2:
		_check(a.start_commit(state) and a.finish_commit(true) == -1, "reject short write")
		_check(a.serial == 1 and _open("short").serial == 1, "last complete slot retained")
	state.cuts.clear()
	_check(a.start_commit(state) and a.finish_commit(true) == 1 and _open("short").serial == 2,
			"retry after a short write")


func _archive() -> void:
	var a := _open("archive")
	var stale := _open("archive")
	var state := _state()
	_check(a.start_commit(state), "first commit scheduled")
	state.cuts.append([2,0,0,1])
	_check(not a.start_commit(state), "reject overlapping writes")
	_check(a.finish_commit(true) == 1 and _open("archive").cuts.is_empty(), "commit retained its snapshot")
	_check(stale.start_commit(state) and stale.finish_commit(true) == -1, "reject stale writer")
	_check(a.start_commit(state) and a.finish_commit(true) == 1, "second commit scheduled")
	var path := a.directory + "/state0.json"
	var payload: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(path))
	var bad: Dictionary = JSON.parse_string(payload.district)
	# Valid outer checksum, invalid native record.
	bad.objects[NORTH] = {"mode":0,"delta":Marshalls.raw_to_base64(PackedByteArray(range(32)))}
	payload.district = JSON.stringify(bad)
	payload.district_hash = payload.district.sha256_text()
	var file := FileAccess.open(path, FileAccess.WRITE)
	file.store_string(JSON.stringify(payload))
	file.close()
	var result := _open("archive")
	_check(result.serial == 1 and not result.error.is_empty(), "fall back on a damaged native record")
	_check(result.start_commit(state) and result.finish_commit(true) == 1, "replace invalid second slot")
	_check(_open("archive").cuts.size() == 1, "generation repaired")
	# A slot this version cannot read is replaced as well, instead of
	# refusing every later save to it.
	var unreadable: String = a.directory + "/state%d.json" % ((result.serial + 1) % 2)
	if OS.execute("chmod", ["000", ProjectSettings.globalize_path(unreadable)]) == 0:
		var blocked := _open("archive")
		_check(blocked.serial == 2 and not blocked.error.is_empty(), "a slot that cannot be read is reported")
		_check(blocked.start_commit(state) and blocked.finish_commit(true) == 1 \
				and _open("archive").serial == 3, "a slot that cannot be read is replaced")
	else:
		print("checkpoint: chmod unavailable, the unreadable slot is not checked")
	var closing := _open("close")
	_check(closing.start_commit(state), "schedule a write before disposal")
	closing = null
	_check(_open("close").serial == 1, "disposing the owner drains its writer")


func _wait(district: District) -> void:
	var until := Time.get_ticks_msec() + 20000
	while district.is_busy() and Time.get_ticks_msec() < until:
		await process_frame
	_check(not district.is_busy(), "district queue stalled")


func _pressure() -> void:
	var field := VoxelGeneratorFjord.new()
	field.seed = 731
	var district := District.new()
	root.add_child(district)
	district.setup(field, {})
	await _wait(district)
	var actor := district.actor(NORTH)
	_check(actor.stroke(0, Vector3(-51.75,31.25,-66), Vector3.ONE * 1.68), "initial wall damage")
	await _wait(district)
	var before := actor.solid_count()
	var point := Vector3(-54.7,30.5,-66)
	_check(actor.stroke(0, point, Vector3.ONE * 0.8), "launch the next rebuild")
	for i in actor.MAX_STROKES:
		_check(actor.stroke(0, point, Vector3.ONE * 0.8), "fill the stroke queue")
	_check(not actor.stroke(0, point, Vector3.ONE * 0.8), "reject the excess stroke")
	var away := Vector3(820,120,-100)
	district.stream(away)
	_check(district.stats().resident and district.snapshot().is_empty(), "never page an unfinished wall")
	await _wait(district)
	var count := actor.solid_count()
	_check(count > 0 and count < before and not actor.is_busy(), "accepted work completed")
	var saved := district.snapshot()
	_check(saved.get("objects", {}).has(NORTH), "wall included in the checkpoint")
	district.stream(away)
	_check(not district.stats().resident, "completed wall can unload")
	district.stream(district.CENTER)
	await _wait(district)
	_check(district.actor(NORTH).solid_count() == count, "wall survives paging under pressure")
	district.free()


func _staging() -> void:
	var directory := "user://checkpoint-%d-staging" % OS.get_process_id()
	DirAccess.make_dir_recursive_absolute(directory)
	var orphan := directory + "/state0.json.tmp.99999999.1"
	var file := FileAccess.open(orphan, FileAccess.WRITE)
	file.store_string("partial")
	file.close()
	_open("staging")
	_check(not FileAccess.file_exists(orphan), "a staging file a crash left behind is removed")


func _run() -> void:
	_staging()
	if OS.get_cmdline_user_args().has("--short-write"):
		_short_write()
	else:
		_archive()
		await _pressure()
	if not _failed:
		print("CHECKPOINT PASS")
	quit(1 if _failed else 0)
