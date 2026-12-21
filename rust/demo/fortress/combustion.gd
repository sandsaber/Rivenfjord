extends Node3D
## One local fire per source. Only exposed, stationary members accept a spark.
## The two later pulses use the same material tests and publication as a brush.
const LIMIT := 8
const INTERVAL := 72
const Effects = preload("res://addons/rivenfjord/fracture_effects.gd")
var active := {}
var _visuals := {}


static func valid(records: Variant, objects: Dictionary) -> bool:
	if not records is Dictionary or records.size() > LIMIT:
		return false
	for id in records:
		if not id is String or not objects.has(id):
			return false
		var row = records[id]
		if not row is Array or row.size() != 6:
			return false
		for n in row:
			if typeof(n) not in [TYPE_INT, TYPE_FLOAT] or not is_finite(n) or absf(n) > 1024:
				return false
		if row[3] < .25 or row[3] > 1.6 or row[4] not in [1, 2, 1.0, 2.0] \
				or row[5] < 1 or row[5] > INTERVAL or row[5] != int(row[5]):
			return false
	return true


static func _point(row: Array) -> Vector3:
	return Vector3(row[0], row[1], row[2])


func ignite(actor, at: Vector3, radius: float) -> bool:
	var id: String = actor.debris_source_id
	if active.size() >= LIMIT or active.has(id) or actor.is_busy():
		return false
	var local: Vector3 = actor.to_local(at)
	radius = clampf(radius, .25, 1.6)
	if not actor.stroke(3, at, Vector3.ONE * radius):
		return false
	active[id] = [local.x, local.y, local.z, radius, 1, INTERVAL]
	_show_fire(id, at, radius)
	return true


func extinguish(actor, at: Vector3, radius: float) -> bool:
	var id: String = actor.debris_source_id
	if not active.has(id):
		return false
	var row: Array = active[id]
	var origin: Vector3 = actor.to_global(_point(row))
	if origin.distance_to(at) > radius + row[3]:
		return false
	if not actor.stroke(4, origin, Vector3.ONE * maxf(radius, row[3])):
		return false
	_end(id)
	if get_child_count() < LIMIT * 2:
		Effects.burst(self, origin, 4, minf(radius, 1.5), 14, true, Vector3.UP, .45)
	return true


func _end(id: String) -> void:
	active.erase(id)
	if _visuals.has(id):
		_visuals[id].queue_free()
		_visuals.erase(id)


func clear() -> void:
	active.clear()
	_visuals.clear()
	for node in get_children():
		node.queue_free()


func resume(district, records: Dictionary) -> void:
	active = records.duplicate(true)
	for id: String in active:
		var actor = district.actor(id)
		_show_fire(id, actor.to_global(_point(active[id])), active[id][3])


func advance(district) -> void:
	# A fresh stroke, a disconnected piece or an extinguished patch may
	# invalidate the old fuel. Never follow it into a different owner.
	for id: String in active.keys():
		var actor = district.actor(id)
		var row: Array = active[id]
		if actor and actor.is_busy():
			continue
		if not actor or actor.solid_count() <= 0:
			_end(id)
			district.changed.emit()
			continue
		row[5] -= 1
		if row[5] > 0:
			continue
		var point := _point(row)
		var at: Vector3 = actor.to_global(point)
		var radius: float = row[3]
		# The second pulse reaches a short distance up the same member.
		# Only samples that actually became char can burn away.
		if row[4] == 1:
			if actor.stroke(3, at + Vector3.UP * .12, Vector3.ONE * (radius + .12)):
				row[4] = 2
				row[5] = INTERVAL
			else:
				_end(id)
		else:
			if actor.stroke(5, at, Vector3.ONE * radius):
				Effects.burst(self, at, 7, radius, 14, false, Vector3.UP, .45)
			_end(id)
		district.changed.emit()
		return


func _show_fire(id: String, at: Vector3, radius: float) -> void:
	var fire := flames(radius)
	add_child(fire)
	fire.global_position = at
	_visuals[id] = fire


static func flames(radius: float) -> CPUParticles3D:
	var fire := CPUParticles3D.new()
	fire.amount = 48
	fire.lifetime = .68
	fire.direction = Vector3.UP
	fire.gravity = Vector3.UP * 1.9
	fire.spread = 18.0
	fire.emission_shape = CPUParticles3D.EMISSION_SHAPE_SPHERE
	fire.emission_sphere_radius = .55 * radius
	fire.initial_velocity_min = .7
	fire.initial_velocity_max = 1.8
	fire.scale_amount_min = .23 * radius
	fire.scale_amount_max = .65 * radius
	fire.color_ramp = Gradient.new()
	fire.color_ramp.offsets = PackedFloat32Array([0., .25, .6, 1.])
	fire.color_ramp.colors = PackedColorArray([Color(1.7, .85, .13, .8), Color(1.3, .26, .03, .92),
		Color(.86, .08, .01, .6), Color(.22, .17, .14, 0.)])
	var mesh := QuadMesh.new()
	mesh.size = Vector2(.42, 1.15)
	var mat := StandardMaterial3D.new()
	mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	mat.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	mat.blend_mode = BaseMaterial3D.BLEND_MODE_ADD
	mat.billboard_mode = BaseMaterial3D.BILLBOARD_PARTICLES
	mat.vertex_color_use_as_albedo = true
	var fade := GradientTexture2D.new()
	fade.fill = GradientTexture2D.FILL_RADIAL
	fade.fill_from = Vector2(.5, .5)
	fade.fill_to = Vector2(1., .5)
	fade.gradient = Gradient.new()
	fade.gradient.offsets = PackedFloat32Array([0., .46, 1.])
	fade.gradient.colors = PackedColorArray([Color.WHITE, Color(1, .84, .51, .58), Color(1, .49, .18, 0.)])
	mat.albedo_texture = fade
	mesh.material = mat
	fire.mesh = mesh
	fire.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	var light := OmniLight3D.new()
	light.light_color = Color("ff9226")
	light.light_energy = 2.1
	light.omni_range = radius * 2.5
	fire.add_child(light)
	return fire
