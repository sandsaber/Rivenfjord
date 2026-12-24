extends "res://tools/journal_wall.gd"
## Compare the previous paired mesh builder with journal-directed work.
const Patch = preload("res://mine/patch.gd")
var patch := Patch.new()
var builds := [0,0,0]
var audit_rows := []
var physical := []


func _ready() -> void:
	super()
	# Declare the expected read footprint of the joint publication.
	for i in range(3,reads.size(),4):
		reads[i] = 15
	# Give the independent support reader advance knowledge of each brush kind.
	for rows in commands:
		var changed := false
		for i in range(0,rows.size(),5):
			changed = changed or (rows[i+3]==0)!=(rows[i+4]==0)
		physical.append(changed)


func reset(arm: String, audit: bool) -> void:
	patch = Patch.new()
	audit_rows = []
	super(arm,audit)
	builds = [0,0,0]


func build(t: int) -> Dictionary:
	var start := Time.get_ticks_usec()
	var job: Dictionary
	if mode=="C":
		job = patch.prepare(logbook,cells,mesher,ORIGIN,SIZE,0)
	else:
		# A and B keep the 4.1 combined mesh and shape build. A finish
		# change discards the extra shape and leaves the support cache alone.
		var needs_support: bool = t>=physical.size() or physical[t]
		job = Patch.build(cells,mesher,Patch.FULL if needs_support else Patch.MESH|Patch.COLLIDER)
		job.ticket = version
		if not needs_support:
			job.work = Patch.MESH
	rebuild_us += Time.get_ticks_usec()-start
	if job.is_empty():
		failed = true
		return {}
	job.tick = t
	builds[0] += int(job.has("mesh"))
	builds[1] += int(job.has("shape"))
	builds[2] += int(job.has("support"))
	if recording:
		trace.append([t,job.ticket,version])
	return job


func publish(job: Dictionary) -> bool:
	if job.is_empty():
		return false
	var valid: bool = mode=="C" or job.ticket==version
	var accepted := valid and patch.publish(job,logbook if mode=="C" else null,0,surface,collider)
	if recording:
		trace.append([job.tick,job.ticket,version,accepted])
	if accepted and patch.support.size()==3:
		surface.material_override.set_shader_parameter("free_span",patch.support[0]==0)
	return accepted


func check(t: int) -> int:
	var count := super(t)
	# At the held publication the visible geometry and support are still intact.
	var anchored: int = [384,384,384,328,328,328][t]
	var free := int(t==5)
	if patch.support!=PackedInt32Array([anchored,free,free]):
		failed = true
	audit_rows.append([t,Array(patch.support),builds.duplicate()])
	return count


func change_footing(restore: bool) -> bool:
	var rows := PackedInt32Array()
	for x in range(8,24):
		for z in [15,16]:
			var v := _value(5,x,0,z)
			if restore and (x!=8 or z!=15):
				continue
			if v:
				rows.append_array(PackedInt32Array([x,0,z,0 if restore else v,v if restore else 0]))
	var tick := 8 if restore else 7
	var n := logbook.apply_palette(cells,ORIGIN,tick,rows) if logbook else RivenEditJournal.apply_untracked(cells,ORIGIN,tick,rows)
	version += 1
	if n!=(1 if restore else 22) or not publish(build(tick)):
		return false
	var dense := mesher.build_mesh_with_collision(cells)
	return dense.mesh.get_faces()==surface.mesh.get_faces() and dense.shape.get_faces()==collider.shape.get_faces()
