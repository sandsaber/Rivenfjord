extends Node
## Record the packaged Jolt demo at 1280 × 720 with --fixed-fps 60.
## The headless path checks contacts and structural motion without saving PNGs.
const World = preload("res://world.tscn")
const Assembly = preload("res://addons/rivenfjord/debris_assembly.gd")
const Effects = preload("res://addons/rivenfjord/fracture_effects.gd")
const FRAMES := 516
# First frame, screen entry, aim, rock radius and flight time. Only the
# initial pose and velocity are specified. The contact chooses the actor.
const SHOTS := {
	40: [Vector2(-0.15, 0.73), Vector3(-51.75, 31.1, -65.8), 0.78, 1.05],
	112: [Vector2(-0.16, 0.27), Vector3(-44.1, 26.95, -66), 1.55, 1.13],
	174: [Vector2(0.52, -0.22), Vector3(-60.2, 21.3, -66), 1.78, 1.17],
	234: [Vector2(1.15, 0.38), Vector3(-68.55, 28.6, -66), 1.66, 1.05],
	302: [Vector2(-0.16, 0.25), Vector3(-68, 41.55, -66), 2.0, 1.1],
}

class Rock extends RigidBody3D:
	var hit: Callable
	var inspect_contacts: Callable
	var radius: float
	var spent := false
	var incoming := Vector3.ZERO

	func _integrate_forces(state: PhysicsDirectBodyState3D) -> void:
		if state.get_contact_count() == 0:
			incoming = state.linear_velocity
			return
		if spent:
			return
		spent = true
		if inspect_contacts.is_valid():
			inspect_contacts.call(self, state)
		var point := state.get_contact_collider_position(0)
		var inward := state.transform.origin.direction_to(point)
		# This contact can part the assembly before the deferred callback.
		# Follow the struck member across the change of physical owner.
		var target := state.get_contact_collider_object(0)
		if target is Assembly:
			target = target.member_for_shape(state.get_contact_collider_shape(0))
		hit.call_deferred(self, target, point, inward)

var world
var observer
var omit_last := false
var impacts := 0
var commands := 0
var loose_hits := 0
var follow
var contact_center := Vector3.ZERO
var failed := false
var preview := false
var frame := 0
var folder := "user://rockfall"
var struck := {}
var remaining := {}
var cascade := false
var birth := {}
var max_travel := 0.0
var accounted := 0
var transferred := 0
var impact_pieces := 0


func _ready() -> void:
	cascade = "--cascade" in OS.get_cmdline_user_args()
	preview = DisplayServer.get_name() == "headless"
	_run.call_deferred()


func _stone(radius: float) -> ArrayMesh:
	var sphere := SphereMesh.new()
	sphere.radial_segments = 11
	sphere.rings = 5
	var tool := SurfaceTool.new()
	tool.begin(Mesh.PRIMITIVE_TRIANGLES)
	tool.set_smooth_group(-1)
	var points := sphere.get_faces()
	for i in range(0, points.size(), 3):
		var tint := 0.87 + 0.13 * sin(i * 19.721)
		for j in 3:
			var dir := points[i + j].normalized()
			var r := 0.98 + 0.18 * sin(dir.x * 5.1 + dir.y * 3.2) * cos(dir.z * 6.7)
			tool.set_color(Color(0.39 * tint, 0.32 * tint, 0.27 * tint))
			tool.add_vertex(dir * Vector3(1.07, 0.9, 0.97) * (r * radius))
	tool.generate_normals()
	var material := StandardMaterial3D.new()
	material.vertex_color_use_as_albedo = true
	material.roughness = 0.96
	tool.set_material(material)
	return tool.commit()


func _launch(entry: Array) -> void:
	var camera: Camera3D = world.explorer.camera
	var edge: Vector2 = entry[0] * 2.0 - Vector2.ONE
	var height := 17.0 * tan(deg_to_rad(camera.fov) * 0.5)
	var start := camera.to_global(Vector3(edge.x * height * 16.0 / 9.0, -edge.y * height, -17.0))
	var target: Vector3 = entry[1]
	var radius: float = entry[2]
	var flight: float = entry[3]
	var rock := Rock.new()
	rock.radius = radius
	rock.hit = _impact
	if observer:
		rock.inspect_contacts = observer.contacts.bind(frame)
	rock.mass = 2200.0 * 4.0 / 3.0 * PI * radius * radius * radius
	rock.physics_material_override = PhysicsMaterial.new()
	rock.physics_material_override.bounce = 0.14
	rock.max_contacts_reported = 8
	rock.continuous_cd = true
	rock.collision_layer = 16
	rock.collision_mask = 9
	rock.linear_damp_mode = RigidBody3D.DAMP_MODE_REPLACE
	rock.linear_damp = 0.0
	var collider := CollisionShape3D.new()
	var shape := SphereShape3D.new()
	shape.radius = radius
	collider.shape = shape
	rock.add_child(collider)
	var stone := MeshInstance3D.new()
	stone.mesh = _stone(radius)
	rock.add_child(stone)
	rock.position = start
	var gravity: float = ProjectSettings.get_setting("physics/3d/default_gravity")
	rock.linear_velocity = (target - start) / flight + Vector3.UP * gravity * flight * 0.5
	rock.angular_velocity = Vector3(1.3, -1.6, 2.4)
	world.add_child(rock)


