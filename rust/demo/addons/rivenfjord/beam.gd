extends RefCounted
## A horizontal rectangular member fixed at local -X. The host supplies
## live prop positions and vertical loads, all in the actor's model frame.
const Actor = preload("fracture.gd")
var result := {}
var strain := 0.0
var _field
var _revision := -1
var _material := 0
var _props := PackedFloat32Array()
var _loads := PackedVector2Array()
var _released := false


func assess(actor: Actor, props: PackedFloat32Array, loads: PackedVector2Array) -> bool:
	if _released or actor.is_busy() or not actor.volume:
		return false
	var revision: int = actor.volume.revision()
	if actor.volume == _field and revision == _revision and actor.substrate() == _material \
			and props == _props and loads == _loads:
		return not result.is_empty()
	result = actor.volume.beam_stress(actor.substrate(), props, loads)
	_field = actor.volume
	_revision = revision
	_material = actor.substrate()
	_props = props.duplicate()
	_loads = loads.duplicate()
	strain = 0.
	return not result.is_empty()


## Call at a physics boundary. A change to the beam or its bearings starts
## a new assessment. Keep the beam intact if the pool cannot take the cut.
func advance(actor: Actor, props: PackedFloat32Array, loads: PackedVector2Array, delta: float) -> bool:
	if not is_finite(delta) or delta <= 0. or actor.support_faces != 1 or not actor.anchors.is_empty() \
			or actor.ground or actor.source_mesh.scale != Vector3.ONE or not actor.global_basis.y.is_equal_approx(Vector3.UP) \
			or not assess(actor, props, loads):
		return false
	var ratio: float = result.ratios[result.peak]
	if ratio <= 1.:
		return false
	strain += delta / clampf(.65 / sqrt(ratio - 1.), .18, 1.2)
	if strain < 1. or not actor.debris_pool or actor.debris_pool.available_count() < 3 + actor.max_fragments:
		return false
	var box := actor.source_mesh.get_aabb()
	var x: float = result.first_x + result.pitch * result.peak
	var point := Vector3(x, box.get_center().y, box.position.z)
	var end := Vector3(x, point.y, box.end.z)
	# The existing impact handoff owns all removed samples and resolves
	# unsupported islands. Zero momentum leaves the launch to gravity.
	_released = actor.impact(actor.to_global(point), actor.to_global(end), box.size.y * .72, 3, Vector3.ZERO)
	return _released
