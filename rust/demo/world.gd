extends Node3D

const HOME := Vector3(11,24,20)
const TARGET := Vector3(2,12,-30)
const SEED := 731
const VIEWS := [
	[HOME, TARGET],
	[Vector3(9.8, 14.4, 3.4), Vector3(4, 13.45, 1.3)],
	[Vector3(1, 7.7, -23), Vector3(7, 2.4, -46)],
	[Vector3(-35, 7.1, -24), Vector3(-61, 8, -29)],
	[Vector3(-59, 97, -141), Vector3(9, 12, -43)],
	[Vector3(-35, 38, -97), Vector3(-64, 31, -55)],
	[Vector3(-92, 30, -60), Vector3(-66, 31, -60)],
	[Vector3(-56, 30, -61), Vector3(-56, 31, -51)],
	[Vector3(-53, 31, -74), Vector3(-51.75, 31, -66)],
	[Vector3(-23, 5, -88), Vector3(-48, 25, -61)],
]
const NAMES := ["Pine Bay","Forest Cabin","North Reach","Azure Grotto","Mountain Pass",
	"North Fortress", "Stone Bridge", "Great Hall", "North Wall", "Harbour"]
enum Target { NONE, GROUND, CABIN, STRUCTURE, FRAGMENT, PLANT, FIXED }
const IMPACT := -2
const HEAT := -3
const WATER := -4
const IGNITE := -5
## Bodies a hit may need: its own six pieces and what loses its support.
const HIT_ROOM := 12
const GROUND_RADII := [1.0,1.5,2.25,3.0,4.0,5.0]
const WOOD_RADII := [.18,.3,.5,.75,1.2,1.5]
const Quality := preload("res://quality.gd")
const Town := preload("res://tools/harbour_town.gd")
const Tour := preload("res://tour.gd")
## Where free play starts on foot, and what it looks at first.
const START := Vector3(8.6, 0, 12.4)
const START_VIEW := Vector3(1, 14.5, 0)
## Give up on ground that does not load, and fly.
const LANDING_SECONDS := 12.0

var atmosphere := preload("res://art/atmosphere.gd").new()
var audio := preload("res://art/soundscape.gd").new()
var brush := preload("res://art/brush.gd").new()
var explorer := preload("res://explorer.gd").new()
var hud := preload("res://hud.gd").new()
var archive := preload("res://archive.gd").new()
var coast := preload("res://art/coast.gd").new()
var jetty := preload("res://art/jetty.gd").new()
var flora := preload("res://flora/flora.gd").new()
var fortress := preload("res://fortress/district.gd").new()
var sculptor := preload("res://tools/sculptor.gd").new()
const FALL_BOX := Vector3i(15, 21, 15)
var _falls: Array[Vector3i] = []
var _save_waiting := false
var _save_requested := false
var _busy_frames := 0
var cabin := preload("res://cabin/cabin.gd").new()
var terrain := VoxelLodTerrain.new()
var viewer := VoxelViewer.new()
var field := VoxelGeneratorFjord.new()
var tool: VoxelToolLodTerrain
var args := OS.get_cmdline_user_args()
var _warm_effects: Node3D
var _warm_tiles: Node3D
var epoch := Time.get_ticks_usec()
var playing := false
var hit: Dictionary = {}
var action := 0
var held := 0
var cooldown := 0.0
var jump := false
var radius_index := 3
var last_edit := 0
var dirty := false
var ticket: VoxelSaveCompletionTracker
var exiting := false
var pending_exit := false
var terrain_shutdown_pending := false
var saving_manual := false
var last_stats := 0
var demo_mode := ""
var profile := ""
var run: Node
var stable := 0
var _loading_updates := 0
var template_warmup := {}
var save_failed := false
var journal: Dictionary = {}
var town: Town
var tour := Tour.new()
## The camera flies past every place by itself until the player takes over.
var touring := false
## The eye, yaw and pitch of free play while the camera flies.
var _play_pose := []
var _play_on_foot := true
var _landing := 0.0


