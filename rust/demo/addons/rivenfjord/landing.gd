extends RefCounted
## Opt-in observer for a straight chain of equal rectangular members.
## Attach to a live assembly before a drop. Only the two named stationary
## bearings use this rule. Other contacts retain the ordinary response.
var events := []
var _beds := []
var _axis := Vector3.ZERO
var _size := Vector3.ZERO
var _material := 0
var _seams := PackedVector2Array()
var _enabled := false
var _touching := false
var _clear_ticks := 0


func attach(host, beds: Array, size: Vector3, material: int, strengths: PackedFloat32Array,
		enabled := true) -> bool:
	if not _beds.is_empty() or not is_instance_valid(host) or host.landing or host.freeze \
			or beds.size() != 2 or not beds[0] is StaticBody3D or not beds[1] is StaticBody3D \
			or beds[0] == beds[1] or material not in [2,3] or not size.is_finite() \
			or size.x <= 0 or size.y <= 0 or size.z <= 0:
		return false
	var count: int = host.members.size()
	if count < 2 or count > 64 or host.joints.size() != count or strengths.size() != count-1:
		return false
	var seams := PackedVector2Array()
	var step := size.x / count
	var axis: Vector3 = host.members[0].transform.basis.x
	for i in count:
		var part = host.members[i]
		var at: Vector3 = part.transform * part.center_of_mass
		var expected := axis * (step * (i + .5) - size.x * .5)
		var pitch: float = part.volume.actual_pitch()
		var occupied: float = part.volume.solid_count() * pitch * pitch * pitch
		if not part.volume.matches_source() or not is_equal_approx(occupied, step * size.y * size.z) \
				or part.pool.substrates.get(part.source_id, part.paint) != material \
				or not part.transform.basis.is_equal_approx(host.members[0].transform.basis) \
				or not at.is_equal_approx(expected) or not is_equal_approx(part.mass * count, host.mass) \
				or host.joints[i] != PackedInt32Array([i+1] if i < count-1 else []):
			return false
		if i < count-1:
			if not (strengths[i] > 0 and strengths[i] <= 1):
				return false
			seams.append(Vector2(step * (i+1) - size.x * .5, strengths[i]))
	_beds = beds.duplicate()
	_axis = axis
	_size = size
	_material = material
	_seams = seams
	_enabled = enabled
	host.landing = self
	return true


func handles(collider: Object) -> bool:
	return _enabled and collider in _beds


func sample(state: PhysicsDirectBodyState3D, incoming: Vector3, spin: Vector3, mass: float) -> int:
	# Several manifold points on one post cannot impersonate two posts.
	var bounds := [Vector2(INF, -INF), Vector2(INF, -INF)]
	var points := [0, 0]
	var impulse := 0.
	var axis := state.transform.basis * _axis
	for i in state.get_contact_count():
		var bed := _beds.find(state.get_contact_collider_object(i))
		var normal := state.get_contact_local_normal(i)
		if bed < 0 or normal.y < .95:
			continue
		var x := axis.dot(state.get_contact_collider_position(i) - state.transform.origin)
		bounds[bed].x = minf(bounds[bed].x, x)
		bounds[bed].y = maxf(bounds[bed].y, x)
		points[bed] += 1
		impulse += absf(state.get_contact_impulse(i).dot(normal))
	if not points[0] and not points[1]:
		_clear_ticks += 1
		if _clear_ticks >= 2:
			_touching = false
		return -1
	_clear_ticks = 0
	if _touching or not points[0] or not points[1]:
		return -1
	# Speculative contacts may arrive one step before deceleration.
	# Restrict the translational work estimate to near-level landings.
	var before := -incoming.y
	var after := -state.linear_velocity.y
	if before <= .5 or after >= before or absf(axis.y) > .05 or spin.length() * _size.x > before * .2:
		return -1
	var a: float = (bounds[0].x + bounds[0].y) * .5
	var b: float = (bounds[1].x + bounds[1].y) * .5
	var bed_x := Vector2(minf(a,b), maxf(a,b))
	var result := RivenVolume.landing_joints(_material, _size, mass, bed_x, Vector2(before, after), _seams)
	if result.is_empty():
		return -1
	_touching = true
	if events.size() < 32:
		events.append({"tick":Engine.get_physics_frames(), "points":points, "mass":mass,
			"beds":[bed_x.x,bed_x.y], "before":before, "after":after, "impulse_ns":impulse,
			"work_j":result.work_j, "reactions_n":Array(result.reactions_n),
			"moments_nm":Array(result.moments_nm), "capacities_nm":Array(result.capacities_nm),
			"peak":result.peak, "failed":result.failed})
	return result.failed if _enabled else -1
