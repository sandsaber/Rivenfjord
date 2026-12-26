extends RefCounted
## Directed supports retain their authored IDs, but only surviving physical
## contact patches carry load. Cold neighbours need no baked volume.

const Body = preload("res://addons/rivenfjord/debris_body.gd")
const CURRENT_LAYOUT := 4
const CONTACT_PITCH := 0.25
const CONTACT_MARGIN := 0.28
# A gravity load path can cross a small bearing. After cutting through
# the foundation, carry the next section rigidly only on a broad bed.
# Reserve a quarter of the footprint for partially sampled boundary cells.
const BED_COVERAGE := 0.75

# Measurements belong to a provisional generation until its physics swap.
# Only changed fields and links need copies; the rest of the committed graph
# is safe to read while the preview is suspended between frames.
class Preview:
	var signatures := {}
	var roots: Array[String] = []
	var root_cursor := 0
	var links: Array = []
	var link_cursor := 0
	var states := {}
	var masses := PackedFloat32Array()
	var removed := {}
	var patches := {}
	var groups: Array = []
	var released: Array = []
	var revision: RefCounted
	var ready := false

var ids := PackedStringArray()
var foundations := PackedInt32Array()
var _index := {}
var _links: Array[Dictionary] = []
var _by_piece := {}
var _original := PackedFloat32Array()
var _relative_masses := PackedFloat32Array()
var _removed := {}
var _cold := {}
var _sources := {}
var _footprint := {}
var _states := {}
# How far the weight of each piece may lie beside its joints, in metres: a cell
# further than as built.
var _built := PackedFloat32Array()
# The part of a piece that is let into the ground. It has no need to balance.
var _banks := {}
var _parts := {}
var _balance := {}
# Pieces out of balance, for the revision they were found at.
var _let_go := {}
var _preview: Preview
# Object identity scopes pending work to this instance and publication.
# Rebuilding the same links on load must still invalidate old commands.
var _revision := RefCounted.new()


func contact_revision() -> RefCounted:
	return _revision


# JSON decodes numbers as floats. A missing tag in an existing district
# identifies the first layout, while an empty record starts a fresh world.
static func layout_of(saved: Dictionary) -> int:
	if saved.is_empty():
		return CURRENT_LAYOUT
	var layout = saved.get("layout", 1)
	if typeof(layout) in [TYPE_INT, TYPE_FLOAT] and layout >= 1 and layout <= CURRENT_LAYOUT and layout == int(layout):
		return int(layout)
	return -1


static func valid_pattern(saved: Dictionary) -> bool:
	if not saved.has("fracture_version") and not saved.has("fracture_seed"):
		return true
	var value = saved.get("fracture_seed")
	return saved.get("fracture_version") in [1, 1.0] and typeof(value) in [TYPE_INT, TYPE_FLOAT] \
		and is_finite(value) and value >= 0 and value <= 0xffffffff and value == int(value)


## The district owns immutable authored meshes. Keep the identity check
## separate from graph state so an edited field never becomes a template.
func preparation_source(mesh: Mesh, scale: Vector3, id: String) -> RivenVolume:
	var key: Array = _sources.get(id, [])
	if key.is_empty() or key[0] != mesh.get_instance_id() or key[1] != scale:
		return null
	return _cold[id][0]


func _mesh_changed(id: String, instance: int) -> void:
	if _sources.has(id) and _sources[id][0] == instance:
		_sources.erase(id)