func _ready() -> void:
	# Keep free flight, picking and the HUD on their existing clocks. Only
	# the moving structure and its child geometry interpolate between ticks.
	physics_interpolation_mode = Node.PHYSICS_INTERPOLATION_MODE_OFF
	fortress.debris.physics_interpolation_mode = Node.PHYSICS_INTERPOLATION_MODE_ON
	fortress.debris.interpolate_visuals = true
	get_tree().auto_accept_quit = false
	print("RIVENFJORD ", RenderingServer.get_video_adapter_name(), " ",get_viewport().size)
	for mode in ["--stress", "--capture", "--verify-write", "--verify-read", "--coast-bench"]:
		if args.has(mode):
			demo_mode = mode
	var directory := "fjord-interiors" if args.has("--interiors") else "fjord-v1"
	if has_meta("test_controls"):
		# Independent test processes can reuse a PID, especially in containers.
		directory = "test-controls-%s-%s" % [OS.get_process_id(), int(Time.get_unix_time_from_system() * 1000000.0)]
	if has_meta("test_directory"):
		directory = String(get_meta("test_directory"))
	if not demo_mode.is_empty():
		directory = "test-%s" % OS.get_process_id()
		if demo_mode.begins_with("--verify-"):
			directory = "verification"
	# The checks, the captures and the benchmark move the camera themselves and
	# compare with a coast that has no town.
	var visitor := demo_mode.is_empty() and not has_meta("test_controls") \
		and (not has_meta("test_directory") or has_meta("visitor"))
	archive.open(directory, SEED)
	hud.language.load_preference(archive.directory.path_join("language.cfg"))
	# Zero is no count: a terrain takes half the threads the machine gives this
	# process. --threads=N sets one, from 1 to 128.
	var threads := 0
	for arg in args:
		if arg.begins_with("--threads=") and arg.trim_prefix("--threads=").is_valid_int():
			threads = int(arg.trim_prefix("--threads="))
	VoxelEngine.set_thread_count(threads)
	# --profile=low, medium or high sets what the demo asks of the machine, and
	# --profile=auto, the default, leaves it to the machine.
	var choice := Quality.from_arguments(args)
	if not Quality.is_choice(choice):
		push_error("--profile= takes %s or %s, not %s" % [", ".join(Quality.PROFILES), Quality.AUTO, choice])
		choice = Quality.AUTO
	profile = Quality.resolve(choice)
	print("PROFILE ", profile, " for ", choice, ": ", Quality.describe())
	field.seed = SEED
	var overlay := CanvasLayer.new()
	add_child(overlay)
	overlay.add_child(hud)
	hud.command.connect(_command)
	hud.profile = profile
	add_child(atmosphere)
	atmosphere.setup(OS.has_feature("android") and profile != "high" and not args.has("--reference-shadows"))
	atmosphere.add_cave_lights()
	add_child(explorer)
	explorer.place(HOME,TARGET)
	var pose = archive.restored.get("pose",[])
	if demo_mode.is_empty() and pose is Array and pose.size() == 5:
		var eye := Vector3(pose[0],pose[1],pose[2])
		if eye.is_finite() and eye.length() < 11600:
			explorer.place(eye,eye + Vector3.FORWARD)
			explorer.rotation.y = float(pose[3])
			explorer.camera.rotation.x = float(pose[4])
			explorer.confine()
			_play_pose = pose
			_play_on_foot = archive.restored.get("on_foot", false) == true
	if visitor:
		explorer.third_person = true
		touring = not args.has("--play")
		if _play_pose.is_empty():
			_play_pose = _first_steps()
		if touring:
			var start := tour.at(0.0)
			explorer.place(start[0], start[1])
		else:
			_enter_play()
	if DisplayServer.get_name() != "headless":
		_warm_effects = preload("res://addons/rivenfjord/fracture_effects.gd").warm_up(explorer.camera)
	terrain.name = "Shore"
	terrain.voxel_bounds = AABB(Vector3(-8192,-256,-8192), Vector3(16384,512,16384))
	terrain.set_generator(field)
	terrain.set_stream(archive.stream)
	Quality.apply(profile, terrain, viewer, get_viewport())
	terrain.set_threaded_update_enabled(true)
	terrain.set_material(atmosphere.terrain_material)
	terrain.set_collision_update_delay(0)
	# No limit in meshes: six an update made a slow machine wait out frames its
	# pool had left empty. An update publishes meshes for this long, at least
	# one, and the rest in the updates after.
	terrain.set_mesh_upload_time_budget_usec(8000)
	viewer.position = explorer.camera.global_position
	terrain.add_child(viewer)
	add_child(terrain)
	tool = terrain.get_voxel_tool()
	tool.channel = VoxelBuffer.CHANNEL_SDF
	add_child(cabin)
	cabin.setup(archive.restored.get("cabin",{}))
	add_child(coast)
	coast.vapor.emitting = cabin.chimney_intact()
	add_child(jetty)
	jetty.setup()
	fortress.include_yard = true
	fortress.split_debris = args.has("--split-debris")
	fortress.surface_chips = args.has("--surface-chips")
	fortress.debris.control_contacts = args.has("--control-contacts")
	fortress.debris.filter_chips = args.has("--filter-chips")
	fortress.debris.surface_hit = _surface_hit
	add_child(fortress)
	fortress.feedback = fortress.Feedback.new()
	fortress.feedback.sound.connect(audio.fracture)
	fortress.changed.connect(_mark_dirty)
	fortress.failed.connect(_district_error)
	hud.sculptor = sculptor
	fortress.setup(field, archive.restored.get("fortress", {}), terrain)
	if DisplayServer.get_name() != "headless":
		# The materials of a cut's tiles: compiled here, not in the first cut.
		_warm_tiles = preload("res://addons/rivenfjord/fracture_tiles.gd").warm_up(explorer.camera,
			fortress.publication_materials())
	add_child(flora)
	if visitor or args.has("--town"):
		town = Town.new()
		add_child(town)
		town.build(field, profile == "low", profile == "low")
		town.make_solid(2)
		flora.lot_reserved = town.reserved
	flora.setup(field,SEED,Quality.FLORA[profile])
	flora.invalidate(Vector3(15, 11, -11), 5.2)
	flora.invalidate(Vector3(16, 10, -16), 4.8)
	flora.invalidate(Vector3(19, 10, -5), 3.2)
	for row in archive.cuts:
		flora.invalidate(Vector3(row[0],row[1],row[2]),row[3])
	add_child(brush)
	add_child(audio)
	audio.setup()
	hud.muted = archive.restored.get("muted",false)
	audio.set_muted(hud.muted)
	if not demo_mode.is_empty():
		if demo_mode == "--coast-bench":
			run = preload("res://tools/coast_bench.gd").new()
		else:
			run = preload("res://tools/expedition.gd").new()
		add_child(run)


