extends RefCounted
## Optional replay observations. No scene objects or save data survive a callback.
const MAX_EVENTS := 4096
var origin := 0
var counts := {}
var events := []
var dropped := 0


func record(kind: String, result: String, hit: Dictionary) -> void:
	var key := kind + "_" + result
	counts[key] = counts.get(key, 0) + 1
	if events.size() >= MAX_EVENTS:
		dropped += 1
		return
	events.append([Engine.get_physics_frames() - origin, key, hit.source, hit.destination,
		hit.generation, hit.energy])


func report() -> Dictionary:
	return {"counts":counts, "events":events, "dropped":dropped}
