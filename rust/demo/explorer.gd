extends CharacterBody3D

const EYE := .68
const LIMIT := 8100.0
const SENSITIVITY := .0022
## The camera behind the walker: how far, and beside which shoulder.
const REACH := 3.3
const SHOULDER := Vector3(.46, .22, 0)
const LENS := .2

var camera := Camera3D.new()
var flying := true
var third_person := false
var figure := preload("res://wanderer.gd").new()
var _arm := 0.0
var _before := Vector3.ZERO
var _heading := 0.0
var step_distance := 0.0
var swimming := false


func _ready() -> void:
	collision_layer = 0
	collision_mask = 15
	floor_snap_length = .42
	floor_max_angle = deg_to_rad(49)
	floor_stop_on_slope = true
	var shape := CapsuleShape3D.new()
	shape.height = 1.8
	shape.radius = .34
	var capsule := CollisionShape3D.new()
	capsule.shape = shape
	add_child(capsule)
	camera.fov = 66
	camera.near = .065
	camera.far = 600
	camera.position.y = EYE
	add_child(camera)
	camera.make_current()
	figure.visible = false
	add_child(figure)


func place(eye: Vector3, focus: Vector3) -> void:
	position = eye - Vector3.UP * EYE
	var forward := (focus - eye).normalized()
	rotation.y = atan2(-forward.x, -forward.z)
	camera.rotation.x = asin(clampf(forward.y, -.999, .999))
	velocity = Vector3.ZERO
	flying = true
	swimming = false
	_before = position
	_heading = rotation.y


func look(motion: Vector2) -> void:
	rotation.y -= motion.x * SENSITIVITY
	camera.rotation.x = clampf(camera.rotation.x - motion.y * SENSITIVITY, -1.54, 1.54)


func axis(plus: Key, minus: Key) -> float:
	return float(Input.is_physical_key_pressed(plus)) - float(Input.is_physical_key_pressed(minus))


func move_flight(delta: float) -> void:
	var direction := camera.global_basis * Vector3(axis(KEY_D,KEY_A), 0, axis(KEY_S,KEY_W))
	direction.y += axis(KEY_E,KEY_Q) + axis(KEY_SPACE,KEY_CTRL)
	var speed := 32.0 if Input.is_key_pressed(KEY_SHIFT) else 10.0
	position += direction.limit_length() * speed * delta
	confine()


func walk(delta: float, jumping: bool) -> bool:
	_before = position
	var direction := basis * Vector3(axis(KEY_D,KEY_A), 0, axis(KEY_S,KEY_W)).limit_length()
	swimming = position.y < -.35
	var speed := 7.8 if Input.is_key_pressed(KEY_SHIFT) else 4.7
	if swimming:
		speed *= .64
		velocity.y = lerpf(velocity.y, clampf(-.37-position.y,0.0,1.0)*4.0, minf(delta*8,1))
	else:
		velocity.y = maxf(velocity.y-21.0*delta,-36.0)
	if jumping and (is_on_floor() or swimming):
		velocity.y = 7.7
	velocity.x = direction.x * speed
	velocity.z = direction.z * speed
	move_and_slide()
	confine()
	if is_on_floor():
		step_distance += get_position_delta().length()
		if step_distance > 1.8:
			step_distance = 0.0
			return true
	return false


## Place the camera, and the figure it follows, between two physics ticks.
func present(delta: float) -> void:
	var glide := Vector3.ZERO
	if not flying:
		glide = basis.inverse() * (_before.lerp(position, Engine.get_physics_interpolation_fraction()) - position)
	var head := glide + Vector3.UP * EYE
	if flying or not third_person:
		figure.visible = false
		camera.position = head
		_arm = 0.0
		return
	var shoulder := head + SHOULDER * _clear(head, SHOULDER)
	var back := camera.basis.z * REACH
	var room := REACH * _clear(shoulder, back)
	# Come in at once when something is in the way, and go back slowly.
	_arm = minf(room, lerpf(_arm, REACH, 1.0 - exp(-5.0 * delta)))
	camera.position = shoulder + camera.basis.z * _arm
	figure.visible = _arm > .75
	figure.position = glide - Vector3.UP * .9
	var pace := Vector2(velocity.x, velocity.z)
	if pace.length() > .3:
		_heading = lerp_angle(_heading, atan2(-pace.x, -pace.y), 1.0 - exp(-12.0 * delta))
	figure.global_rotation = Vector3(0, _heading, 0)
	figure.animate(delta, pace.length(), is_on_floor() or swimming, velocity.y)


## The share of `motion` a small ball at `from` can go. Both are in the frame
## of the walker.
func _clear(from: Vector3, motion: Vector3) -> float:
	var ball := SphereShape3D.new()
	ball.radius = LENS
	var query := PhysicsShapeQueryParameters3D.new()
	query.shape = ball
	query.transform = Transform3D(Basis.IDENTITY, global_transform * from)
	query.motion = global_basis * motion
	query.collision_mask = collision_mask
	return get_world_3d().direct_space_state.cast_motion(query)[0]


## Where a look starts: beside the walker, never at what stands behind them.
func sight() -> Vector3:
	return camera.global_position - camera.global_basis.z * _arm


func confine() -> void:
	position = position.clamp(Vector3(-LIMIT,-165,-LIMIT),Vector3(LIMIT,190,LIMIT))


func cast(origin: Vector3, direction: Vector3, distance := 26.0, mask := 11) -> Dictionary:
	var query := PhysicsRayQueryParameters3D.create(origin, origin + direction.normalized() * distance, mask)
	return get_world_3d().direct_space_state.intersect_ray(query)


func aim() -> Dictionary:
	return cast(sight(), -camera.global_basis.z, 26.0, 15)
