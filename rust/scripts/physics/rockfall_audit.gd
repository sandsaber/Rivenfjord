extends RefCounted
## Installed only in a temporary project by rockfall.py. The host chooses
## a worker count, a shot pattern and whether to collect viewport JPEGs.
const PORT := 42910
var args := PackedStringArray()
var control := false
var _delay := 0
var _offsets := []
var _film := false
var _split := false
var _direct := []
var _hosts := []
var _socket := StreamPeerTCP.new()
var _tick := -1
var _district
var _identity_changed := false
var _previous := {}
var _spire
var _events := []
var _hits := []
var _poses := []
var _passive := []
var _probe := {}


func configure(tree: SceneTree) -> bool:
	if _socket.connect_to_host("127.0.0.1", PORT) != OK:
		return false
	var deadline := Time.get_ticks_msec() + 10000
	while _socket.get_status() != StreamPeerTCP.STATUS_CONNECTED or _socket.get_available_bytes() < 4:
		_socket.poll()
		if Time.get_ticks_msec() >= deadline or _socket.get_status() == StreamPeerTCP.STATUS_ERROR:
			push_error("Audit configuration timeout, socket status %d" % _socket.get_status())
			return false
		OS.delay_msec(1)
	var workers := _socket.get_u8()
	if workers not in [1, 4]:
		return false
	control = _socket.get_u8() == 1
	var flags := _socket.get_u8()
	_film = (flags & 1) != 0
	_split = (flags & 2) != 0
	_delay = _socket.get_u8()
	if _delay == 255:
		_delay = 0
		for i in 4:
			var ticks := _socket.get_u8()
			if ticks < 1 or ticks > 60:
				return false
			_offsets.append(ticks)
	args = PackedStringArray(["--profile=low", "--threads=%d" % workers])
	if _split:
		args.append("--split-debris")
	if flags & 4:
		args.append("--control-contacts")
	if flags & 8:
		args.append("--filter-chips")
	print("AUDIT ", workers, " workers, control=",control," film=",_film)
	await _passive_pair(tree)
	var filtered := (flags & 8) != 0
	_probe = await preload("res://tools/chip_probe.gd").run(tree, filtered)
	print("CHIP PAIRS ", _probe)
	return not _probe.is_empty() and _probe.hull and _probe.clean and _probe.picked == 6 \
		and _probe.crossed == [filtered, false, false] and _probe.exceptions == int(filtered)


func begin(district, first: int) -> void:
	district.publication_clock = district.PublicationClock.new(_delay, first)
	district.debris.contact_log = district.debris.ContactLog.new()
	district.debris.contact_log.origin = first


func _kinetic(body: RigidBody3D, velocity: Vector3, spin: Vector3) -> Vector2:
	var omega := body.global_basis.orthonormalized().transposed() * spin
	return Vector2(0.5 * body.mass * velocity.length_squared(), 0.5 * omega.dot(omega * body.inertia))


# An isolated pair can exchange energy. Neither receives work from outside.
# Keep the spin term nonzero and the translational collision off the floor.
func _passive_pair(tree: SceneTree) -> void:
	var pair: Array[RigidBody3D] = []
	for side in [-1, 1]:
		var ball := RigidBody3D.new()
		ball.mass = 2.0 if side < 0 else 1.0
		ball.gravity_scale = 0.0
		ball.linear_damp_mode = RigidBody3D.DAMP_MODE_REPLACE
		ball.angular_damp_mode = RigidBody3D.DAMP_MODE_REPLACE
		ball.linear_damp = 0.0
		ball.angular_damp = 0.0
		ball.position = Vector3.RIGHT * side * 1.5
		ball.linear_velocity = Vector3.LEFT * side * 3.0
		ball.angular_velocity = Vector3.UP * side * 2.0
		ball.inertia = Vector3.ONE * (0.4 * ball.mass * 0.5 * 0.5)
		ball.physics_material_override = PhysicsMaterial.new()
		ball.physics_material_override.friction = 0.0
		ball.physics_material_override.bounce = 0.25
		var collider := CollisionShape3D.new()
		collider.shape = SphereShape3D.new()
		ball.add_child(collider)
		tree.root.add_child(ball)
		pair.append(ball)
	for step in 60:
		await tree.physics_frame
		var energy := Vector2.ZERO
		for ball in pair:
			energy += _kinetic(ball, ball.linear_velocity, ball.angular_velocity)
		_passive.append([energy.x, energy.y, pair[0].linear_velocity.x, pair[1].linear_velocity.x])
	for ball in pair:
		ball.queue_free()
	await tree.process_frame


func release(frame: int, source: String, samples: int, bodies: int, lost: int) -> void:
	_events.append([frame, source, samples, bodies, lost])


func _xyz(v: Vector3) -> Array:
	return [v.x, v.y, v.z]


