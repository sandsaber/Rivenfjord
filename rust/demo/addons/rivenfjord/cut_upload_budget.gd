extends RefCounted
## Share a soft upload budget across all cut volumes in a frame.
## Include the caller's mesh assignment cost in the next estimate.
var _estimate_us := 0
var _deadline := 0
var _uploaded := false


func begin_frame(budget_us: int) -> void:
	_deadline = Time.get_ticks_usec() + budget_us
	_uploaded = false
	if _estimate_us == 0:
		_estimate_us = maxi(1,budget_us/2)


func remaining_us() -> int:
	return maxi(0,_deadline-Time.get_ticks_usec())


func allowance(left: int) -> int:
	var remaining := remaining_us()
	if remaining == 0:
		return 0
	# Allow one indivisible upload even after a slow frame.
	return mini(left,maxi(0 if _uploaded else 1,remaining/_estimate_us))


func observe(count: int, elapsed_us: int) -> void:
	if count <= 0:
		return
	_uploaded = true
	# Reserve a quarter for variation and decay a slow sample gradually.
	var observed := ceili(1.25*elapsed_us/count)
	_estimate_us = maxi(1,maxi(observed,_estimate_us*9/10))