func _impact(rock: Rock, other: Object, point: Vector3, inward: Vector3) -> void:
	impacts += 1
	# Once the roof is loose, collision response comes entirely from Jolt.
	if world.fortress.debris.owns(other):
		loose_hits += 1
		follow = other
		contact_center = other.to_global(other.center_of_mass)
		print("RECONTACT ", frame, " ", world.fortress.debris.source_ids(other), " at ", point)
		Effects.burst(world, point, other.paint if "paint" in other else 1, rock.radius, 24, true)
		return
	var actor = world.fortress.owner_of(other)
	if not actor:
		print("IMPACT ", frame, " outside the fortress at ", point)
		return
	var id: String = actor.source_mesh.name
	struck[id] = true
	# The contact selects the actual model and the direction through it.
	# Keep the stone in the world so the rebound is also simulated by Jolt.
	var large := rock.radius > 1.0
	var radius := rock.radius * (2.43 if large else 2.15)
	var pieces := 11 if large else 6
	var ok: bool
	if cascade:
		ok = actor.collide(point, inward, rock.mass, rock.incoming.dot(inward), radius, pieces)
	else:
		var end := point + inward * radius * 1.65
		var momentum := (rock.incoming - rock.linear_velocity) * rock.mass
		ok = actor.impact(point, end, radius, pieces, momentum)
	print("IMPACT ", frame, " ", id, " ", point, " dir=", inward, " ", ok)
	if ok:
		commands += 1
		Effects.burst(world, point, 1, radius, 42, true)
		_scatter(point, -inward, rock.radius)
		Effects.burst(world, point, 1, radius, 26, false)


func _scatter(point: Vector3, normal: Vector3, radius: float) -> void:
	var chips := CPUParticles3D.new()
	chips.emitting = false
	chips.one_shot = true
	chips.explosiveness = 0.97
	chips.amount = 36
	chips.lifetime = 1.2
	chips.direction = normal + Vector3.UP * 0.4
	chips.spread = 85.0
	chips.initial_velocity_min = 2.0
	chips.initial_velocity_max = 10.0
	chips.angular_velocity_max = 360.0
	chips.angular_velocity_min = -360.0
	chips.gravity = Vector3.DOWN * 9.8
	chips.scale_amount_min = 0.045
	chips.scale_amount_max = 0.26
	chips.mesh = _stone(radius)
	chips.position = point + normal * radius * 0.6
	chips.finished.connect(chips.queue_free)
	world.add_child(chips)
	chips.emitting = true


func _separated(parts: Array, actor, source: MeshInstance3D) -> void:
	var id := String(source.name)
	var before: int = remaining.get(id, actor.initial_solid_count)
	var detached := 0
	var visible := 0
	for part in parts:
		detached += part.solid_count()
	for body in world.fortress.debris.members():
		if world.fortress.debris.owns(body) and body.volume in parts:
			visible += 1
	var lost: int = before - actor.solid_count() - detached
	remaining[id] = actor.solid_count()
	if observer:
		observer.release(frame, id, detached, visible, lost)
	var direct := struck.erase(id)
	print("TRANSFER " if direct else "RELEASE ", frame, " ", id, " original ", before,
		" retained ", actor.solid_count(), " transferred ", detached, " bodies ", visible, " lost ", lost)
	if lost != 0 or visible != parts.size():
		failed = true
	if direct:
		var data: Dictionary = actor.stats()
		if observer:
			observer.direct(frame, id, data, actor.solid_count())
		if data.impact_pieces < 2:
			failed = true
		accounted += 1
		transferred += detached
		impact_pieces += data.impact_pieces


func _chain(source: String, target: String, generation: int) -> void:
	print("CHAIN ", frame, " ", source, " -> ", target, " generation ", generation)
	if generation < 1 or generation > world.fortress.debris.chain_depth:
		failed = true


