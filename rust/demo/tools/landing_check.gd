extends "res://tools/landing.gd"
## Restore before impact. One broad collider can report many points but
## cannot act as two separate bearings. Then cut a single edge at capacity.
var failed := false


func _check(ok: bool, label: String) -> void:
	if not ok:
		failed = true
		push_error(label)


func _run() -> void:
	trial = "hard"
	if not await _span():
		_error("Landing assembly rejected")
		get_tree().quit(2)
		return
	var before := pool.snapshot()
	_check(before.size() == 4 and pool.restore(before, _resolve), "Could not reload intact span")
	pieces = pool.members()
	var host: Pool.Assembly = pieces[0].assembly
	joint = Landing.new()
	var strength := PackedFloat32Array([1.,1.,1.])
	_check(not joint.attach(host, [piers[0],piers[0]], SPAN, material, strength), "Duplicate bearing")
	_check(not joint.attach(host, piers, SPAN, material, PackedFloat32Array([0.,1.,1.])), "Invalid strength")
	_check(not joint.attach(host, piers, SPAN, 3, strength), "Wrong material")
	_check(joint.attach(host, piers, SPAN, material, strength), "Restored chain rejected")
	piers[0].position.x = CENTRE
	piers[1].position.x = 20.
	for i in 75:
		await get_tree().physics_frame
	_check(host.get_contact_count() > 0 and joint.events.is_empty() and _links() == [0,1,2], "Single bearing triggered a landing")
	host.linear_velocity = Vector3(.5, .1, -.2)
	host.angular_velocity = Vector3(.1, -.2, .3)
	var speeds := []
	var poses := []
	for part in pieces:
		speeds.append(pool.member_velocity(part))
		poses.append(part.global_transform)
	pool.queue_seam_break(host, 1)
	pool.queue_seam_break(host, 1)
	pool._physics_process(1./60.)
	_check(_links() == [0, 2] and pool.stats().splits == 1 and pool.available_count() == 0,
		"Duplicate cut or wrong edge")
	for i in 4:
		_check(pieces[i].global_transform.is_equal_approx(poses[i])
			and pool.member_velocity(pieces[i]).is_equal_approx(speeds[i]), "Handoff added motion")
	var after := pool.snapshot()
	_check(after.size() == 4 and pool.restore(after, _resolve), "Split reload failed")
	pieces = pool.members()
	_check(_links() == [0,2], "Broken bond returned on reload")
	if not failed:
		print("LANDING CHECK PASS")
	get_tree().quit(int(failed))
