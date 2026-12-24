extends "res://mine/vein.gd"
## Reuse the ore brush. Only the five front layers seal the lake.
const FIRST := 9
var rows := PackedVector3Array()
var outlets := PackedVector2Array()


func _ready() -> void:
	var palette := VoxelColorPalette.new()
	for i in 6:
		palette.set_color(i+1,Color("303345").lightened(.045*i))
	mesher.set_palette(palette)
	mesher.set_color_mode(VoxelMesherCubes.COLOR_MESHER_PALETTE)
	var finish := StandardMaterial3D.new()
	finish.vertex_color_use_as_albedo = true
	finish.vertex_color_is_srgb = true
	surface.material_override = finish
	surface.scale = Vector3.ONE*STEP
	collider.scale = Vector3.ONE*STEP
	add_child(surface)
	add_child(collider)
	cells.create(SIZE.x+2,SIZE.y+2,SIZE.z+2)
	for x in range(1,SIZE.x+1):
		for y in range(1,SIZE.y+1):
			for z in range(FIRST,SIZE.z+1):
				cells.set_voxel(1+((x+y%2)/3+3*y+z+x*y)%6,x,y,z,CHANNEL)
	_rebuild()


func _rebuild() -> void:
	super()
	rows.clear()
	outlets.clear()
	for y in range(1,SIZE.y+1):
		var width := 0
		for x in range(1,SIZE.x+1):
			var open := true
			for z in range(FIRST,SIZE.z+1):
				if cells.get_voxel(x,y,z,CHANNEL)!=0:
					open = false
					break
			if open:
				width += 1
				outlets.append(Vector2((x-.5)*STEP+position.x,(y-.5)*STEP))
		if width>0:
			rows.append(Vector3((y-1)*STEP,width*STEP,STEP))