# Preserve the original gameplay choice of point zero. Compare every
# reported point against it using the last sampled motion of its host.
func contacts(rock: RigidBody3D, state: PhysicsDirectBodyState3D, launch: int) -> void:
	var points := []
	for i in state.get_contact_count():
		var other := state.get_contact_collider_object(i)
		var point := state.get_contact_collider_position(i)
		var normal := state.get_contact_local_normal(i)
		var impulse := absf(state.get_contact_impulse(i).dot(normal))
		var velocity := Vector3.ZERO
		var known := other is StaticBody3D
		var actor = _district.owner_of(other)
		var label := String(actor.debris_source_id) if actor else "unknown"
		var member = _district.debris.member_at_contact({"collider":other, "shape":state.get_contact_collider_shape(i)})
		var source := String(member.source_id) if member else label
		var prior: Dictionary = _previous.get(state.get_contact_collider_id(i), {})
		if not prior.is_empty():
			label = prior.source
			velocity = prior.velocity + prior.spin.cross(point - prior.center)
			known = true
		# The sphere's spin has no normal component at its surface.
		points.append({"target":label, "member":source, "shape":state.get_contact_collider_shape(i),
			"point":_xyz(point), "normal":_xyz(normal), "normal_ns":impulse,
			"closing_mps":-(rock.incoming - velocity).dot(normal) if known else null})
	if _hits.size() < _offsets.size():
		_district.publication_clock.target_input(points[0].member, _offsets[_hits.size()])
	_hits.append({"launch":launch, "after_frame":_tick, "points":points,
		"incoming_mps":_xyz(rock.incoming), "mass_kg":rock.mass})


func direct(frame: int, id: String, data: Dictionary, retained: int) -> void:
	_direct.append({"frame":frame, "source":id, "pieces":data.impact_pieces,
		"samples":data.impact_samples, "retained":retained, "chips":data.visual_chips})


func sample(world, frame: int) -> void:
	_tick = frame
	_district = world.fortress
	_previous.clear()
	var pool = world.fortress.debris
	# A welded assembly has one solver body even with several editable members.
	var hosts := {}
	for body in pool.members():
		var host: RigidBody3D = pool.physical_body(body)
		var id := host.get_instance_id()
		hosts[id] = true
		if frame < 280:
			continue
		if not _previous.has(id):
			var names: Array = pool.source_ids(host)
			names.sort()
			_previous[id] = {"center":host.to_global(host.center_of_mass), "spin":host.angular_velocity,
				"velocity":host.linear_velocity, "source":"+".join(names)}
		if body.source_id != "RavenSpire":
			continue
		if _poses.is_empty():
			_spire = body
		if not is_instance_valid(_spire) or body != _spire:
			_identity_changed = true
			continue
		var v: Vector3 = pool.member_velocity(body)
		var w := host.angular_velocity
		var energy := _kinetic(body, v, w)
		_poses.append({"frame":frame, "source":_previous[id].source,
			"center":_xyz(body.to_global(body.center_of_mass)), "velocity":_xyz(v),
			"spin":_xyz(w), "mass_kg":body.mass, "linear_j":energy.x, "spin_j":energy.y})

	_hosts.append(hosts.size())


func _send(frame: int, bytes: PackedByteArray) -> void:
	_socket.put_32(frame)
	_socket.put_u32(bytes.size())
	if _socket.put_data(bytes) != OK:
		push_error("Rockfall transport interrupted")


func capture(frame: int, viewport: Viewport) -> void:
	if _film and frame % 2 == 0:
		_send(frame, viewport.get_texture().get_image().save_jpg_to_buffer(0.9))


func finish(world, end: int, drained: int, travel: float, invalid: bool, max_travel: float) -> void:
	var clock = world.fortress.publication_clock
	var pool = _district.debris
	var report := {"control_contacts":pool.control_contacts, "filter_chips":pool.filter_chips,
		"pair_probe":_probe, "contact_log":pool.contact_log.report(), "chip_pairs":pool.stats().chip_pairs,
		"split_debris":_district.split_debris, "direct":_direct, "hosts":_hosts,
		"secondary_hits":_district.debris.stats().secondary_hits, "delay":_delay, "offsets":_offsets, "publications":clock.history,
		"peak_catch_up_us":clock.peak_us, "timeouts":clock.timeouts, "max_travel":max_travel, "control":control, "workers":RivenVolume.worker_stats().threads,
		"revision":VoxelEngine.get_version_git_hash(), "platform":OS.get_name(),
		"godot":Engine.get_version_info().string, "solver":world.get_world_3d().direct_space_state.get_class(),
		"profile":world.profile, "end":end, "drain":drained-end, "invalid":invalid, "identity_changed":_identity_changed, "travel":travel,
		"gravity":ProjectSettings.get_setting("physics/3d/default_gravity"),
		"hits":_hits, "releases":_events, "poses":_poses, "passive":_passive}
	_send(-1, JSON.stringify(report).to_utf8_buffer())
