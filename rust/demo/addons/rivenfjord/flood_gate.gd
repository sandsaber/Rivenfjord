extends RefCounted
## Two open basins on a common floor. The owner advances the water once per
## physics step, against the last committed upright pane in the local XY plane.
var _areas := Vector2.ZERO
var _water := PackedInt64Array()
var _floor := 0.
var _rows := PackedVector3Array()
var _field: RivenVolume
var _revision := -1
var _height := 0.


func setup(areas: Vector2, floor_y: float, millilitres: PackedInt64Array) -> bool:
	if not is_finite(floor_y) or RivenVolume.water_transfer_ml([],areas,millilitres,1.).is_empty():
		return false
	_areas = areas
	_floor = floor_y
	_water = millilitres.duplicate()
	_field = null
	_rows.clear()
	return true


func volumes() -> PackedInt64Array:
	return _water.duplicate()


func levels() -> Vector2:
	return Vector2(_water[0],_water[1]) / 1e6 / _areas + Vector2.ONE*_floor


func openings() -> PackedVector3Array:
	return _rows.duplicate()


func advance(pane, seconds: float) -> int:
	if not is_instance_valid(pane) or pane.is_busy() or not pane.volume or not pane.volume.is_ready() \
			or not pane.global_basis.y.is_equal_approx(Vector3.UP):
		return 0
	var height: float = pane.global_position.y-_floor
	if _field != pane.volume or _revision != pane.volume.revision() or _height != height:
		_field = pane.volume
		_revision = _field.revision()
		_height = height
		_rows = _field.breach_rows(height)
	var transfer := RivenVolume.water_transfer_ml(_rows,_areas,_water,seconds)
	if transfer.is_empty():
		return 0
	_water[0] -= transfer[0]
	_water[1] += transfer[0]
	return transfer[0]


func snapshot() -> Dictionary:
	return {"version":1,"areas":_areas,"floor":_floor,"ml":volumes()}


func restore(state: Dictionary) -> bool:
	if state.get("version") != 1 or state.get("areas") != _areas or state.get("floor") != _floor \
			or not state.get("ml") is PackedInt64Array or state.ml.size() != 2 or _water.size() != 2 \
			or state.ml[0] + state.ml[1] != _water[0] + _water[1]:
		return false
	return setup(_areas,_floor,state.ml)


## Apply displaced-water lift and vertical drag to an upright box in basin B.
## The two water levels ignore the small volume displaced by floating props.
func float_box(body: RigidBody3D, size: Vector3, gravity: float) -> void:
	var depth := clampf(levels().y-body.global_position.y+size.y*.5,0.,size.y)
	if depth > 0.:
		var lift := gravity*1000.*size.x*size.z*depth
		var drag := body.mass*body.linear_velocity.y*minf(6.,12.*depth/size.y)
		body.apply_central_force(Vector3.UP*(lift-drag))
