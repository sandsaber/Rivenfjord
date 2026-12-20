extends RefCounted
## The intact body stays active until every replacement tile is ready. Later
## edits can publish one tile at a time, or hold changed pairs until all
## detached bodies are ready to take over in the same frame.

static var _cache: Dictionary = {}

var _source: MeshInstance3D
var _source_layers: int
var _original: StaticBody3D
var _body: StaticBody3D
var _layer: int
var _tiles: Dictionary[Vector3i, Array] = {}
var _staged: Dictionary[Vector3i, Array] = {}
## Published tiles that have no collider yet, oldest first: [position, faces].
var _shapeless: Array[Array] = []
## The same of the tiles a publication staged and does not show yet. They are
## owed once their publication shows them, and never to the tile a staged
## one replaces: that keeps the debt of its own faces.
var _staged_shapeless: Array[Array] = []
var _defer := false
var _disabled: Array[CollisionShape3D] = []


static func _invalidate(id: int) -> void:
	_cache.erase(id)


static func _shape(mesh: Mesh, baked_scale: Vector3) -> ConcavePolygonShape3D:
	var id := mesh.get_instance_id()
	var scales: Dictionary = _cache.get(id, {})
	if scales.has(baked_scale):
		var existing: ConcavePolygonShape3D = scales[baked_scale].get_ref()
		if existing:
			return existing
	var bounds := mesh.get_aabb()
	# A sheet may lie in one plane. The bake gives it a thickness behind it.
	if not bounds.is_finite() or not (bounds.end * baked_scale).is_finite() \
			or not (bounds.position * baked_scale).is_finite():
		return null
	var faces := mesh.get_faces()
	if faces.is_empty() or faces.size() > 3 * (1 << 20):
		return null
	var shape := ConcavePolygonShape3D.new()
	shape.backface_collision = true
	if baked_scale != Vector3.ONE:
		faces = Transform3D(Basis.from_scale(baked_scale), Vector3.ZERO) * faces
		if baked_scale.x < 0:
			faces.reverse()
	shape.set_faces(faces)
	if not _cache.has(id):
		mesh.changed.connect(_invalidate.bind(id), CONNECT_ONE_SHOT)
		if _cache.size() >= 256:
			for key in _cache.keys():
				if not is_instance_id_valid(key):
					_cache.erase(key)
		_cache[id] = scales
	if scales.size() >= 64:
		for key in scales.keys():
			if not scales[key].get_ref():
				scales.erase(key)
	scales[baked_scale] = weakref(shape)
	return shape


## A collider of this add-on keeps a transparent debug color. In a debug
## build of the engine, a collider that takes a shape gives it its own debug
## color, and a concave shape answers a new color by building its tree again
## on the calling thread. A shape starts out transparent, so the color is
## never new, and the collider gives the shape nothing to build.
static func _collider() -> CollisionShape3D:
	var collider := CollisionShape3D.new()
	if "debug_color" in collider:
		collider.debug_color = Color(0, 0, 0, 0)
	return collider


func attach(actor: Node3D, source: MeshInstance3D, baked_scale: Vector3, layer: int,
		shapes: Array[CollisionShape3D]) -> String:
	# Automatically adopt only a body whose direct mesh and shape are unambiguous.
	var original_shapes := shapes.duplicate()
	if original_shapes.is_empty() and source.get_parent() is StaticBody3D:
		var meshes := 0
		for child in source.get_parent().get_children():
			if child is MeshInstance3D:
				meshes += 1
			elif child is CollisionShape3D and not child.disabled:
				original_shapes.append(child)
		if not original_shapes.is_empty() and (meshes > 1 or original_shapes.size() > 1):
			return "Assign source_shapes explicitly for a shared StaticBody3D"
	for original in original_shapes:
		if not is_instance_valid(original) or not original.get_parent() is StaticBody3D:
			return "Invalid source collision shape"
	var shape := _shape(source.mesh, baked_scale)
	if not shape:
		return "Source mesh needs a triangle surface within the input budget"
	_source = source
	_source_layers = source.layers
	_layer = layer
	_original = StaticBody3D.new()
	_original.name = "Intact"
	_original.collision_layer = layer
	_original.collision_mask = 0
	var collider := _collider()
	collider.shape = shape
	_original.add_child(collider)
	actor.add_child(_original)
	for original in original_shapes:
		if not original.disabled:
			original.disabled = true
			_disabled.append(original)
	return ""


