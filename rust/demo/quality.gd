extends RefCounted
## What the demo asks of a machine, by what the machine has. A profile is one
## row of `TERRAIN`, `FLORA` and `RENDER`: `high` is what the demo asked of
## every machine until now, and `low` and `medium` ask for less, `low` less
## than `medium` in the flora and in the viewport and the same terrain, which
## has one step down and no second without the edge of the world in sight.
## `classify` picks the profile of a machine from the threads it gives the
## process, its memory and its video adapter. The threads are those of
## `VoxelEngine.get_hardware_threads()`, which has the CPU affinity mask and
## the quota of the cgroup in account: `OS.get_processor_count()` counts every
## thread of the machine, also in a container with a quota of one. Where the
## profiles meet are starting numbers, to be set by measurements on machines.

const PROFILES := ["low", "medium", "high"]
## What is asked for when the machine is to choose, and the argument it follows.
const AUTO := "auto"
const ARGUMENT := "--profile="

## The least a level of detail takes: one chunk of distance. The core rounds a
## distance down to chunks of 16 voxels and takes one where fewer are given,
## so 24, 16 and 0 all stream the same.
const ONE_CHUNK := 24

## What a profile asks of the terrain and of its viewer. Distances are in
## voxels. `lod_distance` is the distance of the finest level and
## `secondary_lod_distance` what each coarser one adds; at `ONE_CHUNK` every
## level takes one chunk, the least it can, so the count of levels is what
## decides how much terrain streams. The view distance of the viewer only ever
## widens the last level, and only beyond one of its chunks: 192 is below the
## 256 of the last level of `high` and 128 is the chunk of the last level of
## `low` and `medium`, so neither widens anything. That last level of `high`
## spans the chunk of the viewer and up to two more on a side, 256 voxels
## each: the terrain reaches 256 to 512 voxels each way. The last level of
## `low` and `medium` has chunks of 128 and the terrain reaches 128 to 256.
## Three levels would end it 128 to 192 voxels from the viewer, where the fog
## of the demo is open (it closes at 342), so no profile has them. A collider
## is the dear part of publishing a block, and `collision_lod_count` is the
## number of levels, from LOD 0 up, that have one.
const TERRAIN := {
	"low": {"lod_count": 4, "lod_distance": ONE_CHUNK, "secondary_lod_distance": ONE_CHUNK,
		"view_distance": 128, "collision_lod_count": 1},
	"medium": {"lod_count": 4, "lod_distance": ONE_CHUNK, "secondary_lod_distance": ONE_CHUNK,
		"view_distance": 128, "collision_lod_count": 1},
	"high": {"lod_count": 5, "lod_distance": ONE_CHUNK, "secondary_lod_distance": ONE_CHUNK,
		"view_distance": 192, "collision_lod_count": 2},
}
const VERTICAL_RATIO := .4

## The share of the flora a profile asks for, of the plants in a cell and of
## the range around the viewer they stand in. The foliage shrinks away with
## the range, so that a cell appears beyond it, already empty.
const FLORA := {"low": 0.35, "medium": 0.6, "high": 1.0}

## What a profile asks of the viewport: the scale it renders 3D at, below one
## a smaller image stretched to the window, and whether it smooths the edges
## in screen space afterwards, a pass over every pixel of the frame. The time
## of a frame grows with its pixels, so `low` asks for the scale of 0.75 and
## no pass.
const RENDER := {
	"low": {"scale_3d": 0.75, "screen_space_aa": Viewport.SCREEN_SPACE_AA_DISABLED},
	"medium": {"scale_3d": 1.0, "screen_space_aa": Viewport.SCREEN_SPACE_AA_FXAA},
	"high": {"scale_3d": 1.0, "screen_space_aa": Viewport.SCREEN_SPACE_AA_FXAA},
}

## The threads a machine has to give the process to be a profile above `low`,
## and the memory it has to have, in MiB. A machine is the highest profile
## whose threads and memory it has, and no more than its adapter allows. A
## memory of zero is not known, and says nothing.
const THREADS := {"medium": 5, "high": 16}
const MEMORY_MB := {"medium": 4096, "high": 8192}

## The name of a software rasterizer makes a machine `low`, whatever else it
## has, and the name of an adapter on the die of a processor no more than
## `medium`. The empty name of a process without a renderer says nothing.
const SOFTWARE := ["llvmpipe", "lavapipe", "swiftshader", "softpipe", "basic render"]
const ON_THE_DIE := ["intel", "mali", "adreno", "apple", "radeon(tm)", "radeon(r)", "powervr"]

