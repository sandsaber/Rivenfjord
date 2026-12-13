@tool
extends EditorPlugin
## This plugin is installed only in the packager's temporary editor project.
const SCENE := "res://addons/editor_bake/wall.tscn"


func _enter_tree() -> void:
	_bake.call_deferred()


func _bake() -> void:
	for frame in 100:
		await get_tree().process_frame
		var scene := EditorInterface.get_edited_scene_root()
		if not scene or scene.scene_file_path != SCENE:
			continue
		var actor := scene.get_node("Actor")
		if actor.source_mesh != scene.get_node("Model") or actor.prepared_resource:
			push_error("Expected a fresh actor with a saved source mesh reference")
			return
		EditorInterface.inspect_object(actor)
		for tick in 12:
			await get_tree().process_frame
		var inspector := EditorInterface.get_inspector()
		for control in inspector.find_children("*", "Button", true, false):
			if control.text != "Bake source grid" or control.disabled or not control.is_visible_in_tree():
				continue
			control.pressed.emit()
			var template: Resource = actor.prepared_resource
			if not template or template.data.size() < 16 or template.data.slice(0, 4).get_string_from_ascii() != "RVT1":
				push_error("Inspector did not produce a valid template")
				return
			var path := "res://grid.res"
			if ResourceSaver.save(template, path) != OK:
				push_error("Could not save inspector template")
				return
			actor.prepared_resource = ResourceLoader.load(path, "", ResourceLoader.CACHE_MODE_IGNORE)
			# The headless editor has no texture for a scene thumbnail.
			EditorInterface.save_scene_as(SCENE, false)
			if EditorInterface.close_scene() != OK:
				push_error("Could not close the baked scene")
				return
			print("INSPECTOR BAKE PASS ", template.data.size(), " bytes")
			return
		push_error("Bake source grid button missing or disabled")
		return
	push_error("The editor did not open the fixture")
