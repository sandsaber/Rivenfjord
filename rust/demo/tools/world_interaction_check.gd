extends SceneTree
## Desktop entry point. The Android package runs the same route as a scene node.
## From rust/: godot --headless --path demo --max-fps 60 --script tools/world_interaction_check.gd -- --profile=medium
const Route := preload("res://tools/world_interaction_route.gd")


func _initialize() -> void:
	root.add_child.call_deferred(Route.new())