func _notification(what: int) -> void:
	if what == NOTIFICATION_WM_CLOSE_REQUEST and is_node_ready():
		_command("exit")
	if what == NOTIFICATION_APPLICATION_FOCUS_OUT and playing and demo_mode.is_empty() and not touring:
		_menu(true)


func _input(event: InputEvent) -> void:
	if exiting or pending_exit or terrain_shutdown_pending or not demo_mode.is_empty():
		return
	if event is InputEventKey and event.pressed and not event.echo:
		if event.keycode in [KEY_ESCAPE,KEY_F1]:
			_menu(not hud.menu)
			return
		if not playing or hud.menu:
			return
		if event.keycode in [KEY_ENTER, KEY_KP_ENTER]:
			if touring:
				free_play()
			else:
				fly_over()
			return
		if touring:
			_tour_key(event.physical_keycode)
			return
		if sculptor.key(event.physical_keycode):
			if event.physical_keycode == KEY_V:
				var target := fortress.owner_of(hit.get("collider"))
				if target and fortress.can_edit():
					target.switch_mode(sculptor.mode)
			hud.notify("%s   /   %s   /   %s" % [hud.language.text(sculptor.mode_name()),
				hud.language.text(sculptor.brush_name()), hud.language.text(sculptor.material_name())])
			return
		match event.physical_keycode:
			KEY_P: visit_yard()
			KEY_G: action = IGNITE
			KEY_T: action = HEAT
			KEY_Y: action = WATER
			KEY_SPACE: jump = true
			KEY_F:
				explorer.flying = not explorer.flying
				explorer.velocity = Vector3.ZERO
			KEY_X: explorer.third_person = not explorer.third_person
			KEY_L: atmosphere.lamp.visible = not atmosphere.lamp.visible
			KEY_M:
				hud.muted = not hud.muted
				audio.set_muted(hud.muted)
				hud.notify("Sound off" if hud.muted else "Sound on")
			KEY_H: hud.hud_hidden = not hud.hud_hidden
			KEY_F3: hud.metrics = not hud.metrics
			KEY_F5: save_world(true)
			KEY_0,KEY_1,KEY_2,KEY_3,KEY_4,KEY_5,KEY_6,KEY_7,KEY_8,KEY_9: travel(event.physical_keycode - KEY_0)
	if not playing or hud.menu or touring:
		return
	if event is InputEventMouseMotion:
		explorer.look(event.screen_relative)
	if event is InputEventMouseButton:
		if not event.pressed:
			if (held == -1 and event.button_index == MOUSE_BUTTON_LEFT) or (held == 1 and event.button_index == MOUSE_BUTTON_RIGHT):
				held = 0
			return
		match event.button_index:
			MOUSE_BUTTON_WHEEL_UP: radius_index = mini(5,radius_index+1)
			MOUSE_BUTTON_WHEEL_DOWN: radius_index = maxi(0,radius_index-1)
			MOUSE_BUTTON_MIDDLE:
				action = IMPACT
			MOUSE_BUTTON_LEFT, MOUSE_BUTTON_RIGHT:
				held = -1 if event.button_index == MOUSE_BUTTON_LEFT else 1
				action = held