func build(pieces: Dictionary, substrates: Dictionary = {}) -> void:
	discard_preview()
	_revision = RefCounted.new()
	ids.clear()
	foundations.clear()
	_index.clear()
	_links.clear()
	_by_piece.clear()
	_original.clear()
	_cold.clear()
	_sources.clear()
	_footprint.clear()
	_banks.clear()
	for key in pieces:
		_index[key] = ids.size()
		ids.append(key)
		var part: MeshInstance3D = pieces[key]
		var material: int = substrates.get(key, 1)
		var volume: float = part.mesh.get_meta("solid_m3", part.get_aabb().get_volume())
		_original.append(volume * RivenVolume.material_density_scale(material))
		var scale := part.global_transform.basis.get_scale()
		var pose := part.global_transform * Transform3D(Basis.from_scale(Vector3.ONE / scale), Vector3.ZERO)
		_cold[key] = [RivenVolume.contact_source(part.mesh, scale, CONTACT_PITCH), pose, material, part.global_transform * part.get_aabb().get_center()]
		_sources[key] = [part.mesh.get_instance_id(), scale]
		if part.has_meta("bank"):
			_banks[key] = Transform3D(Basis.from_scale(scale), Vector3.ZERO) * (part.get_meta("bank") as AABB)
		var invalidate := _mesh_changed.bind(key, part.mesh.get_instance_id())
		if not part.mesh.changed.is_connected(invalidate):
			part.mesh.changed.connect(invalidate, CONNECT_ONE_SHOT)
	for key in pieces:
		var part: MeshInstance3D = pieces[key]
		if part.get_meta("foundation", false):
			foundations.append(_index[key])
		var box := part.global_transform * part.get_aabb()
		_footprint[key] = box.size.x * box.size.z
		for parent in part.get_meta("supports", PackedStringArray()):
			var base: MeshInstance3D = pieces[parent]
			var other := base.global_transform * base.get_aabb()
			var region := other.grow(CONTACT_MARGIN).intersection(box.grow(CONTACT_MARGIN))
			var edge := {"from": _index[parent], "to": _index[key], "region": region,
				"patches": [], "original": []}
			var link := _links.size()
			_links.append(edge)
			for id in [key, parent]:
				if not _by_piece.has(id):
					_by_piece[id] = []
				_by_piece[id].append(link)
	_states = _cold.duplicate()
	_removed.clear()
	_relative_masses = _original.duplicate()
	for edge in _links:
		_measure(edge)
		edge.original = edge.patches
	_parts.clear()
	_balance.clear()
	_let_go.clear()
	_built.resize(ids.size())
	_built.fill(INF)
	_built = _balanced(1.0).out
	for i in _built.size():
		_built[i] = INF if foundations.has(i) else maxf(_built[i], 0.0) + CONTACT_PITCH
	_balance.clear()


func clear() -> void:
	discard_preview()
	_revision = RefCounted.new()
	_relative_masses = _original.duplicate()
	_removed.clear()
	_parts.clear()
	_states = _cold.duplicate()
	for edge in _links:
		edge.patches = edge.original


func _snapshot(actor: Node3D) -> Array:
	var snapshot = actor.volume.contact_snapshot()
	if not snapshot:
		return []
	var distribution: Vector4 = snapshot.mass_center(actor.substrate())
	var local := Vector3(distribution.x, distribution.y, distribution.z)
	return [snapshot, actor.global_transform, actor.substrate(), actor.global_transform * local, distribution.w]


func _install(id: String, actor: Node3D) -> void:
	var state := _snapshot(actor)
	if state.is_empty():
		return
	_relative_masses[_index[id]] = state[4]
	_states[id] = state
	if state[0].solid_count() == 0:
		_removed[id] = true
	else:
		_removed.erase(id)


func _measure_patch(edge: Dictionary, states: Dictionary, removed: Dictionary) -> Variant:
	var from_id := ids[edge.from]
	var to_id := ids[edge.to]
	var region: AABB = edge.region
	if removed.has(from_id) or removed.has(to_id) or not region.has_volume():
		return []
	var from: Array = states.get(from_id, _states[from_id])
	var to: Array = states.get(to_id, _states[to_id])
	if not from[0] or not to[0]:
		return null
	# Switching a thin untouched bearing from triangles to a sampled field
	# can open a numerical gap. Include the contact lattice's outer samples.
	var bounds := region.grow(2.5 * CONTACT_PITCH)
	from = _contact_state(from_id, from, bounds)
	to = _contact_state(to_id, to, bounds)
	return from[0].measure_contact(to[0], from[1], to[1], Vector2i(from[2], to[2]),
		region, CONTACT_PITCH)


func _contact_state(id: String, state: Array, bounds: AABB) -> Array:
	var original: Array = _cold[id]
	if is_same(state, original):
		return original
	var pose: Transform3D = state[1]
	if _sources.has(id) and pose == original[1] and state[2] == original[2] \
			and state[0].matches_source_in(pose.affine_inverse() * bounds):
		return original
	return state


func _measure(edge: Dictionary) -> void:
	var patches = _measure_patch(edge, {}, _removed)
	if patches != null:
		edge.patches = patches


