extends Node3D
## Same brush inputs on fresh forks. Query schedules differ only in when
## they ask the pool to share pages. Capture and time in separate processes.
const Stage = preload("res://tools/purr_stage.gd")
const MODES := ["private","adaptive"]
const METHODS := ["private","direct","standard","murmur","xxh3","scalar","purr","adaptive"]
const CASES := ["small","twins","mixed","varied","burst","eager"]
const TICKS := [0,39,81,120,165,216,267,318,372,414]
const STEPS := 456
var socket := StreamPeerTCP.new()
var stock := RivenVolume.new()
var report := {"failed":false,"groups":[],"states":[]}
var reference := {}


func _ready() -> void:
	_start.call_deferred()


func _fork(count: int) -> Array:
	var fields := []
	for i in count:
		fields.append(stock.fork_edit())
	return fields


func _pool(fields: Array, mode: String) -> Dictionary:
	if mode=="private":
		return {}
	var stats := RivenVolume.share_edit_pages(fields,mode)
	if stats.is_empty():
		report.failed = true
		push_error("Page strategy unavailable: "+mode)
	return stats


func _audit(fields: Array, key: String, stats: Dictionary) -> void:
	var deltas := []
	for field in fields:
		deltas.append(field.delta())
	if not reference.has(key):
		reference[key] = [deltas,-1]
	if reference[key][0]!=deltas:
		report.failed = true
	if not stats.is_empty():
		if reference[key][1]<0:
			reference[key][1] = stats.distinct
		if stats.distinct!=reference[key][1] or stats.distinct!=RivenVolume.field_storage(fields).pages:
			report.failed = true


func _bench(case: String, mode: String, audit: bool) -> Array:
	var count := 1 if case=="small" else 64
	var batch := 10 if case in ["burst","eager"] else 1
	var fields := _fork(count)
	var rows := []
	for phase in 3:
		var last := {}
		var query_us := 0
		var hashed := 0
		var merged := 0
		var comparisons := 0
		var strokes := batch if phase==1 else 1
		var start := Time.get_ticks_usec()
		for stroke in strokes:
			if phase!=2:
				for i in count:
					var pattern := 0 if case=="twins" else (i%32 if case=="mixed" else i)
					var p := Vector3((pattern%8-3.5)*.375,(floori(pattern/8.)-3.5)*.375,.1875)
					var radius := .09 if phase==0 else .10+stroke*.008
					if fields[i].edit(0,0,p,Vector3.ONE*radius,Vector3.ZERO,1,null)<=0:
						report.failed = true
			if case=="eager" or stroke==strokes-1:
				var begin := Time.get_ticks_usec()
				last = _pool(fields,mode)
				query_us += Time.get_ticks_usec()-begin
				hashed += last.get("hashed_bytes",0)
				merged += last.get("merged",0)
				comparisons += last.get("comparisons",0)
		var total := Time.get_ticks_usec()-start
		var storage := RivenVolume.field_storage(fields)
		if audit:
			_audit(fields,case+str(phase),last)
		rows.append([total,query_us,storage.pages,storage.edit_bytes,hashed,merged,comparisons,
			last.get("leaf_bytes",0),last.get("scratch_bytes",0),last.get("direct",false)])
	return rows


func _measure(trial: int) -> void:
	for case in CASES:
		for mode in METHODS:
			_bench(case,mode,true)
		reference.clear()
		await get_tree().process_frame
	for group in 6:
		var results := []
		for case in CASES:
			var runs := []
			runs.resize(METHODS.size())
			for k in METHODS.size():
				var index := (group+k)%METHODS.size()
				if trial==1:
					index = METHODS.size()-1-index
				runs[index] = _bench(case,METHODS[index],false)
			results.append(runs)
			await get_tree().process_frame
		report.groups.append(results)


func _cut(field: RivenVolume, x: int, y: int, width: int, height: int) -> void:
	var at := Vector3((x+width*.5-16)*.125,(16-y-height*.5)*.125,0.)
	field.edit(0,1,at,Vector3(width*.0625,height*.0625,.6),Vector3.ZERO,1,null)


