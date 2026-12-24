extends RefCounted
## Input commands only. Neither schedule receives a precomputed outcome.
const Palette = preload("res://tools/selection_trace.gd")
const STEPS := 24
const RELOAD := 6


static func _mine() -> PackedByteArray:
	var cells := PackedByteArray()
	cells.resize(64*64*64)
	Palette.box(cells,Vector3i(12,0,31),Vector3i(40,10,2),1)
	Palette.box(cells,Vector3i(30,0,31),Vector3i(4,6,2),0)
	for x in [12,16,24,38,46,50]:
		Palette.box(cells,Vector3i(x,0,30),Vector3i(2,12,4),9)
		Palette.box(cells,Vector3i(x,10,30),Vector3i(2,1,1),6)
	for x in [16,45]:
		Palette.box(cells,Vector3i(x,0,37),Vector3i(2,10,3),9)
	Palette.box(cells,Vector3i(15,10,37),Vector3i(33,2,3),9)
	for x in range(15,48,3):
		Palette.box(cells,Vector3i(x,12,37),Vector3i(1,2,3),3)
	return cells


static func _box(x:int,y:int,z:int,w:int,h:int,d:int,material:=0) -> PackedInt32Array:
	var edits := PackedInt32Array()
	for k in range(z,z+d):
		for i in range(x,x+w):
			for j in range(y,y+h):
				edits.append((((k*64+i)*64+j)<<8)|material)
	return edits


static func scene(mine: bool) -> Array:
	var edits := []
	for i in STEPS:
		edits.append(PackedInt32Array())
	if mine:
		edits[1] = _box(16,6,37,2,1,3,7)
		edits[2] = _box(30,0,31,4,6,2,3)
		edits[3] = _box(16,0,37,2,10,3)
		edits[4] = _box(45,0,37,2,10,3)
		edits[9] = _box(26,0,31,3,5,1)
		edits[10] = _box(26,0,31,3,5,2)
		edits[11] = edits[10]
		edits[18] = _box(29,0,31,6,7,2)
		edits[21] = _box(31,0,31,1,4,2,1)
		return [64,30,_mine(),edits]
	edits[1] = _box(9,44,44,5,3,1,6)
	edits[2] = _box(47,0,37,17,50,1)
	edits[3] = _box(47,0,38,1,50,16)
	edits[4] = _box(48,0,38,16,10,16)
	edits[8] = _box(27,0,44,7,6,3)
	edits[9] = _box(29,0,42,7,6,5)
	edits[10] = edits[9]
	edits[18] = _box(48,0,38,16,4,16)
	edits[21] = _box(31,0,43,2,3,2,1)
	return [64,42,Palette.keep(),edits]


static func scale_trial(n: int, spread: int) -> Array:
	var cells := PackedByteArray()
	cells.resize(n*n*n)
	var cut := PackedInt32Array()
	var repair := PackedInt32Array()
	var blocks := n/16
	# All spread tests use the same structure at a given side length.
	for z in range(0,n,2):
		for x in n:
			for y in n:
				cells[(z*n+x)*n+y] = 3
	for i in 64:
		var b := i%spread
		var x := 16*((b/blocks)%blocks)+2*((i/spread)%8)
		var z := 16*(b/(blocks*blocks))+2*((i/spread)/8)
		var y := (b%blocks)*16+4
		var p := (z*n+x)*n
		cut.append((p+y)<<8)
		repair.append(((p+y)<<8)|3)
	cut.sort()
	repair.sort()
	var batches := []
	for i in 3:
		batches.append(cut)
		batches.append(repair)
	batches.append(PackedInt32Array())
	batches.append(PackedInt32Array())
	return [n,n/2-2,cells,batches]
