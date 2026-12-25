extends SceneTree
## Check automatic support against an explicitly uncached control.
const Case = preload("res://tools/adaptive_case.gd")


func _initialize() -> void:
	_compare.call_deferred()


func _deck_matches() -> bool:
	var beam := BoxMesh.new()
	beam.size = Vector3(4.,.25,.25)
	var source := RivenVolume.new()
	var pack := FileAccess.get_file_as_string("res://mine/timber.json")
	if not source.prepare(beam,Vector3.ONE,.125,0,false,false) or source.poll()!=1:
		return false
	var automatic := RivenWetDeck.new()
	var dense := RivenWetDeck.new()
	if not automatic.configure(source,pack,"mine:pine",true,0,false):
		return false
	if not dense.configure(source,pack,"mine:pine",true,0,false,false):
		return false
	for i in 200:
		if automatic.step(PackedFloat32Array()).size()!=27 or dense.step(PackedFloat32Array()).size()!=27:
			return false
		if not automatic.same_state(dense):
			return false
	return true


func _check_defaults() -> bool:
	var arch := preload("res://tools/member_cut.gd").new()
	var ok := arch._bake()
	if ok:
		arch._graphs()
		ok = not arch.report.failed and arch.report.audit.size()==7 and arch.report.audit[5][6]==1920
	arch.free()
	if not ok:
		return false
	var scenes := preload("res://tools/combined_lab.gd").new()
	for mine in [true,false]:
		var trace := scenes._scenario(mine)
		var automatic := scenes._fresh(trace)
		var full := scenes._fresh(trace)
		for i in scenes.LENGTH:
			var edits: PackedInt32Array = trace[3][i]
			var a := automatic.coupled_step(i,edits)
			var b := full.coupled_step(i,edits,0,false)
			if a.size()!=19 or b.size()!=19 or not automatic.coupled_matches(full):
				ok = false
				break
	ok = ok and not scenes.report.failed
	scenes.free()
	return ok


func _compare() -> void:
	if not _check_defaults():
		push_error("Unexpected arch or coupled step default")
		quit(1)
		return
	print("C6 matched arch and coupled steps")
	if not _deck_matches():
		push_error("Wet deck default diverged")
		quit(1)
		return
	print("C6 matched dense wet deck")
	for kind in ["tower","house","bridge","solid"]:
		var reference := []
		for mode in ["full","default"]:
			var scene := Case.new()
			root.add_child(scene)
			if not scene.start(kind,mode):
				quit(1)
				return
			scene.audit_projection = true
			scene._measure()
			var runs: Array = scene.report.runs
			if not scene.report.errors.is_empty() or runs.size()!=6:
				quit(1)
				return
			for run in runs:
				var has_index := false
				var evidence := []
				for row in run:
					evidence.append([row.changed,row.wall,row.digest,row.mesh,row.vertices,row.fragments])
					has_index = has_index or row.cold
				if reference.is_empty():
					reference = evidence
				if evidence.size()!=17 or reference!=evidence or has_index!=(mode=="default" and kind!="solid"):
					push_error("Unexpected support or geometry on "+kind+" "+mode)
					quit(1)
					return
			scene.queue_free()
			await process_frame
		print("C6 matched ",kind)
	quit(0)