## Adapters on the die a frame of `high` was measured on: 6.3 to 7.6 ms of GPU
## time in 1920x1080. They are `high` whatever the other two say. Metal adds
## the family to the name: `Apple M4 Pro (Apple9)`.
const MEASURED_HIGH := ["apple m4 pro"]

const MIB := 1048576.0


## What this machine gives the process, and how its adapter calls itself.
static func machine() -> Dictionary:
	var memory: Dictionary = OS.get_memory_info()
	return {"threads": VoxelEngine.get_hardware_threads(),
		"memory_mb": float(memory.get("physical", 0)) / MIB,
		"adapter": RenderingServer.get_video_adapter_name()}


## The same as a line of `key=value`, for a log.
static func describe() -> String:
	var facts := machine()
	return "threads=%d memory_mb=%.0f adapter=[%s]" % [facts.threads, facts.memory_mb, facts.adapter]


## The profile of a machine with `threads` threads for the process,
## `memory_mb` MiB of memory and the video adapter `adapter_name`.
static func classify(threads: int, memory_mb: float, adapter_name: String) -> String:
	for name: String in MEASURED_HIGH:
		if adapter_name.to_lower().begins_with(name):
			return "high"
	var rank := _met(threads, THREADS)
	if memory_mb > 0:
		rank = mini(rank, _met(memory_mb, MEMORY_MB))
	return PROFILES[mini(rank, _adapter(adapter_name))]


## The highest profile whose need of `value` is met. `needs` has what each
## profile above `low` needs.
static func _met(value: float, needs: Dictionary) -> int:
	var rank := 0
	for index in range(1, PROFILES.size()):
		if value < float(needs[PROFILES[index]]):
			break
		rank = index
	return rank


static func _adapter(adapter_name: String) -> int:
	var adapter := adapter_name.to_lower()
	for word in SOFTWARE:
		if adapter.contains(word):
			return 0
	for word in ON_THE_DIE:
		if adapter.contains(word):
			return 1
	return PROFILES.size() - 1


# Only the tested device and GPU pair bypass the generic integrated GPU cap.
static func _mobile_high(model: String, adapter: String) -> bool:
	return model.to_upper() == "SM-S948B" and adapter.to_lower().contains("adreno") and adapter.contains("840")


# All scenes share desktop classification and the tested Android overrides.
static func castle_profile(choice: String, android: bool, model: String, adapter: String) -> String:
	if choice != AUTO:
		return choice
	if android:
		return "high" if _mobile_high(model, adapter) else "low"
	var facts := machine()
	return classify(int(facts.threads), float(facts.memory_mb), adapter)


## The profile this machine picks for itself.
static func automatic() -> String:
	var android := OS.has_feature("android")
	return castle_profile(AUTO, android, OS.get_model_name() if android else "",
		RenderingServer.get_video_adapter_name())


## What the command line asks for: the last `--profile=` among `args`, or
## `auto`.
static func from_arguments(args: PackedStringArray) -> String:
	var choice := AUTO
	for arg in args:
		if arg.begins_with(ARGUMENT):
			choice = arg.trim_prefix(ARGUMENT)
	return choice


## Whether `choice` is a profile or `auto`.
static func is_choice(choice: String) -> bool:
	return choice == AUTO or PROFILES.has(choice)


## The profile to apply for a choice: the profile itself, or for `auto` the
## one this machine picks.
static func resolve(choice: String) -> String:
	return automatic() if choice == AUTO else choice


## Gives the terrain, its viewer and the viewport what `profile` asks. The
## flora has its share given to `setup`. Called before the terrain enters the
## tree: its count of levels cannot change after that.
static func apply(profile: String, terrain: VoxelLodTerrain, viewer: VoxelViewer,
		viewport: Viewport) -> void:
	if not TERRAIN.has(profile):
		push_error("quality: %s is not one of %s" % [profile, ", ".join(PROFILES)])
		return
	var row: Dictionary = TERRAIN[profile]
	terrain.set_lod_count(int(row.lod_count))
	terrain.set_lod_distance(float(row.lod_distance))
	terrain.set_secondary_lod_distance(float(row.secondary_lod_distance))
	terrain.set_collision_lod_count(int(row.collision_lod_count))
	viewer.view_distance = int(row.view_distance)
	viewer.view_distance_vertical_ratio = VERTICAL_RATIO
	var render: Dictionary = RENDER[profile]
	viewport.scaling_3d_scale = float(render.scale_3d)
	viewport.screen_space_aa = int(render.screen_space_aa)