## The joints a piece rests on as boxes in the space of its mesh, a cell
## wider than the faces, so that they reach the first samples behind them.
func seats(id: String) -> Array[AABB]:
	var result: Array[AABB] = []
	var to_local := (_states[id][1] as Transform3D).affine_inverse()
	for link in _by_piece.get(id, []):
		var edge := _links[link]
		if edge.to == _index[id]:
			for patch: Dictionary in edge.patches:
				result.append(to_local * patch.bounds.grow(CONTACT_PITCH))
	if not result.is_empty() and _banks.has(id):
		result.append(_banks[id])
	return result


func update_contacts(id: String, actor: Node3D) -> void:
	discard_preview()
	_revision = RefCounted.new()
	_install(id, actor)
	for link in _by_piece.get(id, []):
		_measure(_links[link])


func discard_preview() -> void:
	_preview = null


func _signature(actor: Variant) -> Array:
	if not is_instance_valid(actor) or not actor is Node3D or not is_instance_valid(actor.volume) \
			or not actor.volume.is_ready():
		return []
	return [actor.get_instance_id(), actor.volume.get_instance_id(), actor.volume.revision(),
		actor.global_transform, actor.substrate()]


func _matches_preview(changes: Dictionary) -> bool:
	if not _preview or _preview.revision != _revision or changes.size() != _preview.signatures.size():
		return false
	for id in changes:
		if not _preview.signatures.has(id) or _signature(changes[id]) != _preview.signatures[id]:
			return false
	return true


func _begin_preview(changes: Dictionary) -> bool:
	var preview := Preview.new()
	preview.revision = _revision
	preview.masses = _relative_masses.duplicate()
	preview.removed = _removed.duplicate()
	var touched := {}
	for id in ids:
		if not changes.has(id):
			continue
		var signature := _signature(changes[id])
		if signature.is_empty():
			return false
		preview.signatures[id] = signature
		preview.roots.append(id)
		for link in _by_piece.get(id, []):
			touched[link] = true
	if preview.roots.size() != changes.size():
		return false
	preview.links = touched.keys()
	preview.links.sort()
	_preview = preview
	return true


## Advance a proposed publication in authored order. Recheck only the
## incident edges, each once, after all root snapshots have been captured.
## A positive budget yields between fields and edges; a nonpositive budget
## finishes synchronously. Reads of the committed graph remain valid.
func stage_preview(changes: Dictionary, budget_us: int, expected: RefCounted = null) -> bool:
	if expected and expected != _revision:
		return false
	var start := Time.get_ticks_usec()
	if _preview and not _matches_preview(changes):
		discard_preview()
	if not _preview and not _begin_preview(changes):
		return false
	if _preview.ready:
		return true
	while _preview.root_cursor < _preview.roots.size():
		var id := _preview.roots[_preview.root_cursor]
		var state := _snapshot(changes[id])
		if state.is_empty():
			discard_preview()
			return false
		_preview.states[id] = state
		_preview.masses[_index[id]] = state[4]
		if state[0].solid_count() == 0:
			_preview.removed[id] = true
		else:
			_preview.removed.erase(id)
		_preview.root_cursor += 1
		if budget_us > 0 and Time.get_ticks_usec() - start >= budget_us:
			return false
	while _preview.link_cursor < _preview.links.size():
		var link: int = _preview.links[_preview.link_cursor]
		var patches = _measure_patch(_links[link], _preview.states, _preview.removed)
		if patches == null:
			discard_preview()
			return false
		_preview.patches[link] = patches
		_preview.link_cursor += 1
		if budget_us > 0 and Time.get_ticks_usec() - start >= budget_us:
			return false
	var links := _surviving_links_for(_preview.masses, _preview.patches,
		_let_go.get("ids", {}) if changes.is_empty() and _let_go.get("revision") == _revision else {})
	var change := RivenVolume.contact_waves(ids.size(), foundations,
		_surviving_links(), _removed_indices(_removed), links, _removed_indices(_preview.removed))
	if change.is_empty():
		discard_preview()
		return false
	_preview.released = change.released
	# Reconcile pending work as well as fresh losses. Restored debris already
	# has empty source fields and cannot be reserved a second time.
	_preview.groups = _groups_from(_preview.masses, _preview.removed, links, change.collapse)
	_preview.ready = true
	return true


