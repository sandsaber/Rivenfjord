extends "res://addons/rivenfjord/destructible.gd"

const Lodge = preload("res://cabin/lodge.gd")
const SIZE := Vector3i(72, 60, 66)
const GROUND := Vector3(0, 12, 0)
const OFFSET := Vector3i(36, 5, 33)


func setup(saved: Dictionary) -> void:
	var buffer := VoxelBuffer.new()
	var padded_size := SIZE + 2 * PADDING
	buffer.create(padded_size.x, padded_size.y, padded_size.z)
	Lodge.new().build(buffer, OFFSET + PADDING)
	var pane := StandardMaterial3D.new()
	pane.albedo_color = Color("ffc362")
	pane.emission_enabled = true
	pane.emission = Color("ffac38")
	pane.emission_energy_multiplier = 1.15
	_mesher.transparent_material = pane
	_install_grid(buffer, SIZE, OFFSET, GROUND, Lodge.PITCH, Lodge.palette(), Lodge.TIMBER, saved, 2)
	_body.name = "CabinWalls"


func chimney_intact() -> bool:
	return _buffer.get_voxel_v(OFFSET + PADDING + Vector3i(-14, 50, -15), CHANNEL) != 0