func _menu(open: bool) -> void:
	hud.menu = open
	action = 0
	held = 0
	jump = false
	Input.mouse_mode = Input.MOUSE_MODE_VISIBLE if open or touring else Input.MOUSE_MODE_CAPTURED


func _tour_key(code: Key) -> void:
	match code:
		KEY_M:
			hud.muted = not hud.muted
			audio.set_muted(hud.muted)
		KEY_H: hud.hud_hidden = not hud.hud_hidden
		KEY_F3: hud.metrics = not hud.metrics
		KEY_0,KEY_1,KEY_2,KEY_3,KEY_4,KEY_5,KEY_6,KEY_7,KEY_8,KEY_9:
			free_play()
			travel(code - KEY_0)


func _pose() -> Array:
	var eye := explorer.position + Vector3.UP * explorer.EYE
	return [eye.x, eye.y, eye.z, explorer.rotation.y, explorer.camera.rotation.x]


func _first_steps() -> Array:
	var eye := Vector3(START.x, field.height_at(START.x, START.z) + 1.7, START.z)
	var ahead := (START_VIEW - eye).normalized()
	return [eye.x, eye.y, eye.z, atan2(-ahead.x, -ahead.z), asin(ahead.y)]


## Hand the player the figure, or the free camera they left from.
func free_play() -> void:
	if not touring:
		return
	touring = false
	_enter_play()
	_menu(false)
	hud.notify("WASD   Move      Shift   Sprint      F   Fly or walk", 5.0)


func _enter_play() -> void:
	var eye := Vector3(_play_pose[0], _play_pose[1], _play_pose[2])
	explorer.place(eye, eye + Vector3.FORWARD)
	explorer.rotation.y = float(_play_pose[3])
	explorer.camera.rotation.x = float(_play_pose[4])
	explorer.flying = not _play_on_foot
	_landing = LANDING_SECONDS if _play_on_foot else 0.0


## Give the camera back to the flight. The player returns to where they were.
func fly_over() -> void:
	if touring or not playing or exiting or pending_exit:
		return
	_play_pose = _pose()
	_play_on_foot = not explorer.flying
	_landing = 0.0
	touring = true
	hit = {}
	var eye := explorer.camera.global_position
	tour.join(eye, eye - explorer.camera.global_basis.z * 20.0)
	atmosphere.lamp.visible = false
	_menu(false)


## Hold the walker in the air until the ground under them has a collider.
func _land(delta: float) -> bool:
	if _landing <= 0.0:
		return true
	_landing -= delta
	var ground := explorer.cast(explorer.position + Vector3.UP * .5, Vector3.DOWN, 40.0, explorer.collision_mask)
	if ground.is_empty():
		if _landing <= 0.0:
			explorer.flying = true
		return false
	explorer.position.y = ground.position.y + .92
	explorer.velocity = Vector3.ZERO
	_landing = 0.0
	return true


func _command(key: String) -> void:
	if exiting:
		return
	if key.begins_with("language/"):
		hud.language.select(key.trim_prefix("language/"))
		hud.refresh_language()
		last_stats = -250
	elif key == "discard" and save_failed and not ticket:
		stop(1, true)
	elif key == "exit":
		if terrain_shutdown_pending:
			stop(0)
			return
		pending_exit = true
		action = 0
		held = 0
		save_world(true)
	elif key == "mode" and not terrain_shutdown_pending:
		if touring:
			free_play()
		else:
			fly_over()
	elif not terrain_shutdown_pending:
		_menu(false)
		if key.is_valid_int():
			free_play()
			travel(key.to_int())


func travel(index: int) -> void:
	held = 0
	action = 0
	explorer.place(VIEWS[index][0],VIEWS[index][1])
	atmosphere.lamp.visible = index == 3
	hud.notify(NAMES[index])
	cooldown = .45
	hit = {}


# Settle only locally enclosed SDF islands. Rotate small jobs so a second
# strike can make progress while a taller column is descending.
func _queue_fall(point: Vector3) -> void:
	var origin := Vector3i(point.floor()) - Vector3i(7, 12, 7)
	if _falls.size() < 8 and origin not in _falls:
		_falls.append(origin)