## A ready preview answers without any additional contact sampling. The
## synchronous path keeps isolated callers of this query compatible.
func preview_groups(changes: Dictionary) -> Array:
	if not stage_preview(changes, 0):
		return []
	return _preview.groups.duplicate(true)


## Ordered waves of newly disconnected members, before body grouping.
func preview_releases(changes: Dictionary) -> Array:
	if not preview_ready(changes):
		return []
	return _preview.released.duplicate(true)


## Validate the ready proposal immediately before reserving the physics swap
## without sampling, changing the graph, or discarding an existing proposal.
func preview_ready(changes: Dictionary) -> bool:
	return _matches_preview(changes) and _preview.ready


## Publish the same root fields and link measurements used to plan the
## release. The caller must validate and reserve the physics handoff first.
func commit_preview(changes: Dictionary) -> bool:
	if not preview_ready(changes):
		discard_preview()
		return false
	for id in _preview.roots:
		_states[id] = _preview.states[id]
	for link in _preview.links:
		_links[link].patches = _preview.patches[link]
	_relative_masses = _preview.masses
	_removed = _preview.removed
	if not _preview.roots.is_empty():
		_revision = RefCounted.new()
	discard_preview()
	return true


func _surviving_links_for(masses: PackedFloat32Array, patches: Dictionary, let_go := {}) -> PackedInt32Array:
	var links := PackedInt32Array()
	for i in _links.size():
		var edge := _links[i]
		if let_go.has(ids[edge.to]):
			continue
		if not patches.get(i, edge.patches).is_empty() and masses[edge.from] > 0 and masses[edge.to] > 0:
			links.append(edge.from)
			links.append(edge.to)
	return links


func _surviving_links() -> PackedInt32Array:
	return _surviving_links_for(_relative_masses, {})


# The parts of a cut piece that rest on a joint each, largest first, with the
# patches they touch in the order of its links. What rests on none goes with
# the largest. Empty for a piece that was not cut.
func _bodies(id: String) -> Dictionary:
	var state: Array = _states[id]
	if is_same(state, _cold[id]) or _removed.has(id) or foundations.has(_index[id]):
		return {}
	var to_local := (state[1] as Transform3D).affine_inverse()
	var boxes: Array[AABB] = []
	var under := PackedByteArray()
	for link in _by_piece.get(id, []):
		for patch: Dictionary in _links[link].patches:
			boxes.append(to_local * patch.bounds.grow(CONTACT_PITCH))
			under.append(int(_links[link].to == _index[id]))
	if _banks.has(id):
		boxes.append(_banks[id])
		under.append(1)
	var known: Array = _parts.get(id, [])
	if not known.is_empty() and is_same(known[0], state) and known[1] == boxes:
		return known[2]
	var bodies: Array[Dictionary] = []
	var rest := Vector4.ZERO
	var cells: Array[AABB] = []
	for part: Dictionary in state[0].parts(state[2], boxes):
		var c: Vector3 = state[1] * Vector3(part.mass.x, part.mass.y, part.mass.z)
		part.mass = Vector4(c.x * part.mass.w, c.y * part.mass.w, c.z * part.mass.w, part.mass.w)
		if part.detail:
			cells.append(part.cell)
		if part.detail or not Array(part.seats).any(func(n): return under[n]):
			rest += part.mass
		else:
			part.banked = _banks.has(id) and part.seats.has(boxes.size() - 1)
			bodies.append(part)
	var result := {}
	if not bodies.is_empty():
		bodies.sort_custom(func(a, b): return a.samples > b.samples)
		bodies[0].mass += rest
		var owner := PackedInt32Array()
		owner.resize(boxes.size())
		for i in range(bodies.size() - 1, -1, -1):
			for n in bodies[i].seats:
				owner[n] = i
		result = {"bodies": bodies, "owner": owner, "details": cells}
	_parts[id] = [state, boxes, result]
	return result


