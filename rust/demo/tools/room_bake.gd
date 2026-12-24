extends RefCounted
## One reusable R&D assembly. Member translations are in the room frame.
const Art = preload("res://tools/town_art.gd")
const PITCH := .125
const HEADER := [1, "harbour-loft", "coast", PITCH, Vector3.ONE]
const WALLS := ["front","east","back","west"]
var source: ArrayMesh
var grid: RivenVolume
var members: Dictionary
var joints: Dictionary
var payload: PackedByteArray


func _member(id: String, p: Vector3, size: Vector3, parent: String, material: String) -> void:
	members[id] = {"parent":parent,"pose":Transform3D(Basis.IDENTITY,p),
		"box":AABB(-size*.5,size),"grid":HEADER[1],"material":material}


func bounds(id: String) -> AABB:
	return members[id].pose * members[id].box


func _bond(a: String, b: String) -> void:
	var lower := bounds(a)
	var upper := bounds(b)
	var lo := lower.position.max(upper.position)
	var hi := lower.end.min(upper.end)
	var span := hi-lo
	var area := span.x*span.z
	joints[a+"/"+b] = {"lower":a,"upper":b,"patch":AABB(lo,span),
		"frame":Transform3D(Basis.IDENTITY,(lo+hi)*.5),"area":area,
		"section_x":area*span.z/6.,"section_z":area*span.x/6.,
		"compression_pa":300000,"tension_pa":100000}


func bake() -> bool:
	for side in [-1,1]:
		var f := "front" if side==1 else "back"
		var s := "east" if side==1 else "west"
		_member(f,Vector3(0,1.25,side*2.1875),Vector3(4,2.5,.375),"room","stone")
		_member(s,Vector3(side*2.6875,1.25,0),Vector3(.375,2.5,3),"room","stone")
		_member("loft_"+f,Vector3(0,3.875,side*2.375),Vector3(6,2.25,.25),"deck","timber")
		_member("loft_"+s,Vector3(side*2.875,3.875,0),Vector3(.25,2.25,4.5),"deck","timber")
	_member("deck",Vector3(0,2.625,0),Vector3(6,.25,5),"room","timber")
	_member("cap",Vector3(0,5.125,0),Vector3(6,.25,5),"deck","timber")
	for id in WALLS:
		_bond(id,"deck")
		_bond("deck","loft_"+id)
		_bond("loft_"+id,"cap")
	var art := Art.new()
	for id in members:
		var box := bounds(id)
		# Separate the closed source shells while preserving all cell centres.
		art.box(box.get_center(),box.size-Vector3.ONE*.01,Art.STONE if members[id].material=="stone" else Art.OAK)
	source = art.finish()
	var prepared := RivenVolume.new()
	if not prepared.prepare(source,Vector3.ONE,PITCH,0,false,false,true) or prepared.poll()!=1:
		push_error(prepared.error_message())
		return false
	for entry in members.values()+joints.values():
		entry.make_read_only()
	members.make_read_only()
	joints.make_read_only()
	payload = var_to_bytes([HEADER,members,joints,prepared.prepared_data()])
	return not payload.is_empty()


func open(bytes: PackedByteArray) -> bool:
	# Local bake only. RVT1 validates the grid against the actual source mesh.
	var data = bytes_to_var(bytes)
	if not data is Array or data.size()!=4 or data[0]!=HEADER or data[1]!=members or data[2]!=joints:
		return false
	var loaded := RivenVolume.new()
	if not data[3] is PackedByteArray or not loaded.load_prepared(source,HEADER[4],data[3]) or loaded.poll()!=1:
		return false
	if loaded.actual_pitch()!=PITCH or not loaded.set_mode(1):
		return false
	grid = loaded
	return true


func feet() -> Array:
	var contacts := []
	for id in WALLS:
		var b := bounds(id)
		contacts.append(AABB(b.position,Vector3(b.size.x,PITCH,b.size.z)))
	return contacts


func cut(v: RivenVolume, index: int) -> bool:
	var joint: Dictionary = joints[WALLS[index]+"/deck"]
	var box := bounds(joint.lower)
	return v.edit(0,1,box.get_center(),box.size*.5,Vector3.ZERO,1,null)>0
