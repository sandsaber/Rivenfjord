extends "res://tools/scheduler_lab.gd"
## Opt-in comparison. The live server owns the 68 x 56 breach mask.
## Present one transparent front face per surviving cell on either path.
const SIDE := 68
const MODES := ["periodic", "disabled", "adaptive", "cached"]
var router := RivenSurfaceScheduler.new()
var mode := ""
var cells := PackedInt32Array()
var previous_mask := PackedByteArray()
var revision := 0
var pending_pick := {}
var last_draw := 0
var delay := 0
var host := 0
var counts := {"cpu":0,"upload":0,"resident":0,"kept":0,"switches":0,"probes":0,"host_us":0}


func _ready() -> void:
	# The gallery normally starts its own replay. Here the client owns the clock.
	actor.free()
	pool.free()
	castle.free()


func open_pane(source: MeshInstance3D, choice: String) -> bool:
	mode = choice
	if mode not in MODES or not router.configure_probes(mini(2,MODES.find(mode))):
		return false
	var glass := ShaderMaterial.new()
	glass.shader = Shader.new()
	glass.shader.code = """
shader_type spatial;
render_mode cull_disabled;
varying flat float face;
void vertex() { face = INSTANCE_CUSTOM.y; }
void fragment() {
	if (face != 5.0) { discard; }
	ALBEDO = vec3(0.28, 0.83, 0.98);
	ALPHA = 0.46;
	METALLIC = 0.24;
	ROUGHNESS = 0.14;
	EMISSION = vec3(0.035, 0.19, 0.28);
}
"""
	glass.render_priority = 1
	quad.material = glass
	if not await _open_pair(SIDE):
		return false
	var pose := source.global_transform * Transform3D(Basis.IDENTITY.scaled(Vector3.ONE/16.),Vector3(-2.125,-1.75,.03125))
	for rid in [instance,gpu_instance]:
		RenderingServer.instance_set_transform(rid,pose)
		RenderingServer.instance_geometry_set_cast_shadows_setting(rid,RenderingServer.SHADOW_CASTING_SETTING_OFF)
	cells.resize(SIDE*SIDE*SIDE)
	source.visible = false
	RenderingServer.frame_post_draw.connect(_completed)
	return true


func publish(mask: PackedByteArray) -> void:
	if not pending_pick.is_empty() or not report.errors.is_empty():
		_error("Outstanding or failed city pane build")
		return
	if revision == 0 or previous_mask != mask:
		if not mask.is_empty() and mask.size() != 476:
			_error("Invalid breach mask")
			return
		previous_mask = mask
		revision += 1
		for i in SIDE*56:
			var hole := not mask.is_empty() and (mask[i>>3] & (1<<(i&7))) != 0
			cells[(i%SIDE)*SIDE+i/SIDE] = 0 if hole else 1
	elif mode == "cached":
		counts.kept += 1
		return
	var started := Time.get_ticks_usec()
	pending_pick = router.request(revision,true,0,delay,0,TARGET_US,3)
	_build(pending_pick.path,cells)
	host = Time.get_ticks_usec()-started


func _completed() -> void:
	var now := Time.get_ticks_usec()
	if not pending_pick.is_empty():
		var pick := pending_pick
		pending_pick = {}
		delay = _ack() if pick.path!="cpu" else delay/2
		if not router.finish(pick.ticket,report.errors.is_empty(),host,now-last_draw if last_draw else 0):
			_error("Failed city pane publication")
		counts[pick.path] += 1
		counts.switches += int(pick.switched)
		counts.probes += int(pick.probe)
		counts.host_us += host
	last_draw = now


func close_pane() -> void:
	if not pending_pick.is_empty():
		await RenderingServer.frame_post_draw
	RenderingServer.frame_post_draw.disconnect(_completed)
	await _close_pair()
	counts.mode = mode
	counts.revisions = revision
	counts.errors = report.errors.size()
	print("CASTLE PANE ",JSON.stringify(counts))