func stage(actor: Node3D, defer: bool = false) -> void:
	_defer = defer
	if _body:
		return
	_body = StaticBody3D.new()
	_body.name = "Tiles"
	_body.collision_mask = 0
	_body.collision_layer = 0
	_body.visible = false
	actor.add_child(_body)


## Draws the shaders of a publication once behind a loading screen, so that
## their first compilation stays away from the first cut of a game: a mesh in
## the layout of the tiles, under each material. Free this node before the
## viewport is revealed.
static func warm_up(camera: Camera3D, materials: Array) -> Node3D:
	var holder := Node3D.new()
	holder.name = "TileWarmUp"
	camera.add_child(holder)
	# A surface with a second UV set has its own layout.
	var samples := [_sample(false), _sample(true)]
	var seen := {}
	for material in materials:
		if not material is Material or seen.has(material):
			continue
		seen[material] = true
		for mesh: ArrayMesh in samples:
			var visual := MeshInstance3D.new()
			visual.mesh = mesh
			visual.material_override = material
			visual.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_ON
			visual.position = Vector3(0, 0, -2)
			holder.add_child(visual)
	return holder


## Two triangles the size of a few pixels in front of a camera, in the layout
## of a tile surface: unindexed, with a normal, a tangent, a color and UVs.
static func _sample(secondary: bool) -> ArrayMesh:
	var size := 0.04
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = PackedVector3Array([
		Vector3(-size, size, 0), Vector3(size, size, 0), Vector3(size, -size, 0),
		Vector3(-size, size, 0), Vector3(size, -size, 0), Vector3(-size, -size, 0)])
	arrays[Mesh.ARRAY_NORMAL] = PackedVector3Array([
		Vector3.BACK, Vector3.BACK, Vector3.BACK, Vector3.BACK, Vector3.BACK, Vector3.BACK])
	var tangent := PackedFloat32Array()
	for i in 6:
		tangent.append_array([1.0, 0.0, 0.0, 1.0])
	arrays[Mesh.ARRAY_TANGENT] = tangent
	arrays[Mesh.ARRAY_COLOR] = PackedColorArray([
		Color.WHITE, Color.WHITE, Color.WHITE, Color.WHITE, Color.WHITE, Color.WHITE])
	var uv := PackedVector2Array([
		Vector2(0, 0), Vector2(1, 0), Vector2(1, 1), Vector2(0, 0), Vector2(1, 1), Vector2(0, 1)])
	arrays[Mesh.ARRAY_TEX_UV] = uv
	if secondary:
		arrays[Mesh.ARRAY_TEX_UV2] = uv
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	return mesh


## Installs a tile, and answers the microseconds spent on its collider. The
## tree of a concave shape is built on the calling thread: the physics
## server queues what other threads ask of it, and runs it here. A tile
## installed with its collider deferred shows at once and has no collision
## until build_collision() gives it one.
func apply(tile: Dictionary, material_for: Callable, defer_shape := false) -> int:
	var pos: Vector3i = tile.coord
	var mesh: ArrayMesh = tile.mesh
	var nodes: Array = [] if _defer else _tiles.get(pos, [])
	if not mesh:
		if _defer:
			_staged[pos] = []
			return 0
		for i in _shapeless.size():
			if _shapeless[i][0] == pos:
				_shapeless.remove_at(i)
				break
		if nodes.is_empty():
			return 0
		nodes[1].free()
		nodes[0].free()
		_tiles.erase(pos)
		return 0
	if nodes.is_empty():
		nodes = [MeshInstance3D.new(), _collider()]
		if _defer:
			nodes[0].visible = false
			# The first replacement body already has zero layer and mask.
			# Build enabled shapes on it incrementally. Enabling them one
			# by one at commit makes Jolt rebuild the compound every time.
			nodes[1].disabled = not is_instance_valid(_original)
			_staged[pos] = nodes
		else:
			_tiles[pos] = nodes
		nodes[0].layers = _source_layers
		nodes[0].cast_shadow = _source.cast_shadow
		nodes[0].material_overlay = _source.material_overlay
		_body.add_child(nodes[0])
		_body.add_child(nodes[1])
	var visual: MeshInstance3D = nodes[0]
	visual.mesh = mesh
	for surface in mesh.get_surface_count():
		visual.set_surface_override_material(surface, material_for.call(tile.slots[surface]))
	if not defer_shape:
		var start := Time.get_ticks_usec()
		nodes[1].shape = _shape_of(tile.faces)
		return Time.get_ticks_usec() - start
	# The collider keeps the last shape of the tile, if it had one, until the new one is built.
	if not nodes[1].shape:
		nodes[1].disabled = true
	if _defer:
		_staged_shapeless.append([pos, tile.faces])
		return 0
	for entry in _shapeless:
		if entry[0] == pos:
			entry[1] = tile.faces
			return 0
	_shapeless.append([pos, tile.faces])
	return 0


