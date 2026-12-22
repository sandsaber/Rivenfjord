extends SceneTree
## The lane fixture uses real Jolt contacts. Synthetic wall requests isolate
## admission order, replacement, asynchronous publication and pool reuse.
const Probe = preload("res://tools/chip_probe.gd")
const Pool = preload("res://addons/rivenfjord/debris.gd")
var failed := false


class Wall extends Node:
	var debris_source_id: String
	var debris_pool: Pool
	var max_fragments := 1
	var busy := false
	var accepts := true

	func is_busy() -> bool:
		return busy

	func collide(_p, _dir, _mass, _speed, _radius, _pieces, _depth) -> bool:
		return accepts


func _initialize() -> void:
	_run.call_deferred()


func _check(ok: bool, label: String) -> void:
	if not ok:
		failed = true
		push_error(label)


func _wall(pool: Pool, id: String) -> Wall:
	var wall := Wall.new()
	wall.debris_pool = pool
	wall.debris_source_id = id
	pool.add_child(wall)
	return wall


func _body(pool: Pool, id: String) -> Pool.Body:
	var body := pool._take_body({"source_id":id, "remaining":0, "palette":{}, "paint":1, "pose":Transform3D.IDENTITY})
	body.mass = 200
	body.volume = RivenVolume.new()
	body.arm(0, false, 1)
	pool._active.append(body)
	return body


func _rank(reverse: bool) -> void:
	var pool := Pool.new()
	pool.control_contacts = true
	pool.chain_depth = 1
	pool.contact_log = Pool.ContactLog.new()
	root.add_child(pool)
	var order := range(9)
	if reverse:
		order.reverse()
	var targets := {}
	for i in order:
		var wall := _wall(pool, str(i))
		targets[wall.get_instance_id()] = wall
		pool.queue_contact(_body(pool, "source" + str(i)), wall, Vector3.ZERO, Vector3.UP, 5 if i == 0 else 10)
	var seen := []
	while not pool._contacts.is_empty():
		pool._dispatch_contact()
		if pool._pending_hit.is_empty():
			_check(false, "Missing winner")
			break
		seen.append(pool._pending_hit.destination)
		pool.contact_published(targets[pool._pending_hit.id])
	_check(seen == ["1","2","3","4","5","6","7","8"], "Unstable eight-target queue")
	_check(pool.contact_log.counts.get("actor_candidate") == 9 and pool.stats().secondary_hits == 8,
		"Missing or double-charged candidate")
	for body in pool.members():
		_check(body.spent == (body.source_id != "source0"), "Rejected body spent its hit")
	pool.free()


func _lifecycle() -> void:
	var pool := Pool.new()
	pool.control_contacts = true
	pool.chain_depth = 1
	pool.contact_log = Pool.ContactLog.new()
	root.add_child(pool)
	var a := _body(pool, "a")
	var b := _body(pool, "b")
	var wall := _wall(pool, "wall")
	wall.busy = true
	pool.queue_contact(a, wall, Vector3.ZERO, Vector3.UP, 10)
	pool._dispatch_contact()
	_check(not a.spent and not pool.is_busy(), "Busy target spent the hit")
	wall.busy = false
	wall.accepts = false
	pool.queue_contact(a, wall, Vector3.ZERO, Vector3.UP, 10)
	pool._dispatch_contact()
	_check(not a.spent and pool.available_count() == pool.max_bodies - 2, "Refusal leaked slots")
	wall.accepts = true
	pool.queue_contact(a, wall, Vector3.ZERO, Vector3.UP, 10)
	pool.queue_contact(b, wall, Vector3.ZERO, Vector3.UP, 12)
	var floor_body := StaticBody3D.new()
	pool.add_child(floor_body)
	pool.surface_hit = func(_hit, _energy): return true
	pool.queue_collision(b, floor_body, 0, Vector3.ZERO, Vector3.UP, 80)
	pool._dispatch_contact()
	pool._dispatch_collision()
	_check(not a.spent and b.spent and pool.stats().secondary_hits == 0, "Competing contact spent twice")
	pool._retire(b, "clear")
	var reused := _body(pool, "new")
	pool.contact_published(wall)
	_check(reused == b and not reused.spent and pool.stats().secondary_hits == 1, "Publication charged a reused body")
	pool.queue_contact(a, wall, Vector3.ZERO, Vector3.UP, 11)
	var old_volume = a.volume
	pool._retire(a, "clear")
	var replacement := _body(pool, "a")
	replacement.volume = old_volume
	pool._dispatch_contact()
	_check(not replacement.spent and not pool.is_busy(), "A stale request crossed a pool lease")
	pool.free()


func _run() -> void:
	_rank(false)
	_rank(true)
	_lifecycle()
	for filtered in [false, true]:
		var data := await Probe.run(self, filtered)
		print("CHIPS ", filtered, " ", data)
		_check(not data.is_empty() and data.hull and data.clean and data.picked == 6 \
			and data.crossed == [filtered, false, false] and data.exceptions == int(filtered), "Pair filter leaked")
	if not failed:
		print("CONTACT PASS")
	quit(int(failed))
