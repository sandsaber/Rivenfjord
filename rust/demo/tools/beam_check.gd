extends SceneTree
## Exercise recovery before a queued break, then drain the actual handoff.
const Actor = preload("res://addons/rivenfjord/fracture.gd")
const Pool = preload("res://addons/rivenfjord/debris.gd")
const Beam = preload("res://addons/rivenfjord/beam.gd")
var failed := false


func _initialize() -> void:
	_run.call_deferred()


func _check(value: bool, reason: String) -> void:
	if not value:
		failed = true
		push_error(reason)


func _run() -> void:
	create_timer(30).timeout.connect(func(): quit(2))
	var pool := Pool.new()
	pool.substrates["Beam"] = 2
	root.add_child(pool)
	var mesh := MeshInstance3D.new()
	var box := BoxMesh.new()
	box.size = Vector3(8, 1, 2)
	mesh.mesh = box
	root.add_child(mesh)
	var actor := Actor.new()
	actor.pitch = .125
	actor.debris_source_id = "Beam"
	actor.debris_pool = pool
	actor.material_id = 2
	actor.support_faces = 1
	actor.max_fragments = 4
	root.add_child(actor)
	_check(actor.setup(mesh) and actor.prepare(), "Beam preparation failed")
	while actor.is_busy():
		await process_frame
	var beam := Beam.new()
	var empty := PackedFloat32Array()
	var posts := PackedFloat32Array([-.75, 3.5])
	var weights := PackedVector2Array([Vector2(2.25, 400)])
	_check(actor.volume.beam_stress(2, PackedFloat32Array([0.,0.]), weights).is_empty(), "Duplicate prop accepted")
	_check(not beam.advance(actor, empty, weights, .4) and beam.strain > 0., "Missing overload")
	_check(not beam.advance(actor, posts, weights, .4) and beam.strain == 0., "Repair did not reset strain")
	_check(not beam.advance(actor, empty, weights, .4), "Old strain survived a repair")
	pool.max_bodies = 1
	_check(not beam.advance(actor, empty, weights, .4) and not actor.is_busy() and pool.active_count() == 0,
		"Insufficient slots changed the scene")
	pool.max_bodies = 8
	_check(beam.advance(actor, empty, weights, .1), "Failed to resume the pending break")
	while actor.is_busy() or pool.is_busy():
		await process_frame
	_check(not beam.advance(actor, empty, weights, 1.), "Repeated release")
	var saved := pool.snapshot()
	var resolve := func(_id: String): return {"volume":actor.volume, "materials":actor.material_for, "layer":8}
	_check(saved.size() > 1 and pool.restore(saved, resolve), "Could not reload beam fragments")
	var total := actor.solid_count()
	for part in pool.members():
		total += part.volume.solid_count()
	_check(total == actor.initial_solid_count, "Beam samples changed on reload")
	if not failed:
		print("BEAM PASS ", total, " samples, ", saved.size(), " bodies")
	quit(int(failed))
