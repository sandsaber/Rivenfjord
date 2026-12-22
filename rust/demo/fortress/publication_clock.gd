extends RefCounted
## Optional fixed-step replay clock. All times are physics ticks relative to
## the start of the experiment. A missed deadline is recorded, never backdated.
const EXTRA_BUDGET_US := 8000
var delay: int
var history := []
var preparation_us := 0
var peak_us := 0
var timeouts := 0
var _origin: int
var _accepted := {}
var _targets := {}
var _ready := -1
var _last := -1


func _init(ticks: int, origin: int) -> void:
	delay = ticks
	_origin = origin


func now() -> int:
	return Engine.get_physics_frames() - _origin


func accept(id: String) -> void:
	_accepted[id] = now()
	# A rejected or cancelled contact cannot schedule a later edit to the
	# same source. Only match the request made on the contact tick.
	if _targets.has(id) and _targets[id].request != _accepted[id]:
		_targets.erase(id)


func target_input(id: String, ticks: int) -> void:
	_targets[id] = {"request": now(), "tick": now() + ticks}


func scheduled() -> bool:
	return delay > 0 or not _targets.is_empty()


func invalidate() -> void:
	_ready = -1


func prepared() -> void:
	if _ready < 0:
		_ready = now()


func due(roots: Array) -> int:
	# A joint release waits for the newest input. A district can activate
	# one prepared group per tick. Dependent pieces inherit the root tick.
	var target := _last + 1 if delay > 0 else -1
	for id in roots:
		if delay > 0:
			target = maxi(target, int(_accepted[id]) + delay)
		elif _targets.has(id) and _targets[id].request == _accepted[id]:
			target = maxi(target, int(_targets[id].tick))
	return target


func charge(elapsed: int, expired: bool) -> void:
	preparation_us += elapsed
	peak_us = maxi(peak_us, elapsed)
	timeouts += int(expired)


func committed(roots: Array, members: Array) -> void:
	var target := due(roots)
	_last = now()
	var requests := {}
	for id in roots:
		requests[id] = _accepted[id]
	history.append({"roots": roots, "requests": requests, "members": members, "ready": _ready,
		"target": target if target >= 0 else null, "commit": _last, "catch_up_us": preparation_us})
	preparation_us = 0
	for id in members:
		_accepted.erase(id)
		_targets.erase(id)
	invalidate()
