extends RigidBody3D
## The Jolt origin is the centre of mass. Model coordinates remain
## unchanged across cuts, including when a crop has a different origin.
var volume: RivenVolume
var frame: Dictionary
var model_to_body: Transform3D


func configure(field: RivenVolume, properties: Dictionary, pose: Transform3D, diagonal: bool) -> bool:
	volume = field
	frame = properties
	var axes: Basis = Basis.IDENTITY if diagonal else frame.axes
	var body_to_model := Transform3D(axes,frame.center)
	model_to_body = body_to_model.affine_inverse()
	transform = pose*body_to_model
	mass = frame.mass_kg
	center_of_mass_mode = CENTER_OF_MASS_MODE_CUSTOM
	center_of_mass = Vector3.ZERO
	var t: Basis = frame.tensor
	inertia = Vector3(t.x.x,t.y.y,t.z.z) if diagonal else frame.principal
	linear_damp_mode = DAMP_MODE_REPLACE
	angular_damp_mode = DAMP_MODE_REPLACE
	linear_damp = 0.
	angular_damp = 0.
	gravity_scale = .35
	collision_layer = 2
	collision_mask = 1
	var props := volume.cut_boxes(128,0.)
	if props.is_empty():
		return false
	for box: AABB in props.boxes:
		var col := CollisionShape3D.new()
		var shape := BoxShape3D.new()
		shape.size = box.size
		col.shape = shape
		col.transform = model_to_body*Transform3D(Basis.IDENTITY,box.get_center())
		add_child(col)
	return true


func model_pose() -> Transform3D:
	return transform*model_to_body


func world_tensor() -> Basis:
	var r := model_pose().basis
	return r*frame.tensor*r.transposed()


func relative_error() -> float:
	var actual := get_inverse_inertia_tensor()
	var expected := world_tensor().inverse()
	var diff := 0.
	var norm := 0.
	for i in 3:
		diff += (actual[i]-expected[i]).length_squared()
		norm += expected[i].length_squared()
	return sqrt(diff/norm)
