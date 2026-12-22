extends RigidBody3D
## Mesh and collision coordinates remain in the original model frame, even
## after a moving fragment splits. Only the center of mass moves within it.

const State = preload("res://addons/rivenfjord/debris_state.gd")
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
var lease := 0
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
var pending_strike := -1
var reserved := 0
var _tiles: Dictionary[Vector3i, MeshInstance3D] = {}
var _spares: Array[MeshInstance3D] = []
var _owners: Array[int] = []
var _boxes: Array = []
var _box_bias := 0.0
var pool: Node
var assembly: RigidBody3D
var _assembly_layer := 0
var _assembly_mask := 0
var _assembly_pose := Transform3D.IDENTITY
var _installing := {}
var _detached_space := false
var contact_heard := false
var _model: Node3D


# One visual transform for all tiles and trim. Newly replaced meshes get
# the same sub-tick pose even if the physical body has already moved on.
func _visual_parent() -> Node3D:
	if _model:
		return _model
	if not pool or not pool.interpolate_visuals or not is_physics_interpolated_and_enabled():
		return self
	_model = Node3D.new()
	_model.name = "InterpolatedModel"
	# Inherit visibility, but never apply the parent's discrete pose twice.
	_model.top_level = true
	_model.physics_interpolation_mode = Node.PHYSICS_INTERPOLATION_MODE_OFF
	add_child(_model)
	_model.global_transform = global_transform
	return _model


func update_visual() -> void:
	if not _model:
		return
	if is_instance_valid(assembly):
		_model.global_transform = assembly.get_global_transform_interpolated() * transform
	else:
		_model.global_transform = get_global_transform_interpolated()


func reset_visual() -> void:
	if _model:
		get_global_transform_interpolated()
		_model.global_transform = global_transform
	reset_physics_interpolation()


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
	reset_visual()
	visible = true


func leave_staged_assembly() -> void:
	visible = false
	reparent(pool, true)
	global_transform = _assembly_pose
	assembly = null
	restore_shape_owners()
	reset_visual()


func restore_shape_owners() -> void:
	for owner in _owners:
		shape_owner_set_disabled(owner, false)


func leave_assembly(linear: Vector3, angular: Vector3, asleep: bool) -> void:
	reparent(pool, true)
	assembly = null
	restore_shape_owners()
	collision_layer = _assembly_layer
	collision_mask = _assembly_mask
	freeze = false
	set_motion(linear, angular, center_of_mass, asleep)
	arm(generation, spent, pool.chain_depth)
	reset_visual()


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
	# A segment starting exactly on a one-sided triangle may miss it.
	# Extend only the query, covering the previous clearance even if the
	# contact solver has pushed the centre slightly through the surface.
	var direction := previous.direction_to(center)
	var origin := previous - direction * 0.01
	# A grazing approach barely extends above the surface. Start at
	# least 1 cm above the previous centre on shallow ground approaches.
	if absf(direction.y) < 0.5:
		origin.y = previous.y + 0.01
	_terrain_sweep.from = origin
	_terrain_sweep.to = center + direction * 0.001
	var hit := state.get_space_state().intersect_ray(_terrain_sweep)
	if hit.is_empty():
		return
	var normal: Vector3 = hit.normal
	var depth := normal.dot(hit.position - center)
	if depth < 0.0 or not normal.is_normalized() or normal.dot(direction) >= 0.0:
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
		if not collider is StaticBody3D and (not pool or (contact_heard and not pool.surface_hit.is_valid())):
			continue
		var point := state.get_contact_collider_position(i)
		var velocity := _incoming + _spin.cross(point - center) - state.get_contact_collider_velocity_at_position(i)
		var speed := -velocity.dot(state.get_contact_local_normal(i))
		if speed >= 3.5 and not contact_heard and pool:
			pool.observe_contact(self, point, state.get_contact_local_normal(i), speed)
		if speed >= 6.0 and pool:
			pool.queue_collision(self, collider, state.get_contact_collider_shape(i),
				point, state.get_contact_local_normal(i), speed)
		if collider is StaticBody3D and (speed > strongest or (target and speed == strongest and pool.control_contacts)):
			var candidate = pool.contact_target(self, collider, speed)
			if candidate and (speed > strongest or pool.prefer_contact(candidate, point, target,
					state.get_contact_collider_position(index))):
				strongest = speed
				index = i
				target = candidate
	_incoming = state.linear_velocity
	_spin = state.angular_velocity
	if index >= 0:
		var point := state.get_contact_collider_position(index)
		var inward := -state.get_contact_local_normal(index)
		if pool.queue_contact(self, target, point, inward, strongest) and not pool.control_contacts:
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
		_visual_parent().add_child(node)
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
	_clear_shapes_from(0)
	_boxes = []
	_installing.clear()
	_attach_space()
	for coord: Vector3i in _tiles.keys():
		_recycle_tile(coord)
	palette = {}
	volume = null
	_encoded = ""
	source_id = ""
	pending = null
	pending_strike = -1
	reserved = 0


func _install_tiles(limit: int) -> bool:
	var batch: Array = volume.take_tiles(limit)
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
				_visual_parent().add_child(tile)
				_tiles[coord] = tile
			else:
				_tiles[coord] = _spares.pop_back()
		_tiles[coord].mesh = mesh
	return batch.is_empty() or volume.tiles_left() == 0


