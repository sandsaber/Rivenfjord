extends Node3D
## First-person view model. The strike itself uses the camera ray.
const Art = preload("res://tools/town_art.gd")
const Works = preload("res://mine/works.gd")
var swing := 0.


func equip(works: Works) -> void:
	var a := Art.new()
	a.spar(Vector3(0,-.27,0),Vector3(0,.39,0),.037,Works.WOOD)
	for i in 8:
		a.box(Vector3(0,-.14+i*.018,0),Vector3(.046,.015,.046),Works.TAR)
	a.box(Vector3(0,.33,0),Vector3(.085,.074,.09),Works.IRON)
	a.box(Vector3(0,.38,0),Vector3(.051,.024,.051),Works.BRASS)
	for side in [-1,1]:
		var start := Vector3(0,.33,0)
		for j in 5:
			var end := Vector3(0,.33-.0035*(j+1)*(j+1),.05*(j+1)*side)
			a.spar(start,end,.055-.009*j,Works.STEEL if j>=3 else Works.IRON)
			start = end
	works._batch(a,self).cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	pose(0.)


func pose(dt: float) -> void:
	swing = maxf(0.,swing-dt)
	var reach := smoothstep(0.,.26,swing)
	position = Vector3(.48,-.5,-.69).lerp(Vector3(.17,-.37,-.78),reach)
	rotation = Vector3(-.24-reach*.64,-1.47+reach*.38,.02+reach*.32)
