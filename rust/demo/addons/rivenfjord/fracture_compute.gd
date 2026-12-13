@tool
extends RefCounted
## Optional synchronous editor/loading baker. Keep one instance for a batch
## on the main thread and call close() before unloading the tool.
const Template = preload("fracture_template.gd")
const MAX_POINTS := 65536
const MAX_TRIANGLES := 640
const MAX_PAIRS := 26127360
const GLSL := """
#version 450
layout(local_size_x = 64) in;
layout(set=0, binding=0, std430) readonly buffer Mesh { float vertices[]; };
layout(set=0, binding=1, std430) writeonly buffer Field { float cells[]; };
layout(push_constant, std430) uniform Params {
    vec4 origin_pitch;
    uvec4 size_faces;
} grid;

shared vec4 block_vertices[192];
vec3 vertex(uint i) {
    return vec3(vertices[i], vertices[i + 1u], vertices[i + 2u]);
}

float edge_distance2(vec3 p, vec3 a, vec3 b) {
    vec3 e = b - a;
    vec3 d = p - a;
    vec3 r = d - clamp(dot(d, e) / dot(e, e), 0.0, 1.0) * e;
    return dot(r, r);
}

float distance2(vec3 p, vec3 a, vec3 b, vec3 c) {
    vec3 ab = b - a, ac = c - a, ap = p - a;
    vec3 n = cross(ab, ac);
    float nn = dot(n, n);
    float v = dot(n, cross(ap, ac));
    float w = dot(n, cross(ab, ap));
    if (v >= 0.0 && w >= 0.0 && v + w <= nn) {
        float h = dot(n, ap);
        return (h * h) / nn;
    }
    return min(edge_distance2(p, a, b), min(edge_distance2(p, b, c), edge_distance2(p, c, a)));
}

// Half-open XZ projection. Preserve antisymmetry when two faces share an edge.
float edge(vec2 a, vec2 b) {
    precise float d = a.x * b.y - a.y * b.x;
    return d;
}
bool covered(float w, vec2 a, vec2 b, bool positive) {
    if (w == 0.0) return (a.y < b.y || (a.y == b.y && a.x > b.x)) == positive;
    return (w > 0.0) == positive;
}
int crossing(vec3 p, vec3 a, vec3 b, vec3 c) {
    vec2 pa = a.xz - p.xz, pb = b.xz - p.xz, pc = c.xz - p.xz;
    float u = edge(pb, pc), v = edge(pc, pa), w = edge(pa, pb);
    float area = u + v + w;
    bool positive = area > 0.0;
    if (area == 0.0 || !covered(u,b.xz,c.xz,positive) ||
            !covered(v,c.xz,a.xz,positive) || !covered(w,a.xz,b.xz,positive)) return 0;
    float y = (u * a.y + v * b.y + w * c.y) / area;
    return y <= p.y ? (positive ? 1 : -1) : 0;
}

void main() {
    uint index = gl_GlobalInvocationID.x, lane = gl_LocalInvocationID.x;
    uvec3 size = grid.size_faces.xyz;
    uint faces = grid.size_faces.w;
    uint count = size.x * size.y * size.z;
    // RivenVolume stores Y fastest, then X, then Z.
    uvec3 xyz = uvec3((index / size.y) % size.x, index % size.y, index / (size.y * size.x));
    precise vec3 p = grid.origin_pitch.xyz + vec3(xyz) * grid.origin_pitch.w;
    float nearest = 1e30;
    int winding = 0;
    for (uint base = 0u; base < faces; base += 64u) {
        uint n = min(faces - base, 64u);
        if (lane < n) {
            uint offset = (base + lane) * 9u;
            block_vertices[3u * lane] = vec4(vertex(offset), 0.0);
            block_vertices[3u * lane + 1u] = vec4(vertex(offset + 3u), 0.0);
            block_vertices[3u * lane + 2u] = vec4(vertex(offset + 6u), 0.0);
        }
        // Inactive lanes at the end must also reach both workgroup barriers.
        barrier();
        if (index < count) {
            for (uint i = 0u; i < 3u * n; i += 3u) {
                vec3 a = block_vertices[i].xyz, b = block_vertices[i + 1u].xyz;
                vec3 c = block_vertices[i + 2u].xyz;
                vec3 lo = min(a,min(b,c)), hi = max(a,max(b,c));
                vec3 gap = max(max(lo - p, p - hi), vec3(0.0));
                if (dot(gap,gap) < nearest) nearest = min(nearest, distance2(p,a,b,c));
                if (gap.x == 0.0 && gap.z == 0.0 && p.y >= lo.y)
                    winding += crossing(p,a,b,c);
            }
        }
        barrier();
    }
    if (index < count)
        cells[index] = (winding == 0 ? 1.0 : -1.0) * sqrt(nearest) / grid.origin_pitch.w;
}
"""

