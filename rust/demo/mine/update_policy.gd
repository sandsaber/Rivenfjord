extends RefCounted
## Choose comparison paths once at scene setup. Keep graphics quality,
## material rules, saved state and the simulation clock independent.
var prefetch := true
var warm_shapes := true
var dense_steps := false
var parcels := true
var group_parcels := true
var adaptive_grid := false
var full_upload := false


func _init(args: PackedStringArray = OS.get_cmdline_user_args()) -> void:
	var reference := "--reference-updates" in args
	prefetch = not reference
	warm_shapes = not reference
	dense_steps = reference
	parcels = "--grid-water" not in args
	group_parcels = not reference and "--fixed-water" not in args
	adaptive_grid = "--adaptive-grid" in args
	full_upload = reference or "--full-upload" in args


func apply_to_drain(drain: Node3D) -> void:
	# A test scene can already have selected its control before setup.
	if not parcels:
		drain.hybrid.enabled = false
	if not group_parcels:
		drain.hybrid.adaptive = false
	if adaptive_grid:
		drain.adaptive_grid = true
	if full_upload:
		drain.hybrid.upload.full = true