func _install_box(box: AABB, i: int, shapes: Dictionary, bias: float) -> void:
	# A shape owner stores a transform on the body without an extra Node3D
	# per cuboid. Cache repeated shapes across identical masonry and planks.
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
	begin_install(field, samples, budget, density, shapes, impact_hull, substrate, bias, false)
	while not advance_install(32, 256):
		pass


func _attach_space() -> void:
	if _detached_space:
		if is_inside_tree() and get_world_3d():
			PhysicsServer3D.body_set_space(get_rid(), get_world_3d().space)
		_detached_space = false


func _clear_shapes_from(first: int) -> void:
	# Removing the last shape first avoids renumbering later shapes.
	for i in range(_owners.size() - 1, first - 1, -1):
		shape_owner_clear_shapes(_owners[i])


func _prepare_boxes(props: Dictionary, bias: float) -> int:
	# Shape indices are observable by the physics backend. Only keep an
	# exact prefix, never reorder boxes around a changed or removed shape.
	var boxes: Array = [] if props.has("hull") or props.has("source_hull") else props.boxes
	var keep := 0
	if _box_bias == bias:
		var count := mini(_boxes.size(), boxes.size())
		while keep < count and _boxes[keep] == boxes[keep]:
			keep += 1
	if not _boxes.is_empty():
		_clear_shapes_from(keep)
	_boxes = boxes
	_box_bias = bias
	return keep


## Only hidden reserved members may be detached. Shape owners stay on their
## original collision object, which enters its space once with all shapes.
func begin_install(field: Object, samples: int, budget: int, density: float, shapes: Dictionary,
		impact_hull: bool, substrate: int, bias: float, staged: bool) -> void:
	if staged:
		PhysicsServer3D.body_set_space(get_rid(), RID())
		_detached_space = true
	# An active edit completes synchronously. Keep its old boxes until
	# the new layout is known. A staged install can span several frames.
	if staged or _boxes.is_empty():
		_clear_shapes_from(0)
		_boxes = []
	set_detail(null)
	continuous_cd = bias > 0.0
	volume = field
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
	_installing = {"phase": 0, "samples": samples, "budget": budget, "density": density,
		"shapes": shapes, "impact": impact_hull, "substrate": substrate, "bias": bias,
		"pitch": pitch, "skin": skin, "index": 0}


## One native archive/props call, a bounded tile upload or a bounded shape
## installation per step. The pool checks its budget between these units.
func advance_install(tile_limit: int = 1, shape_limit: int = 1) -> bool:
	match int(_installing.phase):
		0:
			_encoded = State.encoded_delta(volume)
			_installing.phase = 1
		1:
			if _install_tiles(tile_limit):
				_installing.phase = 2
		2:
			_installing.props = volume.mass_boxes(_installing.budget, _installing.impact,
				_installing.substrate, _installing.density, _installing.skin)
			_installing.index = _prepare_boxes(_installing.props, _installing.bias)
			_hull = false
			physics_material_override = null
			_installing.phase = 3
		3:
			var props: Dictionary = _installing.props
			if props.has("hull") or props.has("source_hull"):
				_install_hull(props, _installing.bias)
				_installing.phase = 4
			else:
				var end := mini(props.boxes.size(), int(_installing.index) + shape_limit)
				for i in range(_installing.index, end):
					_install_box(props.boxes[i], i, _installing.shapes, _installing.bias)
				_installing.index = end
				if end == props.boxes.size():
					_installing.phase = 4
		4:
			_finish_install(_installing.props, _installing.samples, _installing.density,
				_installing.pitch, _installing.skin)
			_installing.clear()
			_attach_space()
			return true
	return false


## Only eight distinct corners can substitute for a certified convex hull.
## A bevel, skew, missing corner or even an uncertain bound keeps the hull.
static func _exact_source_box(points: PackedVector3Array) -> AABB:
	if points.size() != 8:
		return AABB()
	var box := AABB(points[0], Vector3.ZERO)
	for point in points:
		box = box.expand(point)
	if not box.has_volume():
		return AABB()
	for i in 8:
		if not points.has(box.get_endpoint(i)):
			return AABB()
	return box


func _install_hull(props: Dictionary, bias: float) -> void:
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
		# Godot Physics can eject slender hulls squeezed between two
		# heavy faces. Use native box contacts for exact rectangular
		# members. Jolt uses zero custom bias and retains its swept hull.
		if bias > 0.0:
			var box := _exact_source_box(props.source_hull)
			if box.has_volume():
				_install_box(box, 0, _installing.shapes, bias)
				return
		if _owners.is_empty():
			_owners.append(create_shape_owner(self))
		var original := ConvexPolygonShape3D.new()
		original.points = props.source_hull
		original.margin = 0.001
		if bias > 0:
			original.custom_solver_bias = bias
		shape_owner_set_transform(_owners[0], Transform3D.IDENTITY)
		shape_owner_add_shape(_owners[0], original)


func _finish_install(props: Dictionary, samples: int, density: float, pitch: float, skin: float) -> void:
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
	if is_instance_valid(pool) and pool.terrain_mask:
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
		if not assembly.joints.is_empty():
			var slot: int = assembly.members.find(self)
			result.joint_slot = slot
			result.joints = Array(assembly.joints[slot])
	return result
