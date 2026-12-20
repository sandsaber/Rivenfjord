extends RigidBody3D
## Mesh and collision coordinates remain in the original model frame, even
## after a moving fragment splits. Only the center of mass moves within it.

static var _stone: PhysicsMaterial
var _hull := false
var _detail: Node3D
var volume
var generation := 0
var spent := false
var _incoming := Vector3.ZERO
var _spin := Vector3.ZERO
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


func _notification(what: int) -> void:
	# Freed outside the pool: tell it while this body's state can still be read.
	if what == NOTIFICATION_PREDELETE:
		var pool = get_parent()
		if pool and pool.has_method("forget"):
			pool.forget(self)


func arm(depth: int, used: bool, limit: int) -> void:
	generation = depth
	spent = used
	_incoming = linear_velocity
	_spin = angular_velocity
	max_contacts_reported = 4 if not spent and depth < limit else 0


func _integrate_forces(state: PhysicsDirectBodyState3D) -> void:
	if not max_contacts_reported or spent or freeze:
		return
	var strongest := 0.75
	var target: Node
	var index := -1
	var center := state.transform * center_of_mass
	for i in state.get_contact_count():
		var collider := state.get_contact_collider_object(i)
		if not collider is StaticBody3D:
			continue
		var point := state.get_contact_collider_position(i)
		var velocity := _incoming + _spin.cross(point - center) - state.get_contact_collider_velocity_at_position(i)
		var speed := -velocity.dot(state.get_contact_local_normal(i))
		if speed > strongest:
			var candidate = get_parent().contact_target(self, collider, speed)
			if candidate:
				strongest = speed
				index = i
				target = candidate
	_incoming = state.linear_velocity
	_spin = state.angular_velocity
	if index >= 0:
		var point := state.get_contact_collider_position(index)
		var inward := -state.get_contact_local_normal(index)
		if get_parent().queue_contact(self, target, point, inward, strongest):
			spent = true
			_disarm.call_deferred()


func _disarm() -> void:
	if spent:
		max_contacts_reported = 0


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
	max_contacts_reported = 0
	spent = true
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


func _install_boxes(boxes: Array, shapes: Dictionary, bias: float) -> void:
	# A shape owner stores a transform on the body without an extra Node3D
	# per cuboid. Cache repeated shapes across identical masonry and planks.
	for id in _owners:
		shape_owner_clear_shapes(id)
	for i in boxes.size():
		var box: AABB = boxes[i]
		if i >= _owners.size():
			_owners.append(create_shape_owner(self))
		var key := [box.size, bias]
		if not shapes.has(key):
			var shape := BoxShape3D.new()
			shape.size = box.size
			if bias > 0:
				shape.custom_solver_bias = bias
			if shapes.size() >= 512:
				shapes.clear()
			shapes[key] = shape
		shape_owner_set_transform(_owners[i], Transform3D(Basis.IDENTITY, box.get_center()))
		shape_owner_add_shape(_owners[i], shapes[key])


func install(field: Object, samples: int, budget: int, density: float, shapes: Dictionary,
		impact_hull: bool = false, substrate: int = 0, bias: float = 0.0) -> void:
	# A reinstall replaces every earlier contact shape.
	for id in _owners:
		shape_owner_clear_shapes(id)
	set_detail(null)
	continuous_cd = bias > 0.0
	volume = field
	_encoded = Marshalls.raw_to_base64(field.delta())
	_install_tiles()
	var pitch: float = volume.actual_pitch()
	# Leave clearance at seams without opening gaps inside the compound.
	var skin := minf(0.08, pitch * 0.32) if bias > 0 else 0.0
	# Jolt has no per-shape solver bias. Keep the same contact clearance
	# and CCD on both backends, and set bias only where supported.
	if bias > 0 and get_world_3d().direct_space_state.get_class() != "GodotPhysicsDirectSpaceState3D":
		bias = 0.0
	var props: Dictionary = volume.mass_boxes(budget, impact_hull, substrate, density, skin)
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
	elif props.has("source_hull"):
		# This is an intact structural part. Keep its friction and archive
		# identity distinct from a chip launched by an impact.
		physics_material_override = null
		if _owners.is_empty():
			_owners.append(create_shape_owner(self))
		var original := ConvexPolygonShape3D.new()
		original.points = props.source_hull
		original.margin = 0.001
		if bias > 0:
			original.custom_solver_bias = bias
		shape_owner_set_transform(_owners[0], Transform3D.IDENTITY)
		shape_owner_add_shape(_owners[0], original)
	else:
		physics_material_override = null
		_install_boxes(props.boxes, shapes, bias)
	var physical_mass: float = props.get("mass_kg", density * samples * pitch * pitch * pitch)
	mass = maxf(0.01, physical_mass)
	center_of_mass = props.get("mass_center", props.center)
	inertia = props.mass_inertia * (mass / physical_mass) if props.has("mass_inertia") else props.inertia * mass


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
		"sleeping": sleeping, "remaining": remaining, "paint": paint, "impact_hull": _hull,
		"generation": generation, "spent": spent
	}
