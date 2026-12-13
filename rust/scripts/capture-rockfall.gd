extends SceneTree
## Record the packaged Jolt demo at 1280 × 720 with --fixed-fps 60.
## The headless path checks contacts and structural motion without saving PNGs.
const World = preload("res://world.tscn")
const Effects = preload("res://addons/rivenfjord/fracture_effects.gd")
const FRAMES := 516
# First frame, screen entry, aim, rock radius and flight time. Only the
# initial pose and velocity are specified. The contact chooses the actor.
const SHOTS := {
	40: [Vector2(-0.15, 0.73), Vector3(-51.75, 31.1, -65.8), 0.78, 1.05],
	112: [Vector2(-0.16, 0.27), Vector3(-44, 25.8, -66), 1.55, 1.13],
	174: [Vector2(0.52, -0.22), Vector3(-59.8, 21.3, -66), 1.78, 1.17],
	234: [Vector2(1.15, 0.38), Vector3(-68, 28.6, -66), 1.66, 1.05],
}

class Rock extends RigidBody3D:
	var hit: Callable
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
		var point := state.get_contact_collider_position(0)
		var inward := state.transform.origin.direction_to(point)
		hit.call_deferred(self, state.get_contact_collider_object(0), point, inward)

var world
var impacts := 0
var commands := 0
var failed := false
var preview := false
var frame := 0
var folder := "user://rockfall"
var whole := {}
var struck := {}
var birth := {}
var max_travel := 0.0
var shocks := []


func _initialize() -> void:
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
	rock.mass = 2200.0 * 4.0 / 3.0 * PI * radius * radius * radius
	rock.max_contacts_reported = 8
	rock.continuous_cd = true
	rock.collision_layer = 0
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
	var actor = world.fortress.owner_of(other)
	if not actor:
		print("IMPACT ", frame, " outside the fortress at ", point)
		rock.queue_free()
		return
	var id: String = actor.source_mesh.name
	struck[id] = true
	# Use the actual contact and inward direction for the capsule brush.
	# Its width is a gameplay setting, not a structural strength model.
	var radius := rock.radius * (3.4 if rock.radius > 1.0 else 2.35)
	var ok: bool = actor.stroke(0, point, Vector3.ONE * radius, 2, point + inward * radius * 2.3)
	print("IMPACT ", frame, " ", id, " ", point, " dir=", inward, " ", ok)
	if ok:
		commands += 1
		shocks.append({"at": point, "radius": radius, "momentum": rock.incoming * rock.mass, "frame": frame})
		actor.changed.connect(_remove_trim.bind(actor.source_mesh), CONNECT_ONE_SHOT)
		Effects.burst(world, point, 1, radius, 42, true)
		_scatter(point, -inward, rock.radius)
		Effects.burst(world, point, 1, radius, 26, false)
	rock.queue_free()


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


func _remove_trim(source: MeshInstance3D) -> void:
	for child in source.get_children():
		if child is MeshInstance3D:
			child.visible = false


func _separated(parts: Array, actor, source: MeshInstance3D) -> void:
	if struck.has(String(source.name)) or parts.size() != 1 or actor.solid_count() != 0:
		return
	if parts[0].solid_count() != actor.initial_solid_count:
		return
	# Keep the entire undamaged source, including its trim and animated flags,
	# until the newly separated body has been installed by the debris pool.
	var visual := source.duplicate(0) as MeshInstance3D
	visual.layers = 1
	visual.visible = true
	world.add_child(visual)
	visual.global_transform = source.global_transform
	whole[parts[0]] = visual


func _handoff() -> void:
	for body in world.fortress.debris.get_children():
		if not body.volume:
			continue
		# The contact was against a static collider. Transfer the remaining
		# impulse only once to newly released, nearby pieces.
		if not body.has_meta("hit_checked"):
			body.set_meta("hit_checked", true)
			var center: Vector3 = body.to_global(body.center_of_mass)
			for shock: Dictionary in shocks:
				var at: Vector3 = shock.at
				var distance := center.distance_to(at)
				if frame - shock.frame > 60 or distance > shock.radius * 1.8:
					continue
				var left: Vector3 = shock.momentum
				var impulse := left.limit_length(minf(left.length() * 0.55, body.mass * 10.0))
				shock.momentum -= impulse
				body.apply_impulse(impulse, center - body.global_position + (at - center).limit_length(2.0))
		if not whole.has(body.volume):
			continue
		var visual: MeshInstance3D = whole[body.volume]
		whole.erase(body.volume)
		for tile in body.get_children():
			if tile is MeshInstance3D:
				tile.visible = false
		visual.reparent(body, false)
		visual.transform = Transform3D.IDENTITY


func _run() -> void:
	world = World.instantiate()
	world.set_meta("test_controls", true)
	world.args = PackedStringArray()
	root.add_child(world)
	world.demo_mode = "capture"
	# PNG capture has no soundtrack. Stop the ambient loops while the mixer
	# still has time to release them, even in an accelerated headless check.
	world.audio.set_muted(true)
	while not world.playing:
		await process_frame
		if preview:
			OS.delay_msec(3)
	world.hud.hud_hidden = true
	world.hud.visible = false
	world.explorer.camera.fov = 49
	world.explorer.place(Vector3(-44, 36, -118), Vector3(-62, 29, -58))
	for i in 80:
		await process_frame
		if preview:
			OS.delay_msec(2)
	for source in world.fortress.citadel.get_children():
		var actor = world.fortress.actor(source.name)
		if actor:
			actor.fragments_ready.connect(_separated.bind(actor, source))
	if not preview:
		if DirAccess.make_dir_recursive_absolute(folder) != OK:
			push_error("Cannot create the capture directory")
			world.stop(1)
			return
		RenderingServer.frame_pre_draw.connect(_handoff)
	var first := Engine.get_physics_frames()
	print("ROCKFALL BEGIN ", world.get_world_3d().direct_space_state.get_class())
	for i in FRAMES:
		frame = i
		if i in SHOTS:
			_launch(SHOTS[i])
		if commands == 0 and world.fortress.stats().collapsed != 0:
			failed = true
		if not preview:
			await RenderingServer.frame_post_draw
			var image := root.get_texture().get_image()
			if image.save_png(folder + "/rock-%04d.png" % i) != OK:
				failed = true
		else:
			_handoff()
			OS.delay_msec(3)
		if Engine.get_physics_frames() != first + i:
			failed = true
		for body in world.fortress.debris.get_children():
			if body.visible and body.volume:
				var pos: Vector3 = body.to_global(body.center_of_mass)
				if not birth.has(body.source_id):
					birth[body.source_id] = pos
				max_travel = maxf(max_travel, pos.distance_to(birth[body.source_id]))
		if i % 60 == 0:
			print("MOVIE ", i, " bodies ", world.fortress.debris.active_count())
		await process_frame
	var stats: Dictionary = world.fortress.stats()
	print("ROCKFALL END ", commands, " / ", impacts, " ", stats, " pending ", whole.size())
	if failed or stats.failed or commands != SHOTS.size() or impacts != commands or stats.collapsed < 4 \
			or max_travel < 1.0 or not whole.is_empty() or world.fortress.is_busy():
		push_error("Rockfall did not finish")
		world.stop(1)
		return
	print("ROCKFALL PASS ", FRAMES, " frames, maximum fragment travel ", max_travel, " m")
	world.stop(0)
