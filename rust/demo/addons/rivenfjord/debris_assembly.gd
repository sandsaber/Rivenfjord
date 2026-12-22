extends RigidBody3D
## The physical body of a released, still connected structural group. Each
## source keeps its own volume and collider definitions in a frozen child.
const Body = preload("res://addons/rivenfjord/debris_body.gd")

var members: Array[Body] = []
var joints: Array[PackedInt32Array] = []
var token := ""
const Landing = preload("landing.gd")
var landing: Landing
var _pool: Node
var _incoming := Vector3.ZERO
var _spin := Vector3.ZERO
var _shape_count := 0
var _prepared := 0
var _layer := 0
var _mask := 0
var _planned_linear := Vector3.ZERO
var _planned_angular := Vector3.ZERO
var _planned_sleep := false
var _bed_area := 0.0
var deleting := false


func _init() -> void:
	freeze = true
	visible = false
	collision_layer = 0
	collision_mask = 0
	center_of_mass_mode = CENTER_OF_MASS_MODE_CUSTOM
	# Report contacts even when secondary terrain damage is turned off.
	# Connections can fail independently of damage to other terrain actors.
	max_contacts_reported = 32


func _notification(what: int) -> void:
	if what == NOTIFICATION_PREDELETE:
		deleting = true
		if is_instance_valid(_pool):
			_pool.forget_assembly(self)


static func _diagonal(v: Vector3) -> Basis:
	return Basis(Vector3(v.x, 0, 0), Vector3(0, v.y, 0), Vector3(0, 0, v.z))


## Inertia tensor of a group in world axes, using each original body's
## sample-mass inertia and the parallel-axis theorem.
static func tensor(parts: Array, center: Vector3) -> Basis:
	var sum := Basis(Vector3.ZERO, Vector3.ZERO, Vector3.ZERO)
	for part: Body in parts:
		var rotation := part.global_basis
		var offset := part.to_global(part.center_of_mass) - center
		var own := rotation * _diagonal(part.inertia) * rotation.transposed()
		var shifted := _diagonal(Vector3.ONE * offset.length_squared())
		for axis in 3:
			sum[axis] += own[axis] + (shifted[axis] - offset * offset[axis]) * part.mass
	return sum


## A finite 3×3 positive definite symmetric matrix has three orthogonal
## principal axes. Godot takes diagonal inertia in the body's local frame.
## Jacobi rotations produce these axes without changing any source pose.
static func principal_axes(moment: Basis) -> Basis:
	var axes := Basis.IDENTITY
	for step in 24:
		var p := 0
		var q := 1
		for pair: Vector2i in [Vector2i(0, 2), Vector2i(1, 2)]:
			if absf(moment[pair.x][pair.y]) > absf(moment[p][q]):
				p = pair.x
				q = pair.y
		var off := moment[p][q]
		if absf(off) <= 1e-6 * maxf(moment[p][p], moment[q][q]):
			break
		var tau := (moment[q][q] - moment[p][p]) / (2.0 * off)
		var t := (1.0 if tau >= 0.0 else -1.0) / (absf(tau) + sqrt(1.0 + tau * tau))
		var c := 1.0 / sqrt(1.0 + t * t)
		var s := c * t
		var rotation := Basis.IDENTITY
		rotation[p][p] = c
		rotation[q][q] = c
		rotation[p][q] = -s
		rotation[q][p] = s
		moment = rotation.transposed() * moment * rotation
		axes = axes * rotation
	return axes.orthonormalized()


func velocity_at(point: Vector3) -> Vector3:
	return linear_velocity + angular_velocity.cross(point - to_global(center_of_mass))


func prepare(parts: Array, jobs: Dictionary, pool: Node, serial: String) -> void:
	_pool = pool
	token = serial
	members.assign(parts)
	# Both bearings can hit on the same tick. The bridge reported up to
	# 38 contacts on Jolt. Godot Physics can fill 96 on one bearing alone.
	if parts.size() > 2:
		var builtin := get_world_3d().direct_space_state.get_class() == "GodotPhysicsDirectSpaceState3D"
		max_contacts_reported = 256 if builtin else 64
	var total := 0.0
	var center := Vector3.ZERO
	var momentum := Vector3.ZERO
	var asleep := true
	for part in members:
		var job: Dictionary = jobs[part]
		if job.has("joints"):
			joints.append(job.joints)
		var angular: Vector3 = job.get("angular", Vector3.ZERO)
		var offset: Vector3 = part.global_basis * (part.center_of_mass - job.get("center", part.center_of_mass))
		var linear: Vector3 = job.get("linear", Vector3.ZERO) + angular.cross(offset)
		_bed_area = maxf(_bed_area, pool.foundation_areas.get(part.source_id, 0.0))
		total += part.mass
		center += part.to_global(part.center_of_mass) * part.mass
		momentum += linear * part.mass
		asleep = asleep and job.get("sleeping", false)
	center /= total
	var moment := tensor(members, center)
	var axes := principal_axes(moment)
	var diagonal := axes.transposed() * moment * axes
	var angular_momentum := Vector3.ZERO
	for part in members:
		var job: Dictionary = jobs[part]
		var angular: Vector3 = job.get("angular", Vector3.ZERO)
		var rotation := part.global_basis
		var offset := part.to_global(part.center_of_mass) - center
		var motion_offset: Vector3 = rotation * (part.center_of_mass - job.get("center", part.center_of_mass))
		var linear: Vector3 = job.get("linear", Vector3.ZERO) + angular.cross(motion_offset)
		angular_momentum += rotation * _diagonal(part.inertia) * rotation.transposed() * angular
		angular_momentum += offset.cross(linear * part.mass)
		continuous_cd = continuous_cd or part.continuous_cd
	mass = total
	center_of_mass = Vector3.ZERO
	inertia = Vector3(diagonal.x.x, diagonal.y.y, diagonal.z.z)
	global_transform = Transform3D(axes, center)
	_layer = jobs[members[0]].layer
	_mask = pool.collision_mask
	_planned_linear = momentum / total
	_planned_angular = axes * ((axes.transposed() * angular_momentum) / inertia)
	_planned_sleep = asleep


