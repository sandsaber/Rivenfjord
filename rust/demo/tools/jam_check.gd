extends SceneTree
## Hold a fully submerged jam at equal head before restoring the pressure drop.
const Rack = preload("res://mine/debris_rack.gd")
const DT := 1./60.


func _initialize() -> void:
	var rack := Rack.new()
	var balanced := 8.*Rack.pressure(2.,2.,1.4)
	var high := 8.*Rack.pressure(1.2,.35,1.4)
	var low := 8.*Rack.pressure(.52,.35,1.4)
	if balanced!=0. or high<=rack.limit or low>=rack.limit or Rack.pressure(.35,1.2,1.4)>=0.:
		quit(1)
		return
	for i in 1800:
		if rack.overloaded(high,false,DT) or rack.overloaded(low,true,DT):
			quit(1)
			return
	if rack.overloaded(high,true,DT):
		quit(1)
		return
	for i in 1800:
		if rack.overloaded(balanced,true,DT):
			quit(1)
			return
	for i in 60:
		if rack.overloaded(high,true,DT):
			print("JAM CHECK PASS: only sustained pressure with contact released the pins")
			quit(0)
			return
	quit(1)
