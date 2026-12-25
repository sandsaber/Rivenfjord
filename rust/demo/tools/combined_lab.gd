extends "res://tools/policy_lab.gd"
## Freeze the C4 selector before either scene. All four policies publish
## the same face layout and probe the same 4 x 5 x 5 Jolt passage.
const LENGTH := 40
const SHOTS := 3
var probe := PhysicsShapeQueryParameters3D.new()
var blockers: Array[CollisionShape3D] = []
var previous_mask := PackedByteArray()


func _scenario(underground: bool) -> Array:
	var trace := Trace.scene(underground)
	var z := 31 if underground else 43
	for i in range(24,LENGTH):
		if i<32:
			trace[3].append(Trace._box(30,0,z,4,5,2,3 if i%2==0 else 0))
		else:
			trace[3].append(PackedInt32Array())
	return trace


func _gate() -> void:
	var fixture := StaticBody3D.new()
	fixture.collision_layer = 32
	add_child(fixture)
	var cell := BoxShape3D.new()
	cell.size = Vector3.ONE*.2
	for i in 20:
		for y in 5:
			var shape := CollisionShape3D.new()
			shape.shape = cell
			shape.position = Vector3(i%4+.5,y+.5,i/4+.5)*.2
			shape.disabled = true
			fixture.add_child(shape)
			blockers.append(shape)
	var envelope := BoxShape3D.new()
	envelope.size = Vector3(.79,.99,.99)
	probe.shape = envelope
	probe.transform = Transform3D(Basis.IDENTITY,Vector3(.4,.5,.5))
	probe.collision_mask = 32


func _publish_gate(mask: PackedByteArray) -> bool:
	if mask.size()!=20:
		report.failed = true
		return false
	if previous_mask!=mask:
		for i in mask.size():
			var bits := mask[i] if previous_mask.is_empty() else mask[i]^previous_mask[i]
			for y in 5:
				if bits & (1<<y):
					blockers[5*i+y].disabled = (mask[i] & (1<<y))==0
		previous_mask = mask
	return get_world_3d().direct_space_state.intersect_shape(probe,1).is_empty()


func _verify_restore(trace: Array, saved: PackedByteArray) -> bool:
	var control := _fresh(trace)
	var resumed := RivenEditJournal.new()
	for i in LENGTH:
		if i==RESTART:
			var local := control.coupled_checkpoint()
			if local.is_empty() or (not saved.is_empty() and saved!=local):
				return false
			report.saved.append(Marshalls.raw_to_base64(local))
			if resumed.coupled_restore(local if saved.is_empty() else saved)!=i or not control.coupled_matches(resumed):
				return false
			if not resumed.coupled_step(i-1,trace[3][i-1],8,false).is_empty():
				return false
		var r := control.coupled_step(i,trace[3][i],0,false)
		if r.size()!=19:
			return false
		if i>=RESTART:
			var row := resumed.coupled_step(i,trace[3][i],8,false)
			if row.size()!=19 or row.slice(0,9)!=r.slice(0,9) or not control.coupled_matches(resumed):
				return false
	return true


func _render(trace: Array, scene: int, stage: Stage, strategy: int, film: bool) -> Array:
	var start := Time.get_ticks_usec()
	var world := _fresh(trace)
	stage.draw_faces(world.coupled_instances())
	_publish_gate(world.coupled_passage())
	stage.show_step(0,1000000)
	var setup := Time.get_ticks_usec()-start
	await RenderingServer.frame_post_draw
	var previous := 1
	var loose := 0
	var rows := []
	var begin := Time.get_ticks_usec()
	var prior := begin
	for i in LENGTH:
		await get_tree().physics_frame
		var before := Time.get_ticks_usec()
		var edits: PackedInt32Array = trace[3][i]
		var current := strategy
		if strategy==ADAPT:
			current = _choose(_classify(edits.size(),loose,i==RESTART),previous)
		var restore_us := 0
		if i==RESTART:
			var reload_start := Time.get_ticks_usec()
			var bytes := world.coupled_checkpoint()
			var replacement := RivenEditJournal.new()
			if replacement.coupled_restore(bytes)!=i:
				report.failed = true
				return []
			world = replacement
			restore_us = Time.get_ticks_usec()-reload_start
		var r := world.coupled_step(i,edits,ARMS[current],false)
		if r.size()!=19:
			report.failed = true
			return []
		var solve := Time.get_ticks_usec()-before
		loose = r[3]
		previous = current
		var clear := _publish_gate(world.coupled_passage())
		if int(clear)!=r[5]:
			report.failed = true
			push_error("Gate mismatch at step %d" % i)
		var upload := 0
		if r[1]>0 or i==RESTART:
			var records := world.coupled_instances()
			if records.is_empty():
				report.failed = true
				return []
			stage.draw_faces(records)
			upload = records.size()*4
		var position := minf(23.,i*.75)
		stage.show_step(position,r[8])
		var owner := Time.get_ticks_usec()-before
		await RenderingServer.frame_post_draw
		var end := Time.get_ticks_usec()
		if r.slice(0,9)!=report.audit[scene][i]:
			report.failed = true
		rows.append([current,solve,restore_us,owner,end-prior,end-before,upload,r[10],int(clear)])
		prior = end
		if film:
			for sub in SHOTS:
				if sub:
					await get_tree().process_frame
					stage.show_step(minf(23.,(i+sub/float(SHOTS))*.75),r[8])
					await RenderingServer.frame_post_draw
				_send(2*((scene*LENGTH+i)*SHOTS+sub),get_viewport().get_texture().get_image().save_jpg_to_buffer(.94))
	return [setup,prior-begin,rows]


func _start() -> void:
	var request := await _request()
	if request.x<0 or request.x>=3:
		get_tree().quit(2)
		return
	var film := request.y==1
	report.trial = "run%d" % request.x
	report.platform = OS.get_name()
	report.solver = get_world_3d().direct_space_state.get_class()
	report.saved = []
	report.commands = []
	var incoming := []
	for k in 2:
		var size := socket.get_u32()
		if size>270000 or (request.x>0 and size==0):
			get_tree().quit(2)
			return
		incoming.append(socket.get_data(size)[1] if size else PackedByteArray())
	_fit()
	_gate()
	var traces := [_scenario(false),_scenario(true)]
	for k in 2:
		var trace: Array = traces[k]
		var sizes := []
		for commands in trace[3]:
			sizes.append(commands.size())
		report.commands.append(sizes)
		report.audit.append(_equal(trace))
		if report.failed or not _verify_restore(trace,incoming[k]):
			push_error("Checkpoint audit failed")
			get_tree().quit(2)
			return
	for k in 2:
		var stage := Stage.new()
		add_child(stage)
		stage.arrange(k==1)
		var groups := []
		if film:
			var strategy: int = [0,2,3][request.x]
			report.frames.append(await _render(traces[k],k,stage,strategy,true))
		else:
			# One complete warm-up pass through each render and probe path.
			for arm in 4:
				await _render(traces[k],k,stage,arm,false)
			for i in 4:
				var order: Array = ORDERS4[(i+request.x+k)%4]
				var runs := [[],[],[],[]]
				for arm in order:
					runs[arm] = await _render(traces[k],k,stage,arm,false)
				groups.append([order,runs])
			report.groups.append(groups)
		stage.free()
		await get_tree().process_frame
		for i in LENGTH:
			report.audit[k][i] = Array(report.audit[k][i])
	_send(-1,JSON.stringify(report).to_utf8_buffer())
	await get_tree().process_frame
	get_tree().quit(int(report.failed))
