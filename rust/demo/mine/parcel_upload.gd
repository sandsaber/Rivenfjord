extends RefCounted
## One 3D transform and four custom floats per live instance.
const STRIDE := 16
var full := false
# Only the render thread writes these counters. The lab reads them after a fence.
var written := 0
var writes := 0
var fallbacks := 0


func submit(batch: MultiMesh, transforms: PackedFloat32Array) -> void:
	var count := transforms.size()/STRIDE
	if count>0 or full:
		if full:
			transforms.resize(batch.instance_count*STRIDE)
		# Retain the resource until the queued write completes. The renderer
		# owns its buffer and can replace it between frames.
		RenderingServer.call_on_render_thread(_write.bind(batch,transforms,batch.instance_count))
	batch.visible_instance_count = count


func _write(batch: MultiMesh, transforms: PackedFloat32Array, capacity: int) -> void:
	var mesh := batch.get_rid()
	var rd := RenderingServer.get_rendering_device()
	if rd:
		var buffer := RenderingServer.multimesh_get_buffer_rd_rid(mesh)
		if buffer.is_valid():
			var data := transforms.to_byte_array()
			if rd.buffer_update(buffer,0,data.size(),data)==OK:
				written += data.size()
				writes += 1
				return
	# Compatibility renderers require an exact capacity-sized array.
	transforms.resize(capacity*STRIDE)
	RenderingServer.multimesh_set_buffer(mesh,transforms)
	fallbacks += 1