static func _shape_of(faces: PackedVector3Array) -> ConcavePolygonShape3D:
	var shape := ConcavePolygonShape3D.new()
	shape.set_faces(faces)
	return shape


## Published tiles that have no collider yet.
func collision_left() -> int:
	return _shapeless.size()


## Builds the colliders of the tiles that have none, oldest first, for at
## most the given time, and answers the microseconds spent. With `every`
## set, the budget does not stop it.
func build_collision(budget_us: int, every := false) -> int:
	var start := Time.get_ticks_usec()
	while not _shapeless.is_empty():
		var entry: Array = _shapeless.pop_front()
		# A tile that was removed since has nothing left to collide with.
		if _tiles.has(entry[0]):
			var nodes: Array = _tiles[entry[0]]
			nodes[1].shape = _shape_of(entry[1])
			# A tile staged for a later publication stays without collision until then.
			nodes[1].disabled = _staged.has(entry[0])
		if not every and Time.get_ticks_usec() - start >= budget_us:
			break
	return Time.get_ticks_usec() - start


## Drops what a publication staged. The tiles shown keep their meshes, and
## each of them keeps the collider it owes for its own faces: what the staged
## tiles deferred left with them.
func discard() -> void:
	for nodes: Array in _staged.values():
		for node in nodes:
			node.free()
	_staged.clear()
	_defer = false
	_staged_shapeless.clear()
	_shapeless = _shapeless.filter(func(entry: Array) -> bool: return _tiles.has(entry[0]))


## Shows what a publication staged in place of the tiles it replaces.
func publish() -> void:
	for pos in _staged:
		for node in _tiles.get(pos, []):
			node.free()
		var pair := _staged[pos]
		if pair.is_empty():
			_tiles.erase(pos)
		else:
			_tiles[pos] = pair
			pair[0].visible = true
			if pair[1].disabled and pair[1].shape:
				pair[1].disabled = false
	_staged.clear()
	_defer = false
	# A tile the publication removed owes no collider. What the tiles it
	# shows deferred is owed from now; the pair each replaced took its own
	# debt along.
	_shapeless = _shapeless.filter(func(entry: Array) -> bool: return _tiles.has(entry[0]))
	for entry in _staged_shapeless:
		if _tiles.has(entry[0]):
			_shapeless = _shapeless.filter(func(old: Array) -> bool: return old[0] != entry[0])
			_shapeless.append(entry)
	_staged_shapeless.clear()
	if not _original:
		return
	# Leave child attachments visible and the source resource untouched.
	_source.layers = 0
	_original.free()
	_original = null
	_body.visible = true
	_body.collision_layer = _layer


func release() -> void:
	for body in [_original, _body]:
		if is_instance_valid(body):
			body.queue_free()
	if is_instance_valid(_source):
		_source.layers = _source_layers
	for shape in _disabled:
		if is_instance_valid(shape):
			shape.disabled = false
	_disabled.clear()
	_tiles.clear()
	_staged.clear()
	_shapeless.clear()
	_staged_shapeless.clear()
