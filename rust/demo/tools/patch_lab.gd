extends "res://tools/journal_lab.gd"
## Use the same camera, Jolt sweep and five commands as the journal control.
const PatchWall = preload("res://tools/patch_wall.gd")
const ORDER_GROUPS := [["BAC","ABC","BCA","ACB","CAB","CBA"],["CAB","ACB","ABC","CBA","BAC","BCA"]]
var tracked := PatchWall.new()


func _init() -> void:
	wall = tracked


func _footing(film: bool) -> void:
	report.footing = []
	# Preserve the original replay trace separately from the extended test.
	report.events = report.events.duplicate(true)
	report.trace = report.trace.duplicate(true)
	for frame in 180:
		if frame==0 or frame==93:
			if not tracked.change_footing(frame!=0):
				wall.failed = true
		if frame==3 or frame==96:
			report.footing.append([Array(tracked.patch.support),wall.clear_path()])
		if film:
			var u := smoothstep(0.,85.,frame)-smoothstep(100.,180.,frame)
			camera.position = Vector3(lerpf(.33,-.83,u),lerpf(1.49,.62,u),lerpf(-3.78,-3.04,u))
			camera.look_at(Vector3(0,lerpf(1.09,.73,u),0))
			if frame%3==0:
				await RenderingServer.frame_post_draw
				_send(2*((STEPS+frame)/3),get_viewport().get_texture().get_image().save_jpg_to_buffer(.93))
			await get_tree().process_frame
		elif frame==0 or frame==93:
			await get_tree().physics_frame
			await get_tree().physics_frame


func _measure(arm: String) -> Array:
	var row := await super(arm)
	report.work.append([arm,tracked.builds.duplicate(),Array(tracked.patch.support)])
	return row


func _start() -> void:
	var request := await _request()
	if request.x<0:
		return
	var film := request.y==1
	report.trial = "baseline" if request.x==0 else "journal"
	report.platform = OS.get_name()
	report.solver = get_world_3d().direct_space_state.get_class()
	report.work = []
	_room()
	await _audit("A" if request.x==0 else "C",film)
	report.support = tracked.audit_rows
	await _footing(film)
	if not film:
		for arm in "ABC":
			await _measure(arm)
		for order in ORDER_GROUPS[request.x]:
			var group := []
			for arm in order:
				group.append(await _measure(arm))
			report.groups.append(group)
	report.failed = wall.failed
	_send(-1,JSON.stringify(report).to_utf8_buffer())
	await get_tree().process_frame
	get_tree().quit(0)