# One gravity solve for each revision. Only committed contacts enter it. Each
# patch can carry compressive load at its centroid. A void or an unloaded piece
# carries none. Parts of a cut piece that stand apart are members of their own.
func _balanced(density: float) -> Dictionary:
	if _balance.get("revision") == _revision and _balance.density == density:
		return _balance
	var members := PackedVector4Array()
	var piece := PackedInt32Array()
	var limits := PackedFloat32Array()
	for i in ids.size():
		var p: Vector3 = _states[ids[i]][3]
		members.append(Vector4(p.x, p.y, p.z, _relative_masses[i] * density))
		piece.append(i)
		limits.append(INF if _banks.has(ids[i]) else _built[i])
	var nodes := {}
	for id in ids:
		var split := _bodies(id)
		if split.is_empty():
			continue
		var limit := _built[_index[id]]
		limits[_index[id]] = INF if split.bodies[0].banked else limit
		if split.bodies.size() < 2:
			continue
		var own := PackedInt32Array()
		for body: Dictionary in split.bodies:
			var m: Vector4 = body.mass
			var member := Vector4(m.x / m.w, m.y / m.w, m.z / m.w, m.w * density)
			if own.is_empty():
				own.append(_index[id])
				members[_index[id]] = member
			else:
				own.append(members.size())
				members.append(member)
				piece.append(_index[id])
				limits.append(INF if body.banked else limit)
		var at := 0
		for link in _by_piece[id]:
			for n in _links[link].patches.size():
				nodes[Vector3i(link, n, int(_links[link].to == _index[id]))] = own[split.owner[at]]
				at += 1
	var pairs := PackedInt32Array()
	var patches := PackedVector4Array()
	var corners := PackedVector3Array()
	for link in _links.size():
		var edge := _links[link]
		for n in edge.patches.size():
			var patch: Dictionary = edge.patches[n]
			var p: Vector3 = patch.centroid
			var box: AABB = patch.bounds.grow(0.5 * CONTACT_PITCH)
			pairs.append(edge.from if nodes.is_empty() else nodes.get(Vector3i(link, n, 0), edge.from))
			pairs.append(edge.to if nodes.is_empty() else nodes.get(Vector3i(link, n, 1), edge.to))
			patches.append(Vector4(p.x, p.y, p.z, patch.area))
			corners.append(box.position)
			corners.append(box.end)
	_balance = {"revision": _revision, "density": density, "piece": piece, "limits": limits,
		"loads": RivenVolume.bearing_reactions(members, pairs, patches),
		"out": RivenVolume.overhangs(members, pairs, patches, corners, limits)}
	return _balance


## The load each piece carries besides its own weight, and where it acts.
func reactions(density: float) -> Dictionary:
	var solved := _balanced(density)
	var loads: PackedVector4Array = solved.loads
	var result := {}
	for n in loads.size():
		var id := ids[solved.piece[n]]
		var load := loads[n]
		if n >= ids.size() and load.w > 0.0:
			var other: Vector4 = result[id]
			var kg := load.w + other.w
			load = Vector4((load.x * load.w + other.x * other.w) / kg, (load.y * load.w + other.y * other.w) / kg,
				(load.z * load.w + other.z * other.w) / kg, kg)
		elif n >= ids.size():
			continue
		result[id] = load
	return result


## Pieces whose weight, with all they carry, lies more than a cell further
## beside their joints than they were built with. Each gives a box in every
## part that still stands, or none where all of it goes.
func tipping(density: float) -> Dictionary:
	var solved := _balanced(density)
	var out: PackedFloat32Array = solved.out
	var fallen := {}
	for n in out.size():
		var i: int = solved.piece[n]
		if out[n] > solved.limits[n] and not _removed.has(ids[i]):
			fallen.get_or_add(ids[i], PackedInt32Array()).append(n)
	var result := {}
	for id: String in fallen:
		var hold: Array[AABB] = []
		var split := _bodies(id)
		var count: int = split.bodies.size() if split else 1
		if fallen[id].size() < count:
			var n := ids.size()
			for i in count:
				# The first body keeps the place of the piece.
				var node: int = _index[id] if i == 0 else solved.piece.find(_index[id], n)
				n = maxi(n, node + 1)
				if not fallen[id].has(node):
					hold.append(split.bodies[i].cell)
			hold.append_array(split.details)
		result[id] = hold
	return result


## Take the joints from under these pieces for the next preview, which then
## gives them with all that rests on them alone. A changed contact ends it.
func let_go(pieces: Array[String]) -> Array:
	var gone := {}
	for id in pieces:
		gone[id] = true
	_let_go = {"revision": _revision, "ids": gone}
	var links := _surviving_links_for(_relative_masses, {}, gone)
	return _groups_from(_relative_masses, _removed, links, _waves_for(links, _removed))


