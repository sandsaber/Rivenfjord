extends SceneTree
## Time complete wall edits including mesh and collider replacement.
## This creates an isolated cabin and never opens a player save.

const Cabin = preload("res://cabin/cabin.gd")
const WALL := Vector3(4, 13.4, 1.3)


func _initialize() -> void:
	call_deferred("_measure")


func _measure() -> void:
	var cabin := Cabin.new()
	root.add_child(cabin)
	cabin.setup({})
	var samples: Array[int] = []
	for i in 110:
		var start := Time.get_ticks_usec()
		var changed := cabin.sculpt(WALL, Vector3.RIGHT, 1.2, i % 2 == 1)
		var elapsed := Time.get_ticks_usec() - start
		if not changed:
			push_error("No change on wall stroke %d" % i)
			quit(1)
			return
		if i >= 10:
			samples.append(elapsed)
	samples.sort()
	print("WALL_US median=", samples[49], " p95=", samples[94], " max=", samples[99])
	cabin.queue_free()
	await process_frame
	quit(0)