func _physics_process(delta: float) -> void:
	if terrain_shutdown_pending:
		return
	if not exiting and not ticket and not _falls.is_empty() and Engine.get_physics_frames() % 3 == 0:
		var origin: Vector3i = _falls.pop_front()
		if tool.settle_sdf_step(origin, FALL_BOX) > 0:
			_falls.append(origin)
			fortress.terrain_edited(AABB(Vector3(origin), Vector3(FALL_BOX)))
			_mark_dirty()
	if not playing or hud.menu or exiting or pending_exit:
		return
	if not demo_mode.is_empty():
		hit = aim()
		return
	if touring or not _land(delta):
		return
	if not explorer.flying:
		if explorer.walk(delta,jump):
			audio.step()
		if explorer.position.y < -100:
			travel(0)
	jump = false
	hit = aim()
	cooldown -= delta
	if action == 0 and cooldown <= 0.0:
		action = held
	if cooldown <= 0.0 and action != 0:
		if hit.is_empty():
			hud.notify("Move closer",.75)
		elif action in [HEAT, WATER, IGNITE]:
			expose_wood(hit, current_radius(), action == WATER, action == IGNITE)
		elif action == IMPACT:
			impact(hit, current_radius())
		else:
			sculpt(hit, action > 0, current_radius())
		cooldown = .195
		action = 0


func visit_yard() -> void:
	explorer.place(Vector3(19, 15.4, -5), Vector3(14.7, 13.4, -9.0))
	hit = {}
	held = 0
	action = 0
	_mark_dirty()
	hud.notify("Timber yard", 1.25)


func aim() -> Dictionary:
	var solid := explorer.aim()
	var eye := explorer.sight()
	var end: Vector3 = solid.get("position", eye - explorer.camera.global_basis.z * 26.0)
	var tree := flora.pick(eye, end)
	return solid if tree.is_empty() else tree


# A collision layer only narrows the ray. The actual owner decides which
# field is editable. Unknown geometry occludes the ground behind it.
func target(contact: Dictionary) -> Target:
	var node = contact.get("collider")
	if not is_instance_valid(node) or not node is Node or not node.is_inside_tree() or node.is_queued_for_deletion():
		return Target.NONE
	if node == cabin._body:
		return Target.CABIN
	if node == terrain or terrain.is_ancestor_of(node):
		return Target.GROUND
	if fortress.debris.owns(node):
		return Target.FRAGMENT if fortress.debris.member_at_contact(contact) else Target.FIXED
	if fortress.owner_of(node):
		return Target.STRUCTURE
	if flora.owns(node):
		return Target.PLANT
	return Target.FIXED


func current_radius() -> float:
	match target(hit):
		Target.STRUCTURE, Target.FRAGMENT:
			return [0.35, 0.6, 0.9, 1.3, 1.8, 2.5][radius_index]
		Target.CABIN: return WOOD_RADII[radius_index]
		Target.PLANT: return .3
	return GROUND_RADII[radius_index]


func on_cabin(contact: Dictionary) -> bool:
	return target(contact) == Target.CABIN


func expose_wood(contact: Dictionary, radius: float, water: bool, ignite := false) -> bool:
	if exiting or pending_exit or not fortress.can_edit():
		return false
	var part := fortress.owner_of(contact.get("collider"))
	if not part or part.is_busy():
		hud.notify("Aim at fixed wooden parts", 1.0)
		return false
	var point: Vector3 = contact.position - contact.normal * part.pitch * .25
	if water and fortress.fire.extinguish(part, point, radius):
		_mark_dirty()
		hud.notify("Water applied", .9)
		return true
	var material := part.substrate()
	if part.volume and part.volume.is_ready():
		material = part.volume.material_at(part.to_local(point), material)
	if material != 2:
		hud.notify("Aim at fixed wooden parts", 1.0)
		return false
	if ignite:
		if not fortress.fire.ignite(part, point, radius):
			return false
		_mark_dirty()
		hud.notify("Fire started", .9)
		return true
	if not part.stroke(4 if water else 3, point, Vector3.ONE * radius):
		return false
	_mark_dirty()
	hud.notify("Water applied" if water else "Heat applied", .9)
	return true


