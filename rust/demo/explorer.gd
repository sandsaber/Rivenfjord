extends CharacterBody3D

const EYE := .68
const LIMIT := 8100.0
const SENSITIVITY := .0022

var camera := Camera3D.new()
var flying := true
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


func place(eye: Vector3, focus: Vector3) -> void:
	position = eye - Vector3.UP * EYE
	var forward := (focus - eye).normalized()
	rotation.y = atan2(-forward.x, -forward.z)
	camera.rotation.x = asin(clampf(forward.y, -.999, .999))
	velocity = Vector3.ZERO
	flying = true
	swimming = false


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


func confine() -> void:
	position = position.clamp(Vector3(-LIMIT,-165,-LIMIT),Vector3(LIMIT,190,LIMIT))


func cast(origin: Vector3, direction: Vector3, distance := 26.0, mask := 11) -> Dictionary:
	var query := PhysicsRayQueryParameters3D.create(origin, origin + direction.normalized() * distance, mask)
	return get_world_3d().direct_space_state.intersect_ray(query)


func aim() -> Dictionary:
	return cast(camera.global_position, -camera.global_basis.z, 26.0, 15)
