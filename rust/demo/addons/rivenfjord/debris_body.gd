extends RigidBody3D
## Mesh and collision coordinates remain in the original model frame, even
## after a moving fragment splits. Only the center of mass moves within it.

static var _stone: PhysicsMaterial
var _hull := false
var _detail: Node3D
var volume
var _encoded := ""
var source_id: String
var remaining: float
var paint: int
var palette: Dictionary
var pending
var reserved := 0
var _tiles: Dictionary[Vector3i, MeshInstance3D] = {}
var _spares: Array[MeshInstance3D] = []
var _owners: Array[int] = []


func _init() -> void:
	freeze = true
	collision_layer = 0
	collision_mask = 0
	center_of_mass_mode = CENTER_OF_MASS_MODE_CUSTOM
	can_sleep = true


func _recycle_tile(coord: Vector3i) -> void:
	var tile := _tiles[coord]
	tile.mesh = null
	_spares.append(tile)
	_tiles.erase(coord)


## Optional visual detail follows the rigid body. Discard its old attachment
## on a new edit or retirement so a pooled body never reuses another's trim.
func set_detail(node: Node3D, replace_tiles: bool = false) -> void:
	if is_instance_valid(_detail):
		_detail.free()
	_detail = node
	if node:
		add_child(node)
	for tile: MeshInstance3D in _tiles.values():
		tile.visible = not replace_tiles


func retire() -> void:
	set_detail(null)
	_hull = false
	physics_material_override = null
	freeze = true
	visible = false
	collision_layer = 0
	collision_mask = 0
	linear_velocity = Vector3.ZERO
	angular_velocity = Vector3.ZERO
	for id in _owners:
		shape_owner_clear_shapes(id)
	for coord: Vector3i in _tiles.keys():
		_recycle_tile(coord)
	palette = {}
	volume = null
	_encoded = ""
	source_id = ""
	pending = null
	reserved = 0


func _install_tiles() -> void:
	while volume.tiles_left() > 0:
		var batch: Array = volume.take_tiles(32)
		if batch.is_empty():
			break
		for data: Dictionary in batch:
			var coord: Vector3i = data.coord
			var mesh: ArrayMesh = data.mesh
			if not mesh:
				if _tiles.has(coord):
					_recycle_tile(coord)
				continue
			var slots: PackedInt32Array = data.slots
			for i in slots.size():
				mesh.surface_set_material(i, palette.get(slots[i]))
			if not _tiles.has(coord):
				if _spares.is_empty():
					var tile := MeshInstance3D.new()
					add_child(tile)
					_tiles[coord] = tile
				else:
					_tiles[coord] = _spares.pop_back()
			_tiles[coord].mesh = mesh


func _install_boxes(boxes: Array, shapes: Dictionary) -> void:
	# A shape owner stores a transform on the body without an extra Node3D
	# per cuboid. Cache repeated shapes across identical masonry and planks.
	for id in _owners:
		shape_owner_clear_shapes(id)
	for i in boxes.size():
		var box: AABB = boxes[i]
		if i >= _owners.size():
			_owners.append(create_shape_owner(self))
		if not shapes.has(box.size):
			var shape := BoxShape3D.new()
			shape.size = box.size
			if shapes.size() >= 512:
				shapes.clear()
			shapes[box.size] = shape
		shape_owner_set_transform(_owners[i], Transform3D(Basis.IDENTITY, box.get_center()))
		shape_owner_add_shape(_owners[i], shapes[box.size])


func install(field: Object, samples: int, budget: int, density: float, shapes: Dictionary,
		impact_hull: bool = false) -> void:
	set_detail(null)
	volume = field
	_encoded = Marshalls.raw_to_base64(field.delta())
	_install_tiles()
	var props: Dictionary = volume.mass_boxes(budget, impact_hull)
	_hull = props.has("hull")
	if _hull:
		if not _stone:
			_stone = PhysicsMaterial.new()
			_stone.friction = 0.32
		physics_material_override = _stone
		if _owners.is_empty():
			_owners.append(create_shape_owner(self))
		var hull := ConvexPolygonShape3D.new()
		hull.points = props.hull
		shape_owner_set_transform(_owners[0], Transform3D.IDENTITY)
		shape_owner_add_shape(_owners[0], hull)
	else:
		physics_material_override = null
		_install_boxes(props.boxes, shapes)
	var pitch: float = volume.actual_pitch()
	mass = maxf(0.01, density * samples * pitch * pitch * pitch)
	center_of_mass = props.center
	inertia = props.inertia * mass


## A split inherits the parent's velocity field at the child's center of mass.
func set_motion(linear: Vector3, angular: Vector3, previous_center: Vector3, asleep: bool) -> void:
	var offset := global_basis * (center_of_mass - previous_center)
	linear_velocity = linear + angular.cross(offset)
	angular_velocity = angular
	sleeping = asleep


func snapshot() -> Dictionary:
	var pose := global_transform
	var values := []
	for v: Vector3 in [pose.basis.x, pose.basis.y, pose.basis.z, pose.origin]:
		values.append_array([v.x, v.y, v.z])
	var v := linear_velocity
	var w := angular_velocity
	return {
		"version": 1, "source_id": source_id, "delta": _encoded,
		"pose": values, "linear": [v.x, v.y, v.z], "angular": [w.x, w.y, w.z],
		"sleeping": sleeping, "remaining": remaining, "paint": paint, "impact_hull": _hull
	}