func ready() -> bool:
	return _prepared == members.size()


## Copy one member at a time; the prepared host has no active collisions or
## visible geometry. The district can spread this work over process frames.
func prepare_next() -> void:
	var part := members[_prepared]
	var local := global_transform.affine_inverse() * part.global_transform
	for owner in part.get_shape_owners():
		if part.is_shape_owner_disabled(owner) or part.shape_owner_get_shape_count(owner) == 0:
			continue
		var copied := create_shape_owner(part)
		shape_owner_set_transform(copied, local * part.shape_owner_get_transform(owner))
		for i in part.shape_owner_get_shape_count(owner):
			shape_owner_add_shape(copied, part.shape_owner_get_shape(owner, i))
			_shape_count += 1
	part.enter_assembly(self, _layer, _mask)
	_prepared += 1


func activate() -> void:
	if _pool.structural_bias > 0:
		Body.configure_structure(self)
	collision_layer = _layer
	collision_mask = _mask
	visible = true
	freeze = false
	linear_velocity = _planned_linear
	angular_velocity = _planned_angular
	sleeping = _planned_sleep
	_incoming = linear_velocity
	_spin = angular_velocity
	if _pool.interpolate_visuals and is_physics_interpolated_and_enabled():
		get_global_transform_interpolated()
	reset_physics_interpolation()


func member_for_shape(index: int) -> Body:
	if index < 0 or index >= _shape_count:
		return null
	# Owner IDs remain unchanged during the lifetime of the assembly. A ray
	# chooses a member by the actual shape it hit, even at shared seams.
	var owner_id := shape_find_owner(index)
	return shape_owner_get_owner(owner_id) as Body


func _integrate_forces(state: PhysicsDirectBodyState3D) -> void:
	if freeze or deleting:
		return
	var center := state.transform * center_of_mass
	# Both ends of a structure may hit different supports on the same
	# tick. A manifold can report a bearing repeatedly. Apply its strongest
	# qualifying contact once, without summing the solver's velocity change.
	if landing:
		var seam := landing.sample(state, _incoming, _spin, mass)
		if seam >= 0:
			_pool.queue_seam_break(self, seam)
	var broken := {}
	var contacts := {}
	for i in state.get_contact_count():
		var member := member_for_shape(state.get_contact_local_shape(i))
		if not is_instance_valid(member):
			continue
		var point := state.get_contact_collider_position(i)
		var normal := state.get_contact_local_normal(i)
		var velocity := _incoming + _spin.cross(point - center) - state.get_contact_collider_velocity_at_position(i)
		var speed := -velocity.dot(normal)
		if speed <= 0.75:
			continue
		if speed >= 3.5 and not member.contact_heard:
			_pool.observe_contact(member, point, normal, speed)
		# The solver has already applied this collision's impulse. A normal
		# impact can part connections if its delivered energy can damage the
		# contacted material. Support and sliding contacts have no such work.
		# Godot Physics reports a new contact before it has cached its
		# impulse. Recover the normal impulse from the solver's change in
		# point velocity using the body's effective mass along that normal.
		var arm := point - center
		var change := state.linear_velocity - _incoming + (state.angular_velocity - _spin).cross(arm)
		var inverse_mass := 1.0 / mass + normal.dot(
			(state.inverse_inertia_tensor * arm.cross(normal)).cross(arm))
		var impulse := maxf(absf(state.get_contact_impulse(i).dot(normal)), maxf(0.0, change.dot(normal)) / inverse_mass)
		var delivered_mass := minf(member.mass, impulse / speed) * 0.25
		var energy := delivered_mass * speed * speed
		var collider := state.get_contact_collider_object(i)
		if (not landing or not landing.handles(collider)) and energy > float(broken.get(member, 0.0)) \
				and _pool.can_break_connection(member, delivered_mass, speed, _bed_area):
			broken[member] = energy
		if speed >= 6.0:
			_pool.queue_collision(member, collider, state.get_contact_collider_shape(i), point, normal, speed)
		if collider is StaticBody3D:
			var target: Node = _pool.contact_target(member, collider, speed)
			if target and (not contacts.has(member) or contacts[member].speed < speed \
					or (contacts[member].speed == speed and _pool.prefer_contact(target, point,
						contacts[member].target, contacts[member].point))):
				contacts[member] = {"target": target, "point": point, "inward": -normal, "speed": speed}
	for member: Body in contacts:
		var contact: Dictionary = contacts[member]
		if _pool.queue_contact(member, contact.target, contact.point, contact.inward, contact.speed) and not _pool.control_contacts:
			member.spent = true
	_incoming = state.linear_velocity
	_spin = state.angular_velocity
	for member in broken:
		_pool.queue_assembly_break(self, member)
