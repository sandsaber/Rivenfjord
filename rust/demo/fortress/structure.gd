extends RefCounted
## Each edge represents physical contact between one support and a dependent.
## A hole through one contact must not remove support from an unrelated pier.

var ids := PackedStringArray()
var foundations := PackedInt32Array()
var _index := {}
var _links: Array[Dictionary] = []
var _by_piece := {}
var _removed := {}


func build(pieces: Dictionary) -> void:
	for key in pieces:
		_index[key] = ids.size()
		ids.append(key)
	for key in pieces:
		var part: MeshInstance3D = pieces[key]
		if part.get_meta("foundation", false):
			foundations.append(_index[key])
		var box := part.global_transform * part.get_aabb()
		for parent in part.get_meta("supports", PackedStringArray()):
			var base: MeshInstance3D = pieces[parent]
			var other := base.global_transform * base.get_aabb()
			var contact := other.grow(0.28).intersection(box.grow(0.28))
			var edge := {"from": _index[parent], "to": _index[key], "area": contact, "lost": {}}
			_links.append(edge)
			for id in [key, parent]:
				if not _by_piece.has(id):
					_by_piece[id] = []
				_by_piece[id].append(edge)


func clear() -> void:
	_removed.clear()
	for link in _links:
		link.lost.clear()


func update_contacts(id: String, actor: Node3D) -> void:
	if actor.solid_count() == 0:
		_removed[id] = true
		return
	_removed.erase(id)
	var local := actor.global_transform.affine_inverse()
	for edge: Dictionary in _by_piece.get(id, []):
		var area: AABB = edge.area
		if area.has_volume() and actor.volume.contact_lost(local * area):
			edge.lost[id] = true
		else:
			edge.lost.erase(id)


func waves() -> Array:
	var links := PackedInt32Array()
	for edge in _links:
		if edge.lost.is_empty():
			links.append(edge.from)
			links.append(edge.to)
	var removed := PackedInt32Array()
	for id in _removed:
		removed.append(_index[id])
	return RivenVolume.support_waves(ids.size(), foundations, links, removed)


func newly_unsupported() -> Array[String]:
	var queue: Array[String] = []
	for wave: PackedInt32Array in waves():
		for i in wave:
			queue.append(ids[i])
		if not queue.is_empty():
			break
	return queue


func is_gone(id: String) -> bool:
	return _removed.has(id)