func impact(contact: Dictionary, radius: float) -> bool:
	if exiting or pending_exit or not is_finite(radius) or radius <= 0.0:
		return false
	var kind := target(contact)
	if kind in [Target.GROUND, Target.CABIN, Target.PLANT]:
		return sculpt(contact, false, radius)
	if not kind in [Target.STRUCTURE, Target.FRAGMENT] or not fortress.can_edit():
		return false
	var point: Vector3 = contact.position
	var inward: Vector3 = -contact.normal
	var mass := 2100.0 * radius * radius * radius
	var material := 1
	var body := fortress.debris.member_at_contact(contact)
	fortress.debris.make_room(HIT_ROOM, body)
	if kind == Target.FRAGMENT:
		material = fortress.debris.substrates.get(body.source_id, body.paint)
		if not fortress.debris.strike(contact, radius, mass, 10.0):
			hud.notify("No room for more debris" if not fortress.debris.available_count() else "Increase the impact radius", 1.0)
			return false
	else:
		var part := fortress.owner_of(contact.collider)
		if part.is_busy():
			return false
		material = part.substrate()
		var previous_mode := part.mode
		part.mode = sculptor.mode
		if not part.collide(point, inward, mass, 10.0, radius, 6):
			part.mode = previous_mode
			hud.notify("Increase the impact radius" if fortress.debris.available_count() else "No room for more debris", 1.0)
			return false
	_mark_dirty()
	audio.fracture(point, material, clampf(sqrt(mass * 50.0 / 60000.0), .15, 1.0), false)
	return true


func _surface_hit(contact: Dictionary, energy: float) -> bool:
	if not playing or ticket or not fortress.can_edit() or target(contact) not in [Target.GROUND, Target.CABIN]:
		return false
	var radius := clampf(pow(energy / 50000.0, 1.0 / 3.0), 1.0, 2.25)
	return sculpt(contact, false, radius)


func sculpt(contact: Dictionary, add: bool, radius: float) -> bool:
	var kind := target(contact)
	if kind in [Target.NONE, Target.FIXED] or exiting or pending_exit or not is_finite(radius) or radius <= 0.0:
		return false
	var wood := kind == Target.CABIN
	if kind == Target.PLANT:
		var timber: bool = contact.collider.kind != flora.ROCK
		if add or not flora.harvest(contact, -explorer.camera.global_basis.z):
			return false
		var root: Vector3 = contact.root_pose.origin
		archive.cuts.append([root.x, root.y, root.z, .05])
		_mark_dirty()
		audio.strike(timber, false)
		brush.burst(contact.position, timber)
		return true
	var pos: Vector3 = contact.position
	var normal: Vector3 = contact.normal
	if add and pos.distance_to(explorer.sight()) < radius + .6:
		hud.notify("Step back from the surface")
		return false
	if kind in [Target.STRUCTURE, Target.FRAGMENT]:
		if not fortress.can_edit():
			return false
		if kind == Target.FRAGMENT:
			if not fortress.debris.sculpt(contact, radius, add, sculptor.material_id):
				return false
		else:
			var part := fortress.owner_of(contact.collider)
			if not part or not part.switch_mode(sculptor.mode):
				return false
			if add:
				part.material_id = sculptor.material_id
			var op := 1 if add else (2 if sculptor.restore else 0)
			var point := pos + normal * (0.25 if add else -0.15) * radius
			var end := sculptor.endpoint(point, -normal if add else normal, radius)
			if not part.stroke(op, point, sculptor.extent(radius), sculptor.shape, end, sculptor.stamp()):
				return false
	elif wood:
		if not cabin.sculpt(pos,normal,radius,add):
			return false
		coast.vapor.emitting = cabin.chimney_intact()
	else:
		var center := pos + normal * radius * (.26 if add else -.18)
		var extent := Vector3.ONE*(radius+2)
		if not tool.is_area_editable(AABB(center-extent,2*extent)):
			hud.notify("Move closer to the area",1.0)
			return false
		tool.mode = VoxelTool.MODE_ADD if add else VoxelTool.MODE_REMOVE
		tool.do_sphere(center, radius)
		if not add:
			_queue_fall(center)
		fortress.terrain_edited(AABB(center - extent, 2 * extent))
		flora.invalidate(center,radius)
		archive.cuts.append([center.x,center.y,center.z,radius])
	_mark_dirty()
	audio.strike(wood,add)
	brush.burst(pos,wood)
	return true


func _mark_dirty() -> void:
	dirty = true
	save_failed = false
	last_edit = Time.get_ticks_msec()


func _district_error(reason: String) -> void:
	hud.notify(reason, 5.0)


