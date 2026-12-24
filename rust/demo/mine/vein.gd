extends StaticBody3D
## Padded colour volume in 20 cm cells. The first six colours are barren rock.
const STEP := .20
const SIZE := Vector3i(28,15,13)
const CHANNEL := VoxelBuffer.CHANNEL_COLOR
const GOLD := 7
const COLORS := ["00000000","383242","514355","544852","71606a","635770","493d50",
	"ffc142","ff9326","ffe798","ffc25a"]
var cells := VoxelBuffer.new()
var mesher := VoxelMesherCubes.new()
var surface := MeshInstance3D.new()
var collider := CollisionShape3D.new()
var initial := 0
var collected := 0
var mined := 0
var journal: RivenEditJournal
var _reads := PackedInt32Array()


func _ready() -> void:
	var palette := VoxelColorPalette.new()
	for i in COLORS.size():
		palette.set_color(i,Color(COLORS[i]))
	mesher.set_palette(palette)
	mesher.set_color_mode(VoxelMesherCubes.COLOR_MESHER_PALETTE)
	var finish := ShaderMaterial.new()
	finish.shader = preload("res://mine/vein.gdshader")
	surface.material_override = finish
	surface.scale = Vector3.ONE*STEP
	collider.scale = Vector3.ONE*STEP
	add_child(surface)
	add_child(collider)
	cells.create(SIZE.x+2,SIZE.y+2,SIZE.z+2)
	if "--edit-journal" in OS.get_cmdline_user_args():
		journal = RivenEditJournal.new()
		# This bounded object uses buffer coordinates, including its halo.
		for x in ceili((SIZE.x+2)/16.):
			for y in ceili((SIZE.y+2)/16.):
				for z in ceili((SIZE.z+2)/16.):
					_reads.append_array(PackedInt32Array([x,y,z,3]))
	var rng := RandomNumberGenerator.new()
	rng.seed = 733
	for x in SIZE.x:
		for y in SIZE.y:
			var depth := clampi(roundi(11.+sin(x*.58)+cos(y*.71+x*.41))+rng.randi_range(-1,1),7,SIZE.z)
			for z in depth:
				var seam := 7.+.23*(x-14)+1.4*sin(x*.49+z*.31)
				var branch := 11.-(x-10)*.6+cos(z*.6)
				var gold := absf(y-seam)<1.9 or (x>=9 and absf(y-branch)<1.2)
				var id := rng.randi_range(GOLD,10) if gold else rng.randi_range(1,GOLD-1)
				cells.set_voxel(id,x+1,y+1,z+1,CHANNEL)
				initial += int(gold)
	_rebuild()


func _rebuild() -> void:
	# Both resources come from the same CPU triangles, including after the last cut.
	var ticket := journal.request(0,_reads) if journal else 0
	var pair := mesher.build_mesh_with_collision(cells)
	if journal and not journal.accept(0,ticket):
		return
	surface.mesh = pair.get("mesh")
	collider.shape = pair.get("shape")


func extract(hit: Vector3, normal: Vector3) -> int:
	# Round just inside the struck face. A stale hit in air cannot credit ore.
	var p := Vector3i((to_local(hit-normal*.02)/STEP).floor())
	if p.clamp(Vector3i.ZERO,SIZE-Vector3i.ONE)!=p:
		return 0
	p += Vector3i.ONE
	if cells.get_voxel(p.x,p.y,p.z,CHANNEL)==0:
		return 0
	var removed := 0
	var gold := 0
	var edits := PackedInt32Array()
	for x in range(maxi(1,p.x-2),mini(SIZE.x,p.x+2)+1):
		for y in range(maxi(1,p.y-2),mini(SIZE.y,p.y+2)+1):
			for z in range(maxi(1,p.z-2),mini(SIZE.z,p.z+2)+1):
				if Vector3i(x,y,z).distance_squared_to(p)>6:
					continue
				var id := cells.get_voxel(x,y,z,CHANNEL)
				if id>0:
					gold += int(id>=GOLD)
					removed += 1
					if journal:
						edits.append_array(PackedInt32Array([x,y,z,id,0]))
					else:
						cells.set_voxel(0,x,y,z,CHANNEL)
	if journal and journal.apply_palette(cells,Vector3i.ZERO,Engine.get_physics_frames(),edits)!=removed:
		push_error("Rejected vein transaction")
		return 0
	collected += gold
	mined += removed
	_rebuild()
	return removed


func remaining() -> int:
	var count := 0
	for x in range(1,SIZE.x+1):
		for y in range(1,SIZE.y+1):
			for z in range(1,SIZE.z+1):
				count += int(cells.get_voxel(x,y,z,CHANNEL)>=GOLD)
	return count