var _rd: RenderingDevice
var _shader: RID
var _pipeline: RID
var _positions: RID
var _field: RID
var _bindings: RID
var _input_capacity := 0
var _output_capacity := 0
var _owned: Array[RID] = []
var _stats := {}


static func scale_of(pose: Transform3D) -> Vector3:
	if not pose.is_finite():
		return Vector3.ZERO
	var size := pose.basis.get_scale().abs()
	if not size.is_finite() or size[size.min_axis_index()] < 0.000001:
		return Vector3.ZERO
	if pose.basis.determinant() < 0:
		size.x = -size.x
	var rotation := pose.basis * Basis.from_scale(Vector3.ONE / size)
	if not rotation.is_equal_approx(rotation.orthonormalized()):
		return Vector3.ZERO
	return size


## A rotated float32 basis can change a column length by a few ULPs. Use
## relative error per axis so small models and reflections stay distinct.
static func matches_scale(current: Vector3, baked: Vector3) -> bool:
	if not baked.is_finite():
		return false
	for axis in 3:
		if absf(baked[axis] - current[axis]) > absf(current[axis]) * 0.000001:
			return false
	return true


func available() -> bool:
	return DisplayServer.get_name() != "headless" and RenderingServer.get_rendering_device() != null \
			and RenderingServer.get_video_adapter_type() != RenderingDevice.DEVICE_TYPE_CPU


func stats() -> Dictionary:
	return _stats.duplicate()


func _release(keep: int) -> void:
	while _owned.size() > keep:
		_rd.free_rid(_owned.pop_back())


func close() -> void:
	if is_instance_valid(_rd):
		_release(0)
		_rd.free()
	_rd = null
	_input_capacity = 0
	_output_capacity = 0


func bake_resource(source: MeshInstance3D, pitch: float, margin: int = 0, adaptive: bool = true) -> Template:
	var start := Time.get_ticks_usec()
	_stats = {"backend": "failed", "reason": ""}
	if not is_instance_valid(source) or not source.is_inside_tree() or not source.mesh \
			or not ClassDB.class_exists("RivenVolume"):
		_stats.reason = "Baking requires RivenVolume and a live mesh source"
		return null
	var scale := scale_of(source.global_transform)
	if scale == Vector3.ZERO:
		_stats.reason = "The source transform is singular or sheared"
		return null
	var field = ClassDB.instantiate("RivenVolume")
	var complete := false
	if not available():
		_stats.reason = "Hardware RenderingDevice unavailable"
	elif not field.has_method("plan_gpu") or not field.has_method("finish_gpu"):
		_stats.reason = "Native GPU preparation unavailable"
	else:
		var plan: Dictionary = field.plan_gpu(source.mesh, scale, pitch, margin, adaptive)
		var planned := Time.get_ticks_usec()
		if plan.is_empty():
			_stats.reason = field.error_message()
		else:
			var values := sample(plan.positions, plan.origin, plan.pitch, plan.size)
			if not values.is_empty():
				var verify := Time.get_ticks_usec()
				complete = field.finish_gpu(values) and field.poll() == 1
				_stats.verify_us = Time.get_ticks_usec() - verify
				if not complete:
					_stats.reason = field.error_message()
		_stats.plan_us = planned - start
	if not complete:
		# Discard the unfinished native plan. CPU preparation must start clean.
		field = ClassDB.instantiate("RivenVolume")
		if not field.prepare(source.mesh, scale, pitch, margin, adaptive, false) or field.poll() != 1:
			_stats.backend = "failed"
			_stats.reason = field.error_message()
			return null
		_stats.cache_hit = field.stats().cache_hit
	var resource := Template.new()
	resource.data = field.prepared_data()
	if resource.data.is_empty():
		_stats.backend = "failed"
		_stats.reason = "Could not serialize the prepared grid"
		return null
	resource.pitch = pitch
	resource.margin = margin
	resource.adaptive = adaptive
	resource.baked_scale = scale
	_stats.backend = "gpu" if complete else "cpu"
	_stats.total_us = Time.get_ticks_usec() - start
	return resource


func _keep(rid: RID) -> RID:
	if rid.is_valid():
		_owned.append(rid)
	return rid


func _setup() -> bool:
	if _rd:
		return true
	var start := Time.get_ticks_usec()
	_rd = RenderingServer.create_local_rendering_device()
	_stats.device_us = Time.get_ticks_usec() - start
	if not _rd:
		_stats.reason = "Cannot create local RenderingDevice"
		return false
	start = Time.get_ticks_usec()
	var source := RDShaderSource.new()
	source.source_compute = GLSL
	var spirv := _rd.shader_compile_spirv_from_source(source, false)
	if not spirv or not spirv.compile_error_compute.is_empty():
		_stats.reason = spirv.compile_error_compute if spirv else "SPIR-V compilation unavailable"
		return false
	_shader = _keep(_rd.shader_create_from_spirv(spirv))
	if not _shader.is_valid():
		_stats.reason = "Shader creation failed"
		return false
	_pipeline = _keep(_rd.compute_pipeline_create(_shader))
	_stats.pipeline_us = Time.get_ticks_usec() - start
	if not _pipeline.is_valid() or not _rd.compute_pipeline_is_valid(_pipeline):
		_stats.reason = "Pipeline creation failed"
		return false
	return true


