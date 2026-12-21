extends RefCounted
## Small, tileable albedo and relief maps made once at load. Each face uses
## metre UVs so the same resources work for the intact and remeshed surfaces.

const SIZE := 384
const TILE := 4.0
const IVORY := Color("f5dead")
const PINE := Color("b76e3e")
const TAR := Color("432929")
const BRASS := Color("e6a054")
const INK := Color("243141")
const RED := Color("d7432b")

const TYPES := {
	"granite": "stone", "pale": "stone", "brick": "brick", "render": "concrete",
	"cedar": "wood", "oak": "wood", "pine": "wood", "tar": "wood", "copper": "metal",
	"iron": "metal", "window": "glass"
}

var paint: Dictionary[String, StandardMaterial3D] = {}
var trim := StandardMaterial3D.new()
var flame := StandardMaterial3D.new()
var _rng := RandomNumberGenerator.new()


func _init() -> void:
	_rng.seed = 731
	_courses("granite", 8, 4)
	_courses("brick", 16, 8)
	_courses("cedar", 16, 1)
	_courses("copper", 12, 9)
	_rubble()
	# Triplanar coordinates stay in the shared model frame on a cropped
	# fragment. A long vertical grain and coarse aggregate distinguish the
	# exposed cores from the courses on the authored exterior.
	_tint("brick_core", Color("ba7151"), "rubble")
	_tint("concrete_core", Color("ada9a0"), "rubble")
	_tint("wood_core", Color("dfa369"), "rubble")
	paint.wood_core.uv1_scale = Vector3(.92, .075, .92)
	paint.wood_core.normal_scale = .34
	_tint("pale", Color("ffe6be"), "granite")
	_tint("render", Color("b3aba1"))
	_courses("oak", 18, 1)
	_tint("pine", Color("e3b682"), "cedar")
	_tint("tar", Color("734345"), "cedar")
	_tint("charred", Color("473c3b"), "cedar")
	paint.charred.roughness = 1.0
	_tint("iron", INK)
	_tint("window", Color("fed880"))
	paint.window.emission_enabled = true
	paint.window.emission = Color("ff9c36")
	paint.window.emission_energy_multiplier = .7
	paint.window.roughness = .16
	paint.copper.metallic = .23
	paint.copper.roughness = .52
	paint.iron.metallic = .48
	paint.iron.roughness = .42
	trim.vertex_color_use_as_albedo = true
	trim.vertex_color_is_srgb = true
	trim.roughness = .79
	flame.emission_enabled = true
	flame.emission = Color("ff9226")
	flame.emission_energy_multiplier = 4.0


func _rubble() -> void:
	# Separate, rough aggregate under the courses. Local triplanar mapping
	# keeps the broken faces continuous as the body rolls.
	var noise := FastNoiseLite.new()
	noise.seed = 731
	noise.frequency = 0.045
	noise.fractal_octaves = 5
	var stone := noise.get_seamless_image(192, 192)
	stone.convert(Image.FORMAT_RGB8)
	var relief := stone.duplicate() as Image
	relief.bump_map_to_normal_map(1.6)
	relief.generate_mipmaps(true)
	stone.adjust_bcs(1.23, 0.39, 1.0)
	stone.generate_mipmaps()
	_tint("rubble", Color("ddc5ad"))
	var mat := paint.rubble
	mat.uv1_triplanar = true
	mat.uv1_scale = Vector3.ONE * 0.24
	mat.albedo_texture = ImageTexture.create_from_image(stone)
	mat.normal_enabled = true
	mat.normal_texture = ImageTexture.create_from_image(relief)
	mat.normal_scale = 0.56
	mat.roughness = 0.98


func _tint(label: String, tint: Color, base := "") -> void:
	var mat := StandardMaterial3D.new() if base.is_empty() else paint[base].duplicate() as StandardMaterial3D
	mat.resource_name = label
	mat.albedo_color = tint
	paint[label] = mat


func _courses(label: String, rows: int, columns: int) -> void:
	var albedo := Image.create_empty(SIZE, SIZE, false, Image.FORMAT_RGB8)
	var relief := Image.create_empty(SIZE, SIZE, false, Image.FORMAT_L8)
	albedo.fill(Color("534542") if label in ["granite", "brick"] else Color("33232a"))
	relief.fill(Color(.25, .25, .25))
	var height := floori(float(SIZE) / rows)
	var width := floori(float(SIZE) / columns)
	for row in rows:
		var y := row * height
		var start := 0 if row % 2 == 0 else width >> 1
		var x := start
		for i in columns:
			var end := start + (i + 1) * width
			var stone := label == "granite"
			if stone and i < columns - 1:
				end += _rng.randi_range(-26, 26)
			var color: Color
			match label:
				"granite":
					color = Color("8c929a").lerp(Color("c3af98"), _rng.randf())
				"oak":
					color = Color("6b412c").lerp(Color("ac7343"), _rng.randf())
				"cedar":
					color = Color("ab3924").lerp(Color("e35726"), _rng.randf())
				"brick":
					color = Color("903728").lerp(Color("d06c43"), _rng.randf())
				_:
					color = Color("173947").lerp(Color("428383"), _rng.randf())
			if columns == 1:
				x = 0
				end = SIZE + 1
			var joint := 2 if stone else 1
			var rect := Rect2i(x, y, end - x - joint, height - joint)
			var depth := Color.WHITE * _rng.randf_range(.66, .88)
			_fill(albedo, rect, color.darkened(.17))
			_fill(albedo, rect.grow(-1), color)
			_fill(relief, rect, depth.darkened(.22))
			_fill(relief, rect.grow(-1), depth)
			_fill(albedo, Rect2i(x, y, rect.size.x, 1), color.lightened(.20))
			for j in (48 if stone else 36 if columns == 1 else 6):
				var fleck := Rect2i(
					_rng.randi_range(x + 1, end - joint - 2),
					_rng.randi_range(y + 1, y + height - joint - 2),
					_rng.randi_range(2, 98 if columns == 1 else 11), _rng.randi_range(1, 4 if stone else 1))
				var stain := _rng.randf_range(-.11, .13)
				_fill(albedo, fleck, color.darkened(stain))
				_fill(relief, fleck, depth.darkened(stain * .52))
			x = end
	relief.bump_map_to_normal_map(1.7)
	relief.generate_mipmaps(true)
	albedo.generate_mipmaps()
	_tint(label, Color.WHITE)
	var mat := paint[label]
	mat.albedo_texture = ImageTexture.create_from_image(albedo)
	mat.normal_enabled = true
	mat.normal_texture = ImageTexture.create_from_image(relief)
	mat.normal_scale = .82
	mat.roughness = .86
	mat.uv1_scale = Vector3(1.0 / TILE, 1.0 / TILE, 1.0)
	mat.texture_filter = BaseMaterial3D.TEXTURE_FILTER_LINEAR_WITH_MIPMAPS_ANISOTROPIC


func _fill(image: Image, rect: Rect2i, color: Color) -> void:
	image.fill_rect(rect, color)
	if rect.end.x > SIZE:
		rect.position.x -= SIZE
		image.fill_rect(rect, color)
