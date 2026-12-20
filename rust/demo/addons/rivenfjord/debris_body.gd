extends RigidBody3D
## Mesh and collision coordinates remain in the original model frame, even
## after a moving fragment splits. Only the center of mass moves within it.

static var _stone: PhysicsMaterial
static var _masonry: PhysicsMaterial


# Keep the surface response continuous when a joint gives way. These
# coefficients are an opt-in demo preset for rough moving masonry.
static func configure_structure(body: RigidBody3D) -> void:
	if not _masonry:
		_masonry = PhysicsMaterial.new()
		_masonry.friction = 0.6
	body.physics_material_override = _masonry
	body.angular_damp = 0.5
	body.linear_damp = 0.12

var _hull := false
var _terrain_sweep: PhysicsRayQueryParameters3D
var _last_center := Vector3.ZERO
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
var pool: Node
var assembly: RigidBody3D
var _assembly_layer := 0
var _assembly_mask := 0
var _assembly_pose := Transform3D.IDENTITY


func _init() -> void:
	freeze = true
	collision_layer = 0
	collision_mask = 0
	center_of_mass_mode = CENTER_OF_MASS_MODE_CUSTOM
	can_sleep = true


func _notification(what: int) -> void:
	# Freed outside the pool: tell it while this body's state can still be read.
	if what == NOTIFICATION_PREDELETE:
		if is_instance_valid(pool):
			pool.forget(self)


func enter_assembly(host: RigidBody3D, layer: int, mask: int) -> void:
	_assembly_layer = layer
	_assembly_mask = mask
	_assembly_pose = global_transform
	for owner in _owners:
		shape_owner_set_disabled(owner, true)
	assembly = host
	reparent(host, true)
	# All ancestors up to the prepared host keep the geometry hidden.
	visible = true
	reset_physics_interpolation()


func leave_staged_assembly() -> void:
	visible = false
	reparent(pool, true)
	global_transform = _assembly_pose
	assembly = null
	for owner in _owners:
		shape_owner_set_disabled(owner, false)
	reset_physics_interpolation()


func leave_assembly(linear: Vector3, angular: Vector3, asleep: bool) -> void:
	reparent(pool, true)
	assembly = null
	for owner in _owners:
		shape_owner_set_disabled(owner, false)
	collision_layer = _assembly_layer
	collision_mask = _assembly_mask
	freeze = false
	set_motion(linear, angular, center_of_mass, asleep)
	arm(generation, spent, pool.chain_depth)
	reset_physics_interpolation()


func arm(depth: int, used: bool, limit: int) -> void:
	generation = depth
	_last_center = to_global(center_of_mass)
	spent = used
	_incoming = linear_velocity
	_spin = angular_velocity
	max_contacts_reported = 4 if not spent and depth < limit else 0


# A heavy section can squeeze a lighter piece completely through the
# one-sided terrain triangles even with native CCD enabled. Sweep the
# occupied centre between successive solver poses. Resolve only the
# inward movement across an actual surface, retaining tangential motion.
func _sweep_ground(state: PhysicsDirectBodyState3D) -> void:
	var pose := state.transform
	var center := pose * center_of_mass
	var previous := _last_center
	_last_center = center
	if previous.distance_squared_to(center) < 0.00000001:
		return
	_terrain_sweep.from = previous
	_terrain_sweep.to = center
	var hit := state.get_space_state().intersect_ray(_terrain_sweep)
	if hit.is_empty():
		return
	var normal: Vector3 = hit.normal
	var depth := normal.dot(hit.position - center)
	if depth < 0.0 or not normal.is_normalized():
		return
	var correction := normal * (depth + 0.001)
	pose.origin += correction
	_last_center += correction
	state.transform = pose
	state.linear_velocity -= normal * minf(0.0, normal.dot(state.linear_velocity))


func _integrate_forces(state: PhysicsDirectBodyState3D) -> void:
	if _terrain_sweep and not freeze:
		_sweep_ground(state)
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
	# An intact source has no new fracture surface to separate. Keep
	# contact clearance below a quarter of its sampling pitch.
	if skin > 0 and volume.matches_source():
		skin = minf(skin, pitch * .20)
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
		if bias > 0:
			hull.custom_solver_bias = bias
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
	if skin > 0.0:
		if not _hull:
			configure_structure(self)
		else:
			angular_damp = 0.5
			linear_damp = 0.12
	else:
		angular_damp = 0.0
		linear_damp = 0.0
	var physical_mass: float = props.get("mass_kg", density * samples * pitch * pitch * pitch)
	mass = maxf(0.01, physical_mass)
	center_of_mass = props.get("mass_center", props.center)
	_terrain_sweep = null
	_last_center = to_global(center_of_mass)
	if is_instance_valid(pool) and pool.terrain_mask and get_world_3d().direct_space_state.get_class() == "GodotPhysicsDirectSpaceState3D":
		var nearest: PackedFloat32Array = volume.attachment_distances(PackedVector3Array([center_of_mass]))
		if not nearest.is_empty() and nearest[0] <= pitch * sqrt(3.) * .5:
			_terrain_sweep = PhysicsRayQueryParameters3D.create(Vector3.ZERO, Vector3.ZERO, pool.terrain_mask)
			_terrain_sweep.hit_back_faces = false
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
	var asleep := sleeping
	if is_instance_valid(assembly):
		v = assembly.linear_velocity + assembly.angular_velocity.cross(
			to_global(center_of_mass) - assembly.to_global(assembly.center_of_mass))
		w = assembly.angular_velocity
		asleep = assembly.sleeping
	var result := {
		"version": 1, "source_id": source_id, "delta": _encoded,
		"pose": values, "linear": [v.x, v.y, v.z], "angular": [w.x, w.y, w.z],
		"sleeping": asleep, "remaining": remaining, "paint": paint, "impact_hull": _hull,
		"generation": generation, "spent": spent
	}
	if is_instance_valid(assembly):
		result.assembly = assembly.token
	return result