func save_world(manual: bool) -> void:
	if exiting or terrain_shutdown_pending:
		return
	if ticket or not _falls.is_empty() or fortress.is_busy():
		_save_waiting = true
		_save_requested = _save_requested or manual
		hud.busy = true
		return
	var district := fortress.snapshot()
	if district.is_empty():
		_save_waiting = false
		pending_exit = false
		hud.busy = false
		hud.save_failed = true
		save_failed = true
		last_edit = Time.get_ticks_msec()
		hud.notify("Could not save the fortress", 6.0)
		return
	_save_waiting = false
	_save_requested = false
	journal = {"seed":SEED, "pose":_play_pose if touring else _pose(),
		"on_foot":_play_on_foot if touring else not explorer.flying,
		"cabin":cabin.snapshot(), "fortress":district, "muted":hud.muted, "cuts":archive.cuts.duplicate()}
	ticket = terrain.save_modified_blocks()
	hud.busy = true
	saving_manual = manual
	dirty = false


func poll_save() -> void:
	if not ticket and _save_waiting and _falls.is_empty() and not fortress.is_busy():
		save_world(_save_requested)
	if not ticket or not ticket.is_complete():
		return
	save_failed = ticket.is_aborted()
	if not save_failed:
		if not archive.write_pending():
			archive.start_commit(journal)
		var status := archive.finish_commit()
		if status == 0:
			return
		save_failed = status < 0
	ticket = null
	hud.busy = false
	if save_failed:
		dirty = true
		last_edit = Time.get_ticks_msec()
		pending_exit = false
		hud.save_failed = true
		hud.notify("Save failed. Check free disk space.",6.0)
		return
	hud.save_failed = false
	if pending_exit:
		if dirty or _save_waiting or fortress.is_busy():
			save_world(true)
		else:
			stop(0)
	elif saving_manual:
		hud.notify("World saved")


func _shutdown_failed(message: String) -> void:
	push_error(message)
	exiting = false
	pending_exit = false
	dirty = true
	last_edit = Time.get_ticks_msec()
	save_failed = true
	hud.save_failed = true
	hud.busy = false
	_menu(true)
	hud.notify(message, 6.0)


func stop(code: int, discard := false) -> void:
	print("Shutdown requested ",code)
	if exiting:
		return
	exiting = true
	if not discard:
		if not terrain_shutdown_pending and not terrain.flush_pending_saves():
			_shutdown_failed("Could not save terrain. Check free disk space.")
			return
		if archive.write_pending() and archive.finish_commit(true) < 0:
			_shutdown_failed("Pending save failed at shutdown")
			return
	# Freeze contact jobs before stopping the terrain and audio.
	fortress.process_mode = Node.PROCESS_MODE_DISABLED
	if not discard:
		terrain_shutdown_pending = not terrain.shutdown_and_flush()
		if terrain_shutdown_pending:
			_shutdown_failed("Could not shut down terrain. Check free disk space and try exiting again.")
			return
	var audio_deadline := Time.get_ticks_msec() + 400
	audio.set_muted(true)
	audio.queue_free()
	tool = null
	terrain.queue_free()
	Input.mouse_mode = Input.MOUSE_MODE_VISIBLE
	await get_tree().create_timer(.40,true,false,true).timeout
	# After the last recorded frame a fixed-step capture can run the
	# entire timer before the audio thread has retired the two loops.
	# The expedition gets the CLI flag. Capture routes set the mode directly.
	while demo_mode in ["capture", "--capture"] and Time.get_ticks_msec() < audio_deadline:
		OS.delay_msec(4)
		await get_tree().process_frame
	print("Leaving scene")
	get_tree().quit(code)