func _crest(field: RivenVolume) -> void:
	# Pixel cuts leave solid eyes and a nose inside the backlit silhouette.
	for y in range(5,27):
		var half := mini(12,6+mini(y-5,26-y))
		if y<11:
			for side in [0,1]:
				var w := y-3
				_cut(field,6 if side==0 else 26-w,y,w,1)
			continue
		var start := -1
		for x in range(16-half,17+half):
			var d := absf(x-15.5)
			var eye := d>=3 and d<=6 and y>=15 and y<=17
			var nose := d<=1.5 and y==20 or d<1. and y==21
			var mouth := (d==1.5 or d==2.5) and y==22
			if x<16+half and not eye and not nose and not mouth:
				if start<0:
					start = x
			elif start>=0:
				_cut(field,start,y,x-start,1)
				start = -1
	for side in [0,1]:
		for y in [19,22]:
			_cut(field,1 if side==0 else 27,y,4,1)


func _event(fields: Array, step: int) -> void:
	match step:
		1,2,3:
			for i in [[2],[1,3],[0,4]][step-1]:
				_crest(fields[i])
		4,7:
			fields[2].edit(0,0,Vector3(.68,.57,0),Vector3.ONE*1.12,Vector3.ZERO,1,null)
		5:
			fields[2].edit(1,1,Vector3(.625,.5,0),Vector3(.625,.5,.25),Vector3.ZERO,5,null)
		6,8:
			fields[2].edit(2,1,Vector3.ZERO,Vector3.ONE*3.,Vector3.ZERO,1,null)
			_crest(fields[2])
		9:
			for field in fields:
				field.edit(2,1,Vector3.ZERO,Vector3.ONE*3.,Vector3.ZERO,1,null)


func _film(mode: String) -> void:
	var stage := Stage.new()
	add_child(stage)
	stage.setup_panels()
	var fields := _fork(5)
	var control := _fork(5)
	var pristine := stock.delta()
	for tick in STEPS:
		var step := TICKS.find(tick)
		if step>=0:
			_event(fields,step)
			_event(control,step)
			var stats := _pool(fields,mode)
			var actual := RivenVolume.field_storage(fields)
			var baseline := RivenVolume.field_storage(control)
			var counts := []
			for i in fields.size():
				var field: RivenVolume = fields[i]
				counts.append(field.solid_count())
				var bytes := field.delta()
				if bytes!=control[i].delta() or (step==9 and bytes!=pristine):
					report.failed = true
				var restored := stock.fork_delta(bytes)
				if not restored or restored.delta()!=bytes:
					report.failed = true
				if not stage.publish(i,field):
					report.failed = true
			report.states.append([tick,counts,baseline.pages,actual.pages,baseline.edit_bytes,
				actual.edit_bytes,stats.get("leaf_bytes",0),stats.get("merged",0)])
		stage.view(tick)
		if tick%3==0:
			if OS.get_name()=="macOS":
				# An occluded window can skip post-draw during fixed-step capture.
				# Let the scene flush transforms and remove the previous tiles.
				await get_tree().process_frame
				RenderingServer.force_draw(false,1./60.)
			else:
				await RenderingServer.frame_post_draw
			_send(2*(tick/3),get_viewport().get_texture().get_image().save_jpg_to_buffer(.94))
		await get_tree().process_frame


func _start() -> void:
	var request := await _request()
	if request.x<0:
		return
	report.trial = MODES[request.x]
	report.platform = OS.get_name()
	var slab := BoxMesh.new()
	slab.size = Vector3(4.,4.,.5)
	if not stock.prepare(slab,Vector3.ONE,.125,0,false,false,true) or stock.poll()!=1 or not stock.set_mode(1):
		report.failed = true
	elif request.y==1:
		await _film(report.trial)
	else:
		await _measure(request.x)
	_send(-1,JSON.stringify(report).to_utf8_buffer())
	await get_tree().process_frame
	get_tree().quit(0)


func _send(index: int, data: PackedByteArray) -> void:
	socket.put_32(index)
	socket.put_u32(data.size())
	var status := socket.put_data(data)
	if status!=OK:
		push_error("Capture packet %d failed with %d" % [index,status])
		get_tree().quit(2)


func _request() -> Vector2i:
	var port := int(OS.get_environment("RV_GALLERY_PORT")) if OS.has_environment("RV_GALLERY_PORT") else 42910
	if socket.connect_to_host("127.0.0.1",port)!=OK:
		get_tree().quit(2)
		return Vector2i(-1,0)
	var until := Time.get_ticks_msec()+12000
	while socket.get_status()!=StreamPeerTCP.STATUS_CONNECTED or socket.get_available_bytes()<2:
		socket.poll()
		if Time.get_ticks_msec()>until or socket.get_status()==StreamPeerTCP.STATUS_ERROR:
			get_tree().quit(2)
			return Vector2i(-1,0)
		await get_tree().process_frame
	return Vector2i(socket.get_u8(),socket.get_u8())
