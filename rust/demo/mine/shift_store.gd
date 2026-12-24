extends RefCounted
## Publish all sixteen page records and the hydraulic header together.
## A fresh process ignores the unpublished file and validates both slots.
const ORDER := [8,9,0,1,2,3,4,5,6,7,10,11,12,13,14,15,16]
const PLAY := "user://deep-shift-play"


static func save(path: String, slot: int, mine: RivenMineStream, tear := false) -> int:
	var records := mine.snapshot()
	if records.size()!=17:
		return -1
	var target := path+"."+str(slot)
	var f := FileAccess.open(target+".tmp",FileAccess.WRITE)
	if not f:
		return -1
	for id in ORDER:
		f.store_32(records[id].size())
		f.store_buffer(records[id])
		if tear:
			break
	f.flush()
	var n := f.get_position()
	var ok := f.get_error()==OK
	f.close()
	if not ok or (not tear and DirAccess.rename_absolute(target+".tmp",target)!=OK):
		return -1
	return n


static func read(path: String) -> Array[PackedByteArray]:
	var pages: Array[PackedByteArray] = []
	if not FileAccess.file_exists(path):
		return []
	var f := FileAccess.open(path,FileAccess.READ)
	if not f or f.get_length()>1000000:
		return []
	pages.resize(17)
	for id in ORDER:
		if f.get_length()-f.get_position()<4:
			return []
		var size := f.get_32()
		if size<16 or size>f.get_length()-f.get_position():
			return []
		pages[id] = f.get_buffer(size)
	if f.get_position()!=f.get_length():
		return []
	return pages


static func recover(path: String, mine: RivenMineStream) -> Vector2i:
	var latest := Vector2i(-1,-1)
	var selected: Array[PackedByteArray] = []
	for slot in 2:
		var records := read(path+"."+str(slot))
		if records.is_empty():
			continue
		var candidate := RivenMineStream.new()
		var t := candidate.restore(records)
		if t>latest.x:
			selected = records
			latest = Vector2i(t,slot)
	if latest.x>=0 and mine.restore(selected)!=latest.x:
		return Vector2i(-1,-1)
	return latest


static func digest(mine: RivenMineStream) -> String:
	var sha := HashingContext.new()
	sha.start(HashingContext.HASH_SHA256)
	for bytes in mine.snapshot():
		sha.update(bytes)
	return sha.finish().hex_encode()