func _process(delta: float) -> void:
	if exiting or terrain_shutdown_pending:
		return
	poll_save()
	if exiting or terrain_shutdown_pending:
		return
	if playing and demo_mode.is_empty() and not hud.menu and not pending_exit:
		if touring:
			var view := tour.advance(minf(delta, .1))
			explorer.place(view[0], view[1])
		elif explorer.flying:
			explorer.move_flight(minf(delta,.05))
	explorer.present(delta)
	if town:
		town.update_detail(explorer.camera.global_position)
	var eye := explorer.camera.global_position
	viewer.position = eye
	fortress.stream(eye, hit.get("collider") if playing and not hud.menu else null)
	flora.advance(eye)
	atmosphere.follow(eye)
	var cave := smoothstep(2.0,10.0,field.height_at(eye.x,eye.z)-eye.y)
	atmosphere.set_depth(cave)
	audio.advance(delta,1.0-smoothstep(0.0,30.0,absf(eye.y)),cave)
	var now := Time.get_ticks_msec()
	if not playing:
		var elapsed := (Time.get_ticks_usec()-epoch)*.001
		hud.ready_progress = minf(.95,elapsed/850.0)
		if terrain.get_mesh_block_count()>0 and flora.ready_near(eye) and VoxelEngine.get_stats().thread_pools.general.tasks == 0:
			stable += 1
		else:
			stable = 0
		# Compiling shaders on the first frame can exhaust the wall-clock
		# timeout before the terrain has had a chance to publish any tiles.
		_loading_updates += 1
		if args.has("--warm-templates"):
			fortress.warm_templates()
		var timed_out := elapsed > 15000 and _loading_updates >= 60
		if timed_out and terrain.get_mesh_block_count() == 0:
			push_error("No terrain appeared during initial streaming")
			hud.notify("Could not load terrain")
			stop(1)
			return
		if (stable >= 5 and not fortress.is_busy()) or timed_out:
			if args.has("--warm-templates"):
				template_warmup = fortress.finish_warmup()
				print("TEMPLATES ", template_warmup)
			print("PLAYING ",elapsed, " ms, blocks ",terrain.debug_get_data_block_count()," meshes ",terrain.get_mesh_block_count())
			if _warm_effects:
				_warm_effects.free()
				_warm_effects = null
			if _warm_tiles:
				_warm_tiles.free()
				_warm_tiles = null
			hud.loading = false
			playing = true
			if run:
				run.begin(self,elapsed)
			else:
				_menu(hud.menu)
				if archive.error or not touring:
					hud.notify(archive.error if archive.error else "WASD   Move      E / Q   Altitude      0–9   Fast travel",5.0)
		return
	if dirty and now-last_edit > (8000 if save_failed else 2000):
		save_world(false)
	if run:
		run.advance(delta)
	hud.pos = eye
	hud.yaw = explorer.rotation.y
	hud.radius = current_radius()
	var kind := target(hit)
	hud.wood = kind == Target.CABIN
	hud.fortress_target = kind in [Target.STRUCTURE, Target.FRAGMENT]
	hud.impact_target = kind == Target.STRUCTURE
	hud.target_hint = ""
	if kind == Target.PLANT:
		hud.target_hint = "Break rock" if hit.collider.kind == flora.ROCK else "Fell tree"
	elif kind == Target.FIXED:
		hud.target_hint = "Fixed scenery"
	elif kind == Target.NONE:
		hud.target_hint = "Aim at a surface"
	# The sign of work shows after a few frames: the colliders of a stroke
	# are built in one or two of them.
	_busy_frames = _busy_frames + 1 if fortress.is_busy() else 0
	hud.working = _busy_frames > 3
	hud.debris_count = fortress.debris.active_count()
	hud.flying = explorer.flying
	hud.touring = touring
	if cave > .55 or (eye.x < -32 and eye.x > -104 and eye.y < 17 and absf(eye.z+25)<8):
		hud.place = "Azure Grotto"
	elif eye.distance_to(fortress.CENTER) < 38:
		hud.place = "North Fortress"
	elif eye.y>60:
		hud.place = "Mountain Pass"
	elif town and town.reserved(eye.x, eye.z):
		hud.place = "Old Town"
	elif eye.y<4 or (eye.z < -21 and eye.y < 21):
		hud.place = "North Reach"
	else:
		hud.place = "Forest Cabin" if eye.distance_to(Vector3(0,14,0)) < 12 else "Pine Bay"
	brush.point({} if hud.hud_hidden or hud.menu or kind in [Target.NONE, Target.FIXED] else hit, hud.radius)
	if hud.metrics and now - last_stats >= 250:
		last_stats = now
		var renders := get_viewport().get_render_info(Viewport.RENDER_INFO_TYPE_VISIBLE,Viewport.RENDER_INFO_DRAW_CALLS_IN_FRAME)
		var language = hud.language
		hud.perf = "%d FPS   /   %.2f %s\nXYZ   %.0f   %.0f   %.0f\n%s    %d\n%s    %d\n%s    %d\n%s    %.0f %s" % [
			Engine.get_frames_per_second(), delta*1000, language.text("ms"), eye.x, eye.y, eye.z,
			language.text("Data blocks"), terrain.debug_get_data_block_count(),
			language.text("Meshes"), terrain.get_mesh_block_count(), language.text("Draw calls"), renders,
			language.text("Video memory"), RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_VIDEO_MEM_USED)/1048576.0,
			language.text("MB")]
