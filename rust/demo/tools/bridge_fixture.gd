extends SceneTree
## Export the E4 collision shapes and measured seats for the native server.
class Bridge extends "res://tools/bridge_load.gd":
	func _ready() -> void:
		pass


func _initialize() -> void:
	_export.call_deferred()


func _point(p: Vector3) -> Array:
	return [p.x, p.y, p.z]


func _boxes(node: Node3D) -> Array:
	var result := []
	for child in node.get_children():
		if child is CollisionShape3D and child.shape is BoxShape3D:
			result.append({"center": _point(child.position), "half": _point(child.shape.size * .5)})
	return result


func _export() -> void:
	var scene := Bridge.new()
	root.add_child(scene)
	scene.trial = "notched"
	if not scene._bridge_setup():
		quit(2)
		return
	var fixed := []
	for node in scene.get_children():
		if node is StaticBody3D and node != scene.bearing_block:
			fixed.append_array(_boxes(node))
	var sections := []
	for piece in scene.stones:
		var hull := []
		for child in piece.get_children():
			if child is CollisionShape3D and child.shape is ConvexPolygonShape3D:
				for p in child.shape.points:
					hull.append(_point(child.transform * p))
		sections.append({"position": _point(piece.position), "mass": piece.mass,
			"hull": hull, "rails": _boxes(piece)})
	var data := {"sections": sections, "fixed": fixed, "seats": scene.report.seats,
		"loads": scene.report.loads, "cart": _boxes(scene.cargo)[0].half}
	var path := OS.get_cmdline_user_args()[0]
	var file := FileAccess.open(path, FileAccess.WRITE)
	if not file:
		quit(2)
		return
	file.store_line(JSON.stringify(data, "", true, true))
	file.close()
	quit()