func _allocate(input_bytes: int, output_bytes: int) -> bool:
	if input_bytes <= _input_capacity and output_bytes <= _output_capacity:
		return true
	# Keep the shader and pipeline when growing a batch's buffers.
	_release(2)
	_input_capacity = maxi(_input_capacity, input_bytes)
	_output_capacity = maxi(_output_capacity, output_bytes)
	_positions = _keep(_rd.storage_buffer_create(_input_capacity))
	_field = _keep(_rd.storage_buffer_create(_output_capacity))
	if not _positions.is_valid() or not _field.is_valid():
		_stats.reason = "Buffer allocation failed"
		return false
	var uniforms: Array[RDUniform] = []
	for buffer in [_positions, _field]:
		var binding := RDUniform.new()
		binding.uniform_type = RenderingDevice.UNIFORM_TYPE_STORAGE_BUFFER
		binding.binding = uniforms.size()
		binding.add_id(buffer)
		uniforms.append(binding)
	_bindings = _keep(_rd.uniform_set_create(uniforms, _shader, 0))
	if not _bindings.is_valid() or not _rd.uniform_set_is_valid(_bindings):
		_stats.reason = "Uniform binding failed"
		return false
	return true


## Shared low-level kernel for the probe. Its result is provisional until
## RivenVolume.finish_gpu() validates it against the native source geometry.
func sample(positions: PackedVector3Array, origin: Vector3, pitch: float, size: Vector3i) -> PackedFloat32Array:
	_stats = {"backend": "failed", "reason": "", "device_us": 0, "pipeline_us": 0}
	if positions.is_empty() or positions.size() % 3 != 0 or positions.size() > 3 * MAX_TRIANGLES \
			or not origin.is_finite() or not is_finite(pitch) or pitch <= 0.0 \
			or size[size.min_axis_index()] <= 0 or size[size.max_axis_index()] > 512:
		_stats.reason = "Invalid or oversized compute input"
		return PackedFloat32Array()
	var triangles := floori(positions.size() / 3.0)
	var points := size.x * size.y * size.z
	if points > MAX_POINTS or points * triangles > MAX_PAIRS:
		_stats.reason = "Compute workload exceeds the sample or triangle-pair budget"
		return PackedFloat32Array()
	if not available():
		_stats.reason = "Hardware RenderingDevice unavailable"
		return PackedFloat32Array()
	if not _setup():
		close()
		return PackedFloat32Array()
	_stats.device = _rd.get_device_name()
	var start := Time.get_ticks_usec()
	if not _allocate(triangles * 36, points * 4):
		close()
		return PackedFloat32Array()
	var params := PackedByteArray()
	params.resize(32)
	for i in 3:
		params.encode_float(4 * i, origin[i])
		params.encode_u32(16 + 4 * i, size[i])
	params.encode_float(12, pitch)
	params.encode_u32(28, triangles)
	_stats.buffers_us = Time.get_ticks_usec() - start
	start = Time.get_ticks_usec()
	var bytes := positions.to_byte_array()
	if bytes.size() != triangles * 36 or _rd.buffer_update(_positions, 0, bytes.size(), bytes) != OK:
		_stats.reason = "Unexpected vertex stride or input upload failure"
		close()
		return PackedFloat32Array()
	var uploaded := Time.get_ticks_usec()
	var list := _rd.compute_list_begin()
	_rd.compute_list_bind_compute_pipeline(list, _pipeline)
	_rd.compute_list_bind_uniform_set(list, _bindings, 0)
	_rd.compute_list_set_push_constant(list, params, params.size())
	_rd.compute_list_dispatch(list, ceili(points / 64.0), 1, 1)
	_rd.compute_list_end()
	_rd.submit()
	_rd.sync()
	var synced := Time.get_ticks_usec()
	var result := _rd.buffer_get_data(_field, 0, points * 4).to_float32_array()
	var read := Time.get_ticks_usec()
	_stats.pack_upload_us = uploaded - start
	_stats.dispatch_sync_us = synced - uploaded
	_stats.readback_us = read - synced
	_stats.gpu_total_us = read - start
	if result.size() != points:
		_stats.reason = "Truncated compute result"
		close()
		return PackedFloat32Array()
	_stats.backend = "gpu"
	return result
