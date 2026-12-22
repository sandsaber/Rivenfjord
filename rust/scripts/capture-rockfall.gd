extends SceneTree
## The Android probe starts the same route as its main scene.
const Route := preload("res://tools/rockfall_route.gd")


func _initialize() -> void:
	root.add_child.call_deferred(Route.new())