func _run() -> void:
	# Only the isolated diagnostic project installs the observer.
	if "--rockfall-audit" in OS.get_cmdline_user_args():
		observer = load("res://tools/rockfall_audit.gd").new()
		if not await observer.configure(get_tree()):
			get_tree().quit(2)
			return
		omit_last = observer.control
	world = World.instantiate()
	# Keep the original five-contact comparison reproducible. Allow more
	# bodies in the cascade recording so no earlier pieces need eviction.
	world.fortress.cascading = cascade
	if cascade:
		world.fortress.debris.max_bodies = 128
		world.fortress.debris.secondary_hit.connect(_chain)
	world.set_meta("test_controls", true)
	world.args = observer.args if observer else PackedStringArray()
	if not observer:
		for option in ["--split-debris", "--control-contacts", "--filter-chips", "--surface-chips"]:
			if option in OS.get_cmdline_user_args():
				world.args.append(option)
	add_child(world)
	world.demo_mode = "capture"
	# The larger movie pool is independent of the playable save budget.
	world.fortress.changed.disconnect(world._mark_dirty)
	# PNG capture has no soundtrack. Stop the ambient loops while the mixer
	# still has time to release them, even in an accelerated headless check.
	world.audio.set_muted(true)
	while not world.playing:
		await get_tree().process_frame
		if preview:
			OS.delay_msec(3)
	world.hud.hud_hidden = true
	world.hud.visible = false
	world.explorer.camera.fov = 45
	world.explorer.place(Vector3(-44, 36, -118), Vector3(-58.25, 31.95, -58))
	for i in 80:
		await get_tree().process_frame
		if preview:
			OS.delay_msec(2)
	var initial: Dictionary = world.fortress.stats()
	if world.archive.serial != 0 or initial.edited != 0 or initial.active_bodies != 0:
		push_error("Rockfall needs an intact district and an empty debris pool")
		world.stop(1)
		return
	for source in world.fortress.citadel.get_children():
		var actor = world.fortress.actor(source.name)
		if actor:
			actor.fragments_ready.connect(_separated.bind(actor, source))
	if not preview and not observer:
		if DirAccess.make_dir_recursive_absolute(folder) != OK:
			push_error("Cannot create the capture directory")
			world.stop(1)
			return
	var first := Engine.get_physics_frames()
	if observer:
		observer.begin(world.fortress, first)
	print("ROCKFALL BEGIN ", world.get_world_3d().direct_space_state.get_class())
	for i in FRAMES:
		frame = i
		if i in SHOTS and not (omit_last and i == 302):
			_launch(SHOTS[i])
		if commands == 0 and world.fortress.stats().collapsed != 0:
			failed = true
		if observer:
			observer.sample(world, i)
		if not preview:
			await RenderingServer.frame_post_draw
			if observer:
				observer.capture(i, get_viewport())
			elif get_viewport().get_texture().get_image().save_png(folder + "/rock-%04d.png" % i) != OK:
				failed = true
		else:
			OS.delay_msec(3)
		if Engine.get_physics_frames() != first + i:
			failed = true
		for body in world.fortress.debris.members():
			if body.visible and body.volume:
				var pos: Vector3 = body.to_global(body.center_of_mass)
				if not birth.has(body.volume):
					birth[body.volume] = pos
				max_travel = maxf(max_travel, pos.distance_to(birth[body.volume]))
		if i % 60 == 0:
			print("MOVIE ", i, " bodies ", world.fortress.debris.active_count())
		await get_tree().process_frame
	var end_tick := Engine.get_physics_frames() - first
	print("CAPTURE END ", world.fortress.debris.stats())
	# The last simulated contact may have just started a worker. Finish
	# pending edits before shutdown without adding frames to the recording.
	for i in 240:
		if not world.fortress.is_busy():
			break
		frame = FRAMES + i
		await get_tree().process_frame
		if preview:
			OS.delay_msec(3)
	var stats: Dictionary = world.fortress.stats()
	var travel := 0.0
	if is_instance_valid(follow):
		travel = contact_center.distance_to(follow.to_global(follow.center_of_mass))
	print("ROCKFALL END ", impacts, " / ", SHOTS.size(), " ", stats)
	print("ROCKFALL TOTAL ", accounted, " fractures, ", transferred, " solids, ", impact_pieces,
		" struck pieces, ", loose_hits, " moving contacts, follow-through ", travel, " m")
	var invalid: bool = failed or stats.failed != 0 or impacts != SHOTS.size() - int(omit_last) or impacts != commands + loose_hits \
			or accounted != commands or loose_hits != int(not omit_last) \
			or stats.debris.evictions != 0 or stats.active_bodies != stats.collapsed \
			or stats.collapsed <= impact_pieces or (cascade and stats.debris.secondary_hits == 0) \
			or max_travel < 1.0 or world.fortress.is_busy()
	if observer:
		observer.finish(world, end_tick, Engine.get_physics_frames() - first, travel, invalid, max_travel)
	if invalid or (not omit_last and travel < 1.0):
		push_error("Rockfall did not finish")
		world.stop(1)
		return
	print("CONTROL PASS " if omit_last else "ROCKFALL PASS ", FRAMES, " frames, maximum fragment travel ", max_travel, " m")
	world.stop(0)