## Snapshot two individual seats and the weight carried by this span.
## Loads on adjacent spans sharing the same pier belong to other joints.
func span_inputs(id: String, density: float) -> Dictionary:
	if not _index.has(id) or _removed.has(id) or not is_finite(density) or density <= 0.0:
		return {}
	var at: int = _index[id]
	var beds := PackedVector4Array()
	var supports := PackedStringArray()
	var materials := PackedInt32Array()
	for link in _by_piece.get(id, []):
		var edge := _links[link]
		if edge.to != at or edge.patches.is_empty():
			continue
		if edge.patches.size() != 1:
			return {}
		var patch: Dictionary = edge.patches[0]
		var p: Vector3 = patch.centroid
		beds.append(Vector4(p.x, p.y, p.z, patch.area))
		supports.append(ids[edge.from])
		materials.append(patch.from_material)
	if beds.size() != 2 or supports[0] == supports[1]:
		return {}
	var imposed := reactions(density)
	if not imposed.has(id):
		return {}
	var center: Vector3 = _states[id][3]
	var own := Vector4(center.x, center.y, center.z, _relative_masses[at] * density)
	return {"revision": _revision, "supports": supports, "seats": beds,
		"materials": Vector2i(materials[0], materials[1]),
		"loads": PackedVector4Array([own, imposed[id]])}


func span_reactions(inputs: Dictionary, moving: Vector4) -> Dictionary:
	if inputs.get("revision") != _revision:
		return {}
	var loads: PackedVector4Array = inputs.loads.duplicate()
	loads.append(moving)
	return RivenVolume.span_reactions(inputs.seats, inputs.materials, loads)


func carried(density: float) -> Dictionary:
	var result := reactions(density)
	for id in result:
		result[id] = result[id].w
	return result


func _removed_indices(gone: Dictionary) -> PackedInt32Array:
	var removed := PackedInt32Array()
	for id in gone:
		removed.append(_index[id])
	return removed


func _waves_for(links: PackedInt32Array, gone: Dictionary) -> Array:
	return RivenVolume.support_waves(ids.size(), foundations, links, _removed_indices(gone))


func waves() -> Array:
	return _waves_for(_surviving_links(), _removed)


func newly_unsupported() -> Array[String]:
	var queue: Array[String] = []
	for wave: PackedInt32Array in waves():
		for i in wave:
			queue.append(ids[i])
		if not queue.is_empty():
			break
	return queue


# Potential descendants use the authored links, including presently
# broken ones. A pending repair can restore one of those links.
func affected_by(root: String) -> Dictionary:
	var found := {root: true}
	var queue: Array[String] = [root]
	var i := 0
	while i < queue.size():
		var id := queue[i]
		i += 1
		for link in _by_piece.get(id, []):
			var edge: Dictionary = _links[link]
			var child := ids[edge.to]
			if edge.from == _index[id] and not found.has(child):
				found[child] = true
				queue.append(child)
	return found


# Merge intersecting closures transitively. Two severed bridge piers
# that could both decide the fate of a span must publish together.
func release_sets(roots: Array) -> Array:
	var sets := []
	for id: String in roots:
		var affected := affected_by(id)
		var merged: Array[String] = [id]
		for index in range(sets.size() - 1, -1, -1):
			var other: Dictionary = sets[index]
			for key in other.affected:
				if affected.has(key):
					affected.merge(other.affected)
					merged.append_array(other.roots)
					sets.remove_at(index)
					break
		sets.append({"affected": affected, "roots": merged})
	return sets


## Connected components across all unsupported waves, following surviving
## links in either direction. A gone actor never joins two falling islands.
func unsupported_groups() -> Array:
	var links := _surviving_links()
	return _groups_from(_relative_masses, _removed, links, _waves_for(links, _removed))


func _groups_from(masses: PackedFloat32Array, removed: Dictionary, links: PackedInt32Array,
		schedule: Array) -> Array:
	var remaining := {}
	var adjacent := {}
	for wave: PackedInt32Array in schedule:
		for i in wave:
			if masses[i] > 0 and not removed.has(ids[i]):
				remaining[i] = true
				adjacent[i] = []
	for i in range(0, links.size(), 2):
		var from := links[i]
		var to := links[i + 1]
		if remaining.has(from) and remaining.has(to):
			adjacent[from].append(to)
			adjacent[to].append(from)
	var groups: Array = []
	for component in _components(ids.size(), remaining, adjacent):
		var group: Array[String] = []
		for member in component:
			group.append(ids[member])
		groups.append(group)
	return groups


