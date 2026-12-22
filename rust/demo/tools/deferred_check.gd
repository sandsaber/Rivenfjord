extends "res://tools/deferred.gd"
## Synchronous worker results make the stale-owner cases deterministic.
var failed := false


func _check(ok: bool, label: String) -> void:
	if not ok:
		failed = true
		push_error(label)


func _queue(body, i: int) -> int:
	return cuts.queue_cut({"collider":body, "position":body.to_global(HIT[i]),
		"normal":body.global_basis.z}, .96, 150., 42., 5)


func _run() -> void:
	trial = "reverse"
	cuts.threaded = false
	report.splits = []
	if not _fixture():
		get_tree().quit(2)
		return
	var initial := cuts.snapshot()
	var a = targets[0]
	var b = targets[1]
	cuts.max_bodies = 5
	_check(_queue(a,0) == -1, "Overbooked pool")
	cuts.max_bodies = 10
	_check(_queue(a,0) == 1 and _queue(a,0) == -1 and _queue(b,1) == 2, "Admission")
	_check(cuts.prepare_cut(2) and cuts.advance_cut(6) == 0, "Out-of-order publication")
	var journal := cuts.checkpoint(2)
	_check(cuts.prepare_cut(1) and cuts.advance_cut(4) == 0, "Premature publication")
	var lease: int = a.lease
	cuts._retire(a,"clear")
	cuts.spawn([field.fork_edit()], Transform3D.IDENTITY, material_for, 8, "A")
	cuts._process(0.)
	_check(cuts.members()[1] == a and a.lease != lease, "Pool did not recycle node")
	_check(cuts.checkpoint(3).is_empty() and cuts.advance_cut(5) == -1, "Recycled target accepted")
	_check(a.volume.matches_source() and cuts.available_count() == 4 and b.reserved == 4,
		"Rejected cut changed ownership")
	_check(cuts.advance_cut(5) == 2 and cuts.advance_cut(5) == 0 and not cuts.is_busy(), "Live cut lost")
	cuts.clear()
	_check(cuts.restore(initial,_resolve), "Restore for subthreshold hit")
	a = cuts.members()[0]
	var weak := cuts.queue_cut({"collider":a,"position":a.to_global(HIT[0]),"normal":a.global_basis.z},
		.96,.1,1.,1)
	_check(weak == 1 and not cuts.prepare_cut(weak) and cuts.cut_status(weak) == -1
		and cuts.advance_cut(1) == -1 and not cuts.is_busy(), "Subthreshold impact stalled queue")
	cuts.clear()
	for key in ["slot","id","point","digest","source"]:
		var broken := journal.duplicate(true)
		broken.commands[0][key] = {"slot":1,"id":2,"point":Vector3.INF,"digest":"bad","source":"B"}[key]
		_check(not cuts.resume(broken,_resolve) and cuts.active_count() == 0, "Accepted bad " + key)
	var path := "user://cut-check-%d" % OS.get_process_id()
	_check(Deferred.save_checkpoint(path,journal) and Deferred.stage_checkpoint(path,cuts.checkpoint(3)),
		"Checkpoint staging")
	_check(Deferred.read_checkpoint(path) == journal, "Uncommitted save visible")
	var file := FileAccess.open(path,FileAccess.READ_WRITE)
	file.resize(file.get_length()-1)
	file.close()
	_check(Deferred.read_checkpoint(path).is_empty(), "Truncated checkpoint accepted")
	DirAccess.remove_absolute(path)
	DirAccess.remove_absolute(path+".part")

	# Both jobs target one host. The first handoff invalidates the second
	# even though its member, lease, volume and source ID are unchanged.
	for i in 2:
		initial[i].assembly = "1"
		initial[i].joint_slot = i
		initial[i].joints = [1] if i == 0 else []
	_check(cuts.restore(initial,_resolve), "Assembly restore")
	a = cuts.members()[0]
	b = cuts.members()[1]
	cuts.moving_split.disconnect(_split)
	_check(a.assembly and a.assembly == b.assembly and _queue(a,0) == 1 and _queue(b,1) == 2,
		"Shared host")
	_check(cuts.prepare_cut(2) and cuts.prepare_cut(1), "Assembly dispatch")
	_check(cuts.advance_cut(5) == 1 and not b.assembly and cuts.advance_cut(5) == -2, "Stale host")
	_check(not cuts.is_busy() and b.volume.matches_source() and _ledger().counts == [3840,3840]
		and cuts.available_count() == cuts.max_bodies-cuts.active_count(), "Leaked material or reservation")
	if not failed and report.errors.is_empty():
		print("DEFERRED CHECK PASS")
	get_tree().quit(int(failed or not report.errors.is_empty()))
