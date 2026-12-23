extends "res://tools/realtime_lab.gd"
## Same number of visible wedges and same starting velocities for each comparison.

func _experiment() -> String:
	return "groups"


func _sequence() -> Array:
	return ["loose","split","dust","medium","medium","dust","split","loose"]


func _admit(action: String) -> Dictionary:
	var mm := 85 if action=="medium" else 64
	var width := 512/mm
	# Reset feedback between fixed treatments. Only the clock is shared.
	budget = RivenDebrisBudget.new()
	var limit := mini(32*MIB,available_kib*64) if available_kib>0 else 8*MIB
	if saving or thermal>0 or budget.begin(16,0,0,limit,0).get("pitch_mm")!=64:
		return {}
	return {"action":action,"mode":{"loose":2,"split":3,"dust":4,"medium":3}[action],
		"pitch_mm":mm,"fragments":32*width*width*width}
