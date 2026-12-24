extends RefCounted
## Assemble commands once. Solvers receive the current batch only.
const SIDE := 64
const TICKS := [0,45,87,126,168,216,255,303,351,387,426]
const STEPS := 468


static func box(a: PackedByteArray, p: Vector3i, size: Vector3i, material: int) -> void:
	for z in range(p.z,p.z+size.z):
		for x in range(p.x,p.x+size.x):
			var start := (z*SIDE+x)*SIDE+p.y
			for i in range(start,start+size.y):
				a[i] = material


static func keep() -> PackedByteArray:
	var a := PackedByteArray()
	a.resize(SIDE*SIDE*SIDE)
	for x in [2,48]:
		for z in [12,38]:
			box(a,Vector3i(x,0,z),Vector3i(14,32,14),3)
			box(a,Vector3i(x+2,1,z+2),Vector3i(10,30,10),0)
			for y in [2,17,29]:
				box(a,Vector3i(x-1,y,z-1),Vector3i(16,2,16),1)
			for dx in [3,9]:
				for y in [10,23]:
					box(a,Vector3i(x+dx,y,z+13),Vector3i(2,4,1),6)
			for i in 8:
				box(a,Vector3i(x-1+i,32+i,z-1+i),Vector3i(16-2*i,1,16-2*i),5)
			box(a,Vector3i(x+6,40,z+6),Vector3i(1,7,1),8)
			box(a,Vector3i(x+7,44,z+6),Vector3i(5,3,1),7)
		box(a,Vector3i(x,0,26),Vector3i(14,15,12),1)
	for z in [17,42]:
		box(a,Vector3i(16,0,z),Vector3i(32,18,5),3)
		box(a,Vector3i(16,15,z-1),Vector3i(32,2,7),1)
		for x in range(16,48,4):
			box(a,Vector3i(x,18,z+3),Vector3i(2,3,2),3)
		for j in 6:
			box(a,Vector3i(26+j,0,z-1),Vector3i(12-2*j,8+j,7),0)
	box(a,Vector3i(16,0,22),Vector3i(32,2,20),9)
	box(a,Vector3i(26,0,43),Vector3i(12,12,2),9)
	return a


static func span() -> PackedByteArray:
	var a := PackedByteArray()
	a.resize(SIDE*SIDE*SIDE)
	for x in 64:
		var under := maxi(0,roundi(18.-pow((x-31.5)/6.,2.)))
		box(a,Vector3i(x,under,23),Vector3i(1,22-under,18),3)
		for z in [22,40]:
			box(a,Vector3i(x,20,z),Vector3i(1,3,2),1)
			if x%4<2:
				box(a,Vector3i(x,23,z),Vector3i(1,3,2),3)
	box(a,Vector3i(0,22,24),Vector3i(64,1,16),9)
	for x in [1,54]:
		for z in [15,40]:
			box(a,Vector3i(x,0,z),Vector3i(9,33,9),1)
			for i in 5:
				box(a,Vector3i(x+i,33+i,z+i),Vector3i(9-2*i,1,9-2*i),7)
	return a


static func difference(a: PackedByteArray,b: PackedByteArray) -> PackedInt32Array:
	var rows := PackedInt32Array()
	for i in a.size():
		if a[i]!=b[i]:
			rows.append((i<<8)|b[i])
	return rows


static func paint(a: PackedByteArray, rows: PackedInt32Array) -> void:
	for r in rows:
		a[r>>8] = r&255


static func toggle(a: PackedByteArray, indices: PackedInt32Array) -> PackedInt32Array:
	var batch := PackedInt32Array()
	for i in indices:
		batch.append((i<<8)|(3 if a[i]==0 else 0))
	return batch


static func distributed(a: PackedByteArray, blocks: int) -> PackedInt32Array:
	var ids := PackedInt32Array()
	for i in 64:
		var block := i%blocks
		var cell := i/blocks
		var p := Vector3i((block/4)%4,block%4,block/16)*16
		p += Vector3i(cell/8,cell%8,0)+Vector3i(4,4,4)
		ids.append((p.z*64+p.x)*64+p.y)
	ids.sort()
	return toggle(a,ids)


static func training(n: int) -> Array:
	var a := PackedByteArray()
	a.resize(n*n*n)
	for i in a.size():
		if (i/n+i*7+i/(n*n))%11<4:
			a[i] = 2
	var batches := []
	for count in [1,64,a.size()/64,a.size()/16,a.size()/4,a.size()/2]:
		for spread in [false,true]:
			var ids := PackedInt32Array()
			for i in count:
				ids.append((i*1009+17)%a.size() if spread else i)
			ids.sort()
			batches.append(toggle(a,ids))
			var restore := PackedInt32Array()
			for i in ids:
				restore.append((i<<8)|a[i])
			batches.append(restore)
	return [a,batches]


static func trials() -> Array:
	var a := keep()
	var b := span()
	var prefix := []
	for blocks in [1,8,64]:
		var cuts := distributed(a,blocks)
		prefix.append(cuts)
		var repaired := PackedInt32Array()
		for r in cuts:
			repaired.append((r&~255)|a[r>>8])
		prefix.append(repaired)
	var ids := PackedInt32Array()
	for i in range(13,a.size(),4):
		ids.append(i)
	var wave := toggle(a,ids)
	var undo := PackedInt32Array()
	for i in ids:
		undo.append((i<<8)|a[i])
	prefix.append(wave)
	var quiet := prefix.duplicate()
	for i in 60:
		quiet.append(PackedInt32Array())
	quiet.append(undo)
	quiet.append(prefix[0])
	var reverse := prefix.duplicate()
	reverse.append(undo)
	for i in 3:
		reverse.append(prefix[2*i])
		reverse.append(prefix[2*i+1])
		reverse.append(wave)
		reverse.append(undo)
	# A second holdout uses a different topology and compact changes.
	var bridge := []
	for width in [1,8,32,56]:
		var copy := b.duplicate()
		box(copy,Vector3i(32-width/2,0,12),Vector3i(width,42,40),0)
		bridge.append(difference(b,copy))
		bridge.append(difference(copy,b))
	return [[a,quiet],[a,reverse],[b,bridge]]


static func movie() -> Array:
	var a := keep()
	var b := span()
	var cut := b.duplicate()
	for x in range(24,40):
		var y := 10+absi(32-x)
		box(cut,Vector3i(x,y,21),Vector3i(1,30-y,22),0)
	var gate := a.duplicate()
	box(gate,Vector3i(26,0,41),Vector3i(12,13,7),0)
	var rubble := gate.duplicate()
	box(rubble,Vector3i(31,2,44),Vector3i(2,3,2),1)
	var breach := a.duplicate()
	box(breach,Vector3i(0,0,32),Vector3i(64,56,31),0)
	var flag := a.duplicate()
	box(flag,Vector3i(9,44,44),Vector3i(5,3,1),6)
	var sequence := [a,flag,gate,rubble,breach,b,cut,b,breach,a,a]
	var rows := []
	for i in sequence.size():
		rows.append(difference(a if i==0 else sequence[i-1],sequence[i]))
	return [a,rows]