func _components(count: int, remaining: Dictionary, adjacent: Dictionary) -> Array:
	var groups: Array = []
	for i in count:
		if not remaining.erase(i):
			continue
		var queue: Array[int] = [i]
		var next := 0
		while next < queue.size():
			for neighbour in adjacent[queue[next]]:
				if remaining.erase(neighbour):
					queue.append(neighbour)
			next += 1
		queue.sort()
		groups.append(queue)
	return groups


## Gravity-only detached children form a compound only across a real
## surviving structural joint. Different islands within one source stay
## independent, and struck fragments retain their individual activation.
func body_groups(batches: Dictionary) -> Array:
	var bodies: Array[Body] = []
	var jobs: Array[Dictionary] = []
	var by_id := {}
	var remaining := {}
	var adjacent := {}
	for id in ids:
		if not batches.has(id):
			continue
		var batch = batches[id]
		var members: Array[int] = []
		for i in batch.bodies.size():
			var body: Body = batch.bodies[i]
			batch.jobs[i].erase("joints")
			if (batch.jobs[i].get("impact_hull", false) or not is_instance_valid(body)
					or not body.volume or body.volume.solid_count() == 0):
				continue
			var n := bodies.size()
			bodies.append(body)
			jobs.append(batch.jobs[i])
			members.append(n)
			remaining[n] = true
			adjacent[n] = []
		by_id[id] = members
	for edge in _links:
		var from_id := ids[edge.from]
		var to_id := ids[edge.to]
		if not by_id.has(from_id) or not by_id.has(to_id) or not edge.region.has_volume():
			continue
		for a in by_id[from_id]:
			for b in by_id[to_id]:
				var first := bodies[a]
				var second := bodies[b]
				if _bonded(first, second, edge):
					adjacent[a].append(b)
					adjacent[b].append(a)
	var groups: Array = []
	for component in _components(bodies.size(), remaining, adjacent):
		if component.size() < 2:
			continue
		var group: Array[Body] = []
		for member in component:
			group.append(bodies[member])
		# Each measured bond occurs once in local member order. A source
		# can own several islands with the same authored ID.
		var slots := {}
		for i in component.size():
			slots[component[i]] = i
		for member in component:
			var joints := PackedInt32Array()
			for other in adjacent[member]:
				if other > member and not joints.has(slots[other]):
					joints.append(slots[other])
			joints.sort()
			jobs[member].joints = joints
		groups.append(group)
	return groups


func _bonded(first: Body, second: Body, edge: Dictionary) -> bool:
	var from: Array = _cold[first.source_id]
	var to: Array = _cold[second.source_id]
	var patches: Variant = edge.original
	if not (first.volume.matches_source() and second.volume.matches_source()
			and first.global_transform.is_equal_approx(from[1])
			and second.global_transform.is_equal_approx(to[1])):
		patches = first.volume.measure_contact(second.volume, first.global_transform,
			second.global_transform, Vector2i(from[2], to[2]), edge.region, CONTACT_PITCH)
	if patches == null or patches.is_empty():
		return false
	var area := 0.0
	var bearing := 0.0
	for patch in patches:
		area += patch.area
		bearing += patch.area * absf(patch.normal.y)
	# A platform resting against the side of another material can
	# slide away. Axial contacts can still transmit its weight.
	if from[2] != to[2] and bearing < 0.5 * area:
		return false
	if foundations.has(edge.from):
		var bed := maxf(_footprint[first.source_id], _footprint[second.source_id])
		return bearing >= BED_COVERAGE * bed
	return true


func unsupported_ids() -> Array[String]:
	var result: Array[String] = []
	for group in unsupported_groups():
		result.append_array(group)
	return result


## The pose and the relative mass a piece was built with.
func built_as(id: String) -> Array:
	return [_cold[id][1], _original[_index[id]]] if _index.has(id) else []


func is_gone(id: String) -> bool:
	return _removed.has(id)
