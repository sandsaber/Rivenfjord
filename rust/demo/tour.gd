extends RefCounted
## A closed flight past every place of the demo, at a steady pace. Each stop is
## the eye, the point it looks at and the speed there in metres per second.
const STOPS := [
	[Vector3(11, 24, 20), Vector3(2, 12, -30), 6.0],
	[Vector3(17, 18, 5), Vector3(2, 14, -4), 5.0],
	[Vector3(21, 17, -12), Vector3(2, 9, -34), 7.0],
	[Vector3(5, 14, -29), Vector3(-9, 5, -52), 7.0],
	[Vector3(-11.5, 8.5, -42), Vector3(-13, 6, -72), 5.0],
	[Vector3(-11.5, 9.5, -60), Vector3(-26, 12, -92), 6.0],
	[Vector3(-19, 15, -77), Vector3(-46, 24, -72), 7.0],
	[Vector3(-26, 23, -103), Vector3(-52, 27, -70), 8.0],
	[Vector3(-56, 38, -112), Vector3(-62, 31, -58), 9.0],
	[Vector3(-93, 51, -92), Vector3(-72, 30, -60), 9.0],
	[Vector3(-108, 50, -69), Vector3(-78, 30, -60), 8.0],
	[Vector3(-96, 35.5, -60.5), Vector3(-66, 31, -60), 6.0],
	[Vector3(-77, 30.6, -60), Vector3(-58, 30.6, -60), 4.0],
	[Vector3(-66, 30.8, -60), Vector3(-56, 31, -52), 3.5],
	[Vector3(-62, 37, -61), Vector3(-54, 33, -46), 4.5],
	[Vector3(-60, 50, -54), Vector3(-58, 30, -12), 8.0],
	[Vector3(-66, 53, -24), Vector3(-56, 20, 14), 9.0],
	[Vector3(-70, 42, 8), Vector3(-40, 17, 14), 8.0],
	[Vector3(-44, 32, 18), Vector3(-26, 14, -6), 8.0],
	[Vector3(-20, 23, 2), Vector3(-36, 8, -24), 7.0],
	[Vector3(-25, 20, -14), Vector3(-42, 8, -25), 6.0],
	[Vector3(-34.5, 10, -24.5), Vector3(-54, 8, -26), 5.0],
	[Vector3(-54, 8, -26.5), Vector3(-74, 8, -36), 5.0],
	[Vector3(-76, 8.2, -35), Vector3(-94, 8, -37), 5.0],
	[Vector3(-94, 8, -36.5), Vector3(-108, 11, -33), 5.0],
	[Vector3(-107, 11, -32.5), Vector3(-121, 19, -31), 4.5],
	[Vector3(-111, 27, -31), Vector3(-119, 33, -14), 5.0],
	[Vector3(-108, 48, -14), Vector3(-92, 38, 14), 8.0],
	[Vector3(-90, 55, 26), Vector3(-56, 20, -26), 13.0],
	[Vector3(-50, 50, 50), Vector3(-34, 16, -24), 13.0],
	[Vector3(-12, 38, 44), Vector3(-10, 13, -20), 10.0],
]
## Samples of each leg. They set the pace and nothing the eye can see.
const STEPS := 32
const JOIN := 3.0

var travelled := 0.0
var length := 0.0
var _ends := PackedFloat32Array()
var _from: Array = []
var _blend := 1.0


func _init() -> void:
	for leg in STOPS.size():
		var previous: Vector3 = STOPS[leg][0]
		for i in STEPS:
			var next := _on_leg(leg, float(i + 1) / STEPS, 0)
			length += previous.distance_to(next)
			previous = next
			_ends.append(length)


## The eye and the point it looks at after `delta` more seconds.
func advance(delta: float) -> Array:
	travelled = fposmod(travelled + _pace() * delta, length)
	var pose := at(travelled)
	if _blend < 1.0:
		_blend = minf(1.0, _blend + delta / JOIN)
		var weight := smoothstep(0.0, 1.0, _blend)
		pose = [_from[0].lerp(pose[0], weight), _from[1].lerp(pose[1], weight)]
	return pose


func at(distance: float) -> Array:
	var place := _find(distance)
	return [_on_leg(place[0], place[1], 0), _on_leg(place[0], place[1], 1)]


## Go on from the nearest point of the flight, and glide there from `eye`.
func join(eye: Vector3, focus: Vector3) -> void:
	var best := INF
	for leg in STOPS.size():
		for i in STEPS:
			var gap := eye.distance_squared_to(_on_leg(leg, float(i) / STEPS, 0))
			if gap < best:
				best = gap
				travelled = _ends[leg * STEPS + i - 1] if leg + i > 0 else 0.0
	_from = [eye, focus]
	_blend = 0.0


func _pace() -> float:
	var place := _find(travelled)
	return lerpf(STOPS[place[0]][2], STOPS[(place[0] + 1) % STOPS.size()][2], place[1])


func _find(distance: float) -> Array:
	var index := mini(_ends.bsearch(fposmod(distance, length)), _ends.size() - 1)
	var start := _ends[index - 1] if index > 0 else 0.0
	var share := (fposmod(distance, length) - start) / maxf(_ends[index] - start, 1e-6)
	@warning_ignore("integer_division")
	return [index / STEPS, (index % STEPS + clampf(share, 0.0, 1.0)) / STEPS]


## Stops lie from 9 to 50 metres apart. Tangents in time keep a long leg from
## swinging the short one beside it.
func _on_leg(leg: int, weight: float, part: int) -> Vector3:
	var count := STOPS.size()
	var a: Array = STOPS[posmod(leg - 1, count)]
	var b: Array = STOPS[leg]
	var c: Array = STOPS[(leg + 1) % count]
	var d: Array = STOPS[(leg + 2) % count]
	var step: float = b[0].distance_to(c[0])
	return b[part].cubic_interpolate_in_time(c[part], a[part], d[part], weight, step,
		-a[0].distance_to(b[0]), step + c[0].distance_to(d[0]))
