extends Node
## API test: exercises the voxel-gdext #[func] surface from GDScript.
## Run as a scene so Godot loads the project GDExtension first.
## Exits with code 0 on success, 1 on any failure.

var failures := 0

func _ok(cond: bool, msg: String) -> void:
	if cond:
		print("  PASS: ", msg)
	else:
		print("  FAIL: ", msg)
		failures += 1

func _ready() -> void:
	print("=== voxel-gdext API test ===")

	# 1. Classes are registered under canonical names (matching upstream
	#    godot_voxel C++ names, no GD suffix): VoxelBuffer, VoxelMesherBlocky, etc.
	var classes := [
		"RivenVolume", "RivenCaveWater", "RivenMineLevels", "RivenMineStream", "RivenWetDeck", "RivenHybridRoom", "RivenGrains", "RivenTimberBeam", "RivenEditJournal", "RivenCrowdGrid", "RivenSurfaceScheduler", "RivenDebrisBudget",
		"VoxelTerrain", "VoxelViewer",
		"VoxelGeneratorWaves", "VoxelGeneratorFlat",
		"VoxelBuffer", "VoxelMesherBlocky", "VoxelMesherTransvoxel",
		"VoxelStreamMemory", "VoxelColorPalette", "VoxelBoxMover",
		"VoxelGraphFunction", "VoxelInstanceLibraryItem", "VoxelBlockyType",
		"VoxelInstancer",
	]
	var missing := 0
	for c in classes:
		var exists: bool = ClassDB.class_exists(c)
		if not exists:
			missing += 1
			print("  FAIL: ", c, " class NOT registered")
	_ok(missing == 0, "%d/%d expected classes registered" % [classes.size() - missing, classes.size()])

	var template := RivenHybridRoom.new()
	var room_bounds := PackedInt32Array([0,0,0,1,2,1, 2,0,0,3,2,1, 0,0,2,1,2,3, 2,0,2,3,2,3, 0,2,0,3,3,3])
	_ok(template.bake_bounds(room_bounds)>0, "Bake the four supports and deck")
	var assembly := template.instance()
	var cut := assembly.change(0,PackedInt32Array([1,0,0,0,1,1,1]))
	var newer := assembly.change(1,PackedInt32Array([0,1]))
	_ok(cut[3]==16 and newer[2]==1 and not assembly.accept(cut[0]) and assembly.accept(newer[0])
		and assembly.partition().size()==17 and assembly.member_boxes(0).size()==6,
		"Superseded room job preserves the pending cut")
	var room := RivenVolume.new()
	var panel := BoxMesh.new()
	_ok(room.prepare(panel,Vector3.ONE,.125,0,false,false,true) and room.poll()==1
		and room.set_hierarchical_support(true) and room.rebuild(false,4,8,1,[]) and room.poll()==1
		and room.stats().support_cold and room.solid_count()>0, "Tile support keeps a grounded panel")
	var first_page := room.fork_edit()
	var second_page := room.fork_edit()
	for field in [first_page,second_page]:
		field.edit(0,0,Vector3.ZERO,Vector3.ONE*.2,Vector3.ZERO,1,null)
	var old_delta := second_page.delta()
	var shared := RivenVolume.share_edit_pages([first_page,second_page],"purr")
	_ok(shared.get("merged",0)>0 and first_page.delta()==old_delta,
		"PurrHash shares matching edited pages")
	first_page.edit(0,0,Vector3.ZERO,Vector3.ONE*.35,Vector3.ZERO,1,null)
	_ok(second_page.delta()==old_delta and first_page.delta()!=old_delta
		and RivenVolume.share_edit_pages([first_page,first_page],"purr").is_empty(),
		"Editing one instance preserves its peer and rejects duplicate handles")
	var pages := [first_page,second_page]
	for i in 12:
		var repeat := room.fork_edit()
		repeat.edit(0,0,Vector3.ZERO,Vector3.ONE*.2,Vector3.ZERO,1,null)
		pages.append(repeat)
	var automatic := RivenVolume.share_edit_pages(pages)
	_ok(not automatic.direct and automatic.leaf_bytes>0, "Default page lookup uses PurrHash above the direct threshold")
	var selector := RivenEditJournal.new()
	var cells := PackedByteArray()
	cells.resize(4096)
	_ok(selector.selection_reset(16,cells) and selector.selection_step(0,PackedInt32Array([1]))[5]==3
		and selector.selection_occupied(Vector3i.ZERO), "Sparse surface and column publication")
	cells[0] = 1
	_ok(selector.selection_step(0,PackedInt32Array([0]),0).is_empty() and selector.selection_matches(cells)
		and selector.selection_instances().size()==96, "Stale edit leaves six visible faces")
	var other := RivenEditJournal.new()
	_ok(selector.coupled_reset(16, 5, cells) and other.coupled_reset(16, 5, cells)
		and selector.coupled_step(0, PackedInt32Array([1]), 7, true).size() == 19
		and other.coupled_step(0, PackedInt32Array()).size() == 19
		and selector.coupled_matches(other) and selector.coupled_instances().size() == 96,
		"Coordinated reload preserves the reference field")
	var resumed := RivenEditJournal.new()
	_ok(resumed.coupled_restore(selector.coupled_checkpoint())==1
		and resumed.coupled_passage().size()==20 and resumed.coupled_matches(other)
		and resumed.coupled_restore(PackedByteArray())==-1 and resumed.coupled_matches(other),
		"Coupled checkpoint reconstructs the passage and rejects a truncated replacement")
	var patch_faces := selector.coupled_face_update(1,0,true)
	_ok(patch_faces.get("count",0)==6 and patch_faces.blocks.size()==1
		and other.coupled_faces_match(patch_faces.blocks[0]), "Initial publication emits all six faces")
	var one_step := selector.coupled_step(1,PackedInt32Array([0]),8,false)
	_ok(one_step.size()==19 and one_step[12]==0 and selector.coupled_instances().is_empty()
		and other.coupled_step(1,PackedInt32Array([0]),0,false).size()==19
		and selector.coupled_matches(other), "Transient dispatch consumes a removal once")
	var cold_mass := room.mass_frame(1,1600.)
	var warm_mass := room.mass_frame(1,1600.)
	_ok(cold_mass.scanned>0 and warm_mass.scanned==0 and cold_mass.tensor==warm_mass.tensor
		and is_equal_approx(warm_mass.axes.determinant(),1.) and is_equal_approx(warm_mass.mass_kg,1600.),
		"Mass frame reuses the panel and keeps its principal axes")
	while room.tiles_left()>0:
		room.take_tiles(64)
	_ok(room.rebuild(false,0,8,1,[]) and room.poll()==1 and room.solid_count()==0
		and room.take_fragments().size()==1, "Removing the floor anchor releases an unchanged panel")
	_ok(room.mass_frame(1,1600.,true).is_empty(), "Released panel leaves no stale mass")
	var water_grid := RivenVolume.water_grid_step(1,.5,PackedInt64Array([250000,0]),
		PackedFloat32Array([0,0,0,0,0,2,0,0]),1./60.)
	_ok(not water_grid.is_empty() and water_grid.water[0]+water_grid.water[1]==250000
		and water_grid.flux[3]==water_grid.water[1] and water_grid.water[1]>0
		and water_grid.surface[5]>0., "Pore transfer debits and credits the same volume")
	_ok(RivenVolume.water_grid_step(0,1.,PackedInt64Array(),PackedFloat32Array(),1./60.).is_empty(),
		"Invalid water grid is rejected")
	var pool := PackedInt64Array()
	pool.resize(36)
	pool.fill(100000)
	var bed := PackedFloat32Array()
	bed.resize(144)
	var detail := PackedByteArray()
	detail.resize(36)
	var calm := RivenVolume.water_adaptive_grid_step(6,.5,pool,bed,1./60.,detail)
	_ok(not calm.is_empty() and calm.detail.count(2)==4 and calm.water==pool,
		"Four calm cells share a volume without changing lake depth")
	detail[14] = 1
	var pinned := RivenVolume.water_adaptive_grid_step(6,.5,pool,bed,1./60.,detail)
	_ok(not pinned.is_empty() and pinned.detail==detail,"A pinned inlet stays fine")
	var drift := RivenVolume.water_debris_forces(1,1.,PackedInt64Array([1000000]),
		PackedFloat32Array([0,0,0,2]),PackedFloat32Array([.5,1,.5,0,0,0,.4,.5,1,100]),1./60.)
	_ok(not drift.is_empty() and drift.forces[2]>0 and drift.field[3]<2
		and absf(drift.forces[1]-981.)<.001,"Water lifts timber and loses horizontal impulse")
	var flight := RivenVolume.water_flight_step(1,1.,PackedInt64Array([0]),
		PackedFloat32Array([0,0,0,0]),PackedFloat32Array([.5,2,.5,0,0,0,500,1]),
		PackedFloat32Array([0]),1./60.)
	_ok(not flight.is_empty() and flight.flying[1]==500 and flight.water[0]==0
		and flight.instances.size()==16 and flight.particles[1]<2.,"Ballistic water stays outside the grid until impact")
	var pair := PackedFloat32Array([.4,2,.5,0,0,0,500,1, .5,2,.5,0,0,0,500,1])
	var compact := RivenVolume.water_adaptive_step(1,1.,PackedInt64Array([0]),
		PackedFloat32Array([0,0,0,0]),pair,PackedFloat32Array([0]),1./60.,2)
	_ok(not compact.is_empty() and compact.merged==1 and compact.flying[1]==1000
		and compact.instances.size()==16,"Coherent water shares one instance")
	var fjord := VoxelGeneratorFjord.new()
	var tunnel := PackedVector3Array([Vector3(-70,-12,-55),Vector3(-50,-12,-55),Vector3(3,5,.3)])
	_ok(fjord.sdf_at(-60,-10,-55)<0 and fjord.set_passages(tunnel) and fjord.sdf_at(-60,-10,-55)>0,
		"Fjord passage cuts solid rock")
	fjord.seed = 719
	_ok(not fjord.set_passages(tunnel.slice(1)) and fjord.sdf_at(-60,-10,-55)>0,
		"Reseeding and invalid edits preserve passages")
	_ok(fjord.set_passages(PackedVector3Array()) and fjord.sdf_at(-60,-10,-55)<0,
		"Empty passage list restores the natural field")

	var grid := RivenCrowdGrid.new()
	_ok(grid.configure(3,PackedByteArray([0,0,0,0,1,0]),PackedInt32Array([1])),
		"Shared exit field accepts a blocked cell")
	_ok(grid.advance(PackedInt32Array([3,5]))==PackedInt32Array([0,2]),
		"Pedestrians avoid the blocked cell")
	_ok(grid.advance(PackedInt32Array([4])).is_empty(),"Reject blocked starts")

	_ok(grid.advance_balanced(PackedInt32Array([3,5]))==PackedInt32Array([0,2]),
		"Forecast preserves uncongested routes")
	_ok(grid.advance_balanced(PackedInt32Array([3,3])).is_empty(),"Reject duplicate pedestrians")

	_ok(grid.configure_routes(3,PackedByteArray([0,0,0,15,15,15]),PackedByteArray([1,0,2,0,0,0])),
		"Directed routes accept two destinations")
	_ok(grid.advance_assigned(PackedInt32Array([4]),PackedByteArray([2]))==PackedInt32Array([5]),
		"Pedestrian heads for the assigned destination")
	_ok(grid.advance_assigned(PackedInt32Array([4]),PackedByteArray([3])).is_empty(),
		"Reject a missing destination")
	var cave := RivenCaveWater.new()
	_ok(cave.configure(Vector3i(1,3,1),PackedInt32Array([0,-1,50])) and cave.regions()==2
		and cave.edit(Vector3i.UP,Vector3i(1,2,1),false)==1 and cave.regions()==1
		and cave.advance(0)==1 and cave.restore(cave.snapshot())==1 and cave.advance(1)==2
		and cave.measure(Vector3i.ZERO,Vector3i.ONE)[0]==50, "Cave water follows a breached slab")
	var levels := RivenMineLevels.new()
	_ok(levels.strike(0,Vector2i(7,8),Vector2i.ONE)==1 and levels.advance(0)[4]==0
		and levels.strike(0,Vector2i(7,8),Vector2i.ONE)==1 and levels.advance(1)[4]>0
		and levels.restore(levels.snapshot())==2 and levels.restore(PackedByteArray())==-1
		and levels.advance(2).size()==12, "Stacked water survives an invalid restore")
	var mine := RivenMineStream.new()
	_ok(mine.focus(32,false).size()==3 and mine.page(4).size()==5832
		and mine.advance(0).size()==14 and mine.restore(mine.snapshot())==1
		and mine.advance_play(1).size()==6 and mine.advance_play(1).is_empty(),
		"Mine terrain, water and damage resume at the same tick")
	_ok(mine.dig_tracked(Vector3i(6,1,31),Vector3i(10,7,33),3)==-1
		and mine.focus(32,false).size()==3
		and mine.dig_tracked(Vector3i(6,1,31),Vector3i(10,7,33),2)==48
		and mine.dig_tracked(Vector3i(6,1,31),Vector3i(10,7,33),1)==0
		and mine.dig_tracked(Vector3i(6,1,22),Vector3i(10,7,24),0)==48,
		"Mine update policies share the same edit state")
	var wet_deck := RivenWetDeck.new()
	_ok(wet_deck.save_field().is_empty() and wet_deck.load_field(PackedByteArray()) == -1,
		"a wet deck needs a configured template for recovery")
	_ok(wet_deck.step(PackedFloat32Array()).is_empty() and not wet_deck.restore()
		and wet_deck.particles().is_empty(),"Reject unconfigured wet deck and absent checkpoint")
	_ok(wet_deck.start_helper() and wet_deck.dispatch_step(PackedFloat32Array(),1,Callable(),false).is_empty()
		and wet_deck.dispatch_step(PackedFloat32Array(),2,Callable(),true).is_empty(),
		"Deck helper starts and rejects missing inputs")
	var grains := RivenGrains.new()
	_ok(grains.release_pile(16,12,true,1,1,1,2) and grains.step()[0]==0
		and grains.step()[2]==0 and grains.set_rock(Vector3i(7,2,7),Vector3i.ONE,false)
		and grains.step()[0]==1 and grains.inventory()[0]==4, "Sleeping sand wakes after a deck cut")
	var timber := RivenTimberBeam.new()
	_ok(timber.inspect_beam(true).is_empty() and timber.save_beam().is_empty()
		and not timber.restore_beam(PackedByteArray()), "Unconfigured timber accepted a snapshot")
	var journal := RivenEditJournal.new()
	var wall := VoxelBuffer.new()
	wall.create(2,2,2)
	var read := journal.request(1,PackedInt32Array([0,0,0,1]))
	var changed := journal.apply_palette(wall,Vector3i.ZERO,1,PackedInt32Array([0,0,0,0,1]))
	_ok(changed==1 and journal.since(0).regions.size()==16 and not journal.accept(1,read)
		and wall.get_voxel(0,0,0,VoxelBuffer.CHANNEL_COLOR)==1,"Stale occupancy result rejected after edit")
	var patch := journal.plan_patch(2,-1,Vector3i.ZERO,Vector3i(4,4,4))
	_ok(patch.size()==3 and patch[2]==7 and journal.accept(2,patch[0]),"Initial patch rebuild")
	wall.create(4,4,4)
	wall.set_voxel(1,1,1,1,VoxelBuffer.CHANNEL_COLOR)
	_ok(journal.apply_palette(wall,Vector3i.ZERO,2,PackedInt32Array([1,1,1,1,2]))==1
		and journal.plan_patch(2,patch[1],Vector3i.ZERO,Vector3i(4,4,4))[2]==1
		and RivenEditJournal.floor_support(wall)==PackedInt32Array([1,0,0]),"Finish preserves floor support")
	var debris := RivenDebrisBudget.new()
	_ok(debris.begin(16, 5, 0, 0, 0).is_empty(), "No debris allocation without a budget")
	_ok(debris.begin(16, 5, 0, 33554432, 0).fragments == 16384, "Conservative first burst")
	_ok(debris.advance(100000) == 6 and debris.pending() == 6, "Keep unsent physics ticks")
	_ok(debris.begin(-1, 5, 0, 33554432, 0).is_empty() and debris.pending() == 6,
		"A negative debris site count leaves the active burst intact")
	_ok(debris.finish(12000) and debris.begin(16, 5, 0, 33554432, 0).pitch_mm == 128,
		"Backlog coarsens the next burst")

	var router := RivenSurfaceScheduler.new()
	_ok(router.configure_probes(0) and router.configure_probes(1) and router.configure_probes(2),
		"Surface scheduler accepts periodic, disabled and adaptive probes")
	_ok(not router.configure_probes(-1) and not router.configure_probes(3),
		"Surface scheduler rejects unknown probe modes")
	var fallback := router.request(1, false, 0, 0, 0, 16667, 3)
	_ok(fallback.path == "cpu" and not fallback.probe and router.finish(fallback.ticket, true, 10, 8000),
		"Missing GPU still routes to CPU with adaptive probes")

	# 2. Instantiate a terrain and inspect its #[func] API.
	var terrain := ClassDB.instantiate("VoxelTerrain") as Node
	_ok(terrain != null, "VoxelTerrain instantiated")
	if terrain:
		var v: String = terrain.get_version()
		_ok(v.length() > 0, "get_version() returns '%s'" % v)
		_ok(int(terrain.get_lod_count()) >= 1, "get_lod_count() >= 1 (got %d)" % int(terrain.get_lod_count()))

		# 3. Assign a generator resource (wires up the generator property).
		var gen := ClassDB.instantiate("VoxelGeneratorWaves") as Resource
		_ok(gen != null, "VoxelGeneratorWaves instantiated")
		if gen:
			terrain.set_generator(gen)
			var got = terrain.get_generator()
			_ok(got != null, "set_generator/get_generator round-trips resource")

		# 4. Voxel read/write API (edition surface). NOTE: set_voxel_sdf returns
		#    false and get_voxel_sdf returns 0.0 until the terrain's _ready() has
		#    run (which initialises the core). _ready() does NOT fire
		#    synchronously from add_child in a SceneTree --script run (it runs on
		#    the next idle frame, but this script exits in _ready). So here we can
		#    only assert the *honest* not-ready behaviour; the real edit path is
		#    exercised in runtime_scene.tscn, which pumps real frames.
		var set_ok = bool(terrain.set_voxel_sdf(0, 0, 0, -1.0))
		var sdf = float(terrain.get_voxel_sdf(0, 0, 0))
		_ok(set_ok == false and sdf == 0.0,
			"set/get_voxel_sdf correctly report not-ready before _ready (set=%s sdf=%f)" % [set_ok, sdf])
		_ok(
			terrain.has_method("flush_pending_saves")
			and bool(terrain.flush_pending_saves()) == false,
			"flush_pending_saves() is registered and safely reports not-ready"
		)

		# 5. Bounds querying: the node's setting, rounded outwards to whole data
		#    blocks, and at least one data block wide on each axis. It is the
		#    volume the terrain streams within once ready.
		terrain.set_bounds(AABB(Vector3(-10.2, 0.0, 5.7), Vector3(20.4, 30.0, 10.0)))
		var bounds: AABB = terrain.get_bounds()
		_ok(
			bounds.position == Vector3(-16.0, 0.0, 0.0)
			and bounds.size == Vector3(32.0, 32.0, 32.0),
			"get_bounds() returns the assigned bounds snapped to data blocks (got %s)" % bounds
		)

		# 6. Collision/material properties round-trip.
		terrain.set_generate_collision(true)
		_ok(bool(terrain.get_generate_collision()) == true, "generate_collision round-trips true")
		var mat := StandardMaterial3D.new()
		terrain.set_material_override(mat)
		_ok(terrain.get_material_override() == mat, "material_override round-trips resource")

		terrain.queue_free()

	# 7. A pure-data resource: VoxelBuffer allocate + write/read a voxel.
	var buf: RefCounted = ClassDB.instantiate("VoxelBuffer")
	_ok(buf != null, "VoxelBuffer instantiated")
	if buf:
		buf.create(16, 16, 16)
		# Canonical order: value first, channel last and optional.
		buf.set_voxel(7, 0, 0, 0)
		var iv = buf.get_voxel(0, 0, 0)
		_ok(int(iv) == 7, "VoxelBuffer set_voxel/get_voxel round-trips (got %d)" % int(iv))
		buf.set_block_metadata("chunk")
		_ok(str(buf.get_block_metadata()) == "chunk", "VoxelBuffer block metadata round-trips")
		buf.set_voxel_metadata(Vector3i(1, 2, 3), 42)
		_ok(int(buf.get_voxel_metadata(Vector3i(1, 2, 3))) == 42, "VoxelBuffer voxel metadata round-trips")
		buf.set_voxel_metadata(Vector3i(1, 2, 3), null)
		_ok(buf.get_voxel_metadata(Vector3i(1, 2, 3)) == null, "VoxelBuffer set_voxel_metadata(null) drops the entry")
		buf.set_voxel_metadata(Vector3i(4, 5, 6), "kept")
		buf.clear_voxel_metadata()
		_ok(
			buf.get_voxel_metadata(Vector3i(4, 5, 6)) == null and str(buf.get_block_metadata()) == "chunk",
			"VoxelBuffer clear_voxel_metadata erases voxel values and keeps the block value"
		)

	# 8. Name-like properties: `VoxelInstanceLibraryItem.name` is the
	# upstream property (with `set_item_name`/`get_item_name` accessors) and
	# `VoxelBlockyType.unique_name` its canonical counterpart. A
	# `VoxelGraphFunction` has no name of its own upstream; its nodes have.
	var graph_function: Resource = ClassDB.instantiate("VoxelGraphFunction")
	_ok(graph_function != null, "VoxelGraphFunction instantiated")
	if graph_function:
		var graph_node: int = graph_function.create_node(graph_function.NODE_INPUT_X, Vector2.ZERO, 0)
		graph_function.set_node_name(graph_node, "smoke_node")
		_ok(
			graph_node == 1 and graph_function.get_node_name(graph_node) == "smoke_node",
			"VoxelGraphFunction names a node it created"
		)
		_ok(
			graph_function.has_method("get_main_function") == false and graph_function.has_signal("node_name_changed"),
			"VoxelGraphFunction registers its signal, and no method of the generator"
		)
	var instance_item: Resource = ClassDB.instantiate("VoxelInstanceLibraryItem")
	_ok(instance_item != null, "VoxelInstanceLibraryItem instantiated")
	if instance_item:
		instance_item.set_item_name("smoke_item")
		_ok(
			instance_item.get_item_name() == "smoke_item" and instance_item.name == "smoke_item",
			"VoxelInstanceLibraryItem name round-trips via its property and accessors"
		)
	var blocky_type: Resource = ClassDB.instantiate("VoxelBlockyType")
	_ok(blocky_type != null, "VoxelBlockyType instantiated")
	if blocky_type:
		blocky_type.set_unique_name(&"smoke_type")
		_ok(blocky_type.get_unique_name() == &"smoke_type", "VoxelBlockyType unique name round-trips via class accessors")

	# 9. Canonical property names are visible to GDScript on every class that
	#    had them registered under a Rust-specific name.
	var expected := {
		"VoxelTerrain": [
			"area_edit_notification_enabled", "block_enter_notification_enabled",
			"debug_draw_enabled", "debug_draw_shadow_occluders",
			"debug_draw_visual_and_collision_blocks", "debug_draw_volume_bounds",
			"debug_draw_voxel_metadata", "use_gpu_generation",
			"generate_collisions", "material_override",
		],
		"VoxelLodTerrain": [
			"lod_count", "lod_distance", "material", "debug_draw_enabled",
			"debug_draw_octree_nodes", "debug_draw_voxel_metadata",
			"debug_draw_viewer_clipboxes",
		],
		"VoxelRaycastResult": ["normal", "position", "previous_position"],
		"VoxelBlockyLibrary": ["models"],
		"VoxelBlockyTypeLibrary": ["_id_map_data"],
		"VoxelColorPalette": ["colors", "data"],
		"VoxelFormat": ["_data"],
		"VoxelStreamMemory": ["compression_mode", "save_generator_output"],
		"VoxelStreamRegionFiles": ["block_checksums"],
		"VoxelToolBuffer": ["value", "channel", "mode", "eraser_value", "sdf_scale"],
	}
	for voxel_class in expected:
		var instance: Object = ClassDB.instantiate(voxel_class)
		if instance == null:
			_ok(false, "%s instantiated for property checks" % voxel_class)
			continue
		var registered := {}
		for property in instance.get_property_list():
			registered[property.name] = true
		var absent: Array[String] = []
		for property_name in expected[voxel_class]:
			if not registered.has(property_name):
				absent.append(property_name)
		_ok(
			absent.is_empty(),
			"%s registers its canonical properties%s" % [voxel_class, "" if absent.is_empty() else " (absent %s)" % ", ".join(absent)]
		)
		if instance is Node:
			instance.free()

	# 10. Scene-item instancing: a scene-typed item spawns real Node3D children
	#    per instance (R5), with type flipping and root validation.
	var instancer := ClassDB.instantiate("VoxelInstancer") as Node
	_ok(instancer != null, "VoxelInstancer instantiated")
	if instancer:
		add_child(instancer)
		var item_index := int(instancer.add_item("trees", 1.0, 1.0, 1.0))
		_ok(item_index == 0, "VoxelInstancer.add_item returns index 0")

		# Build a PackedScene whose root is a Node3D, and one whose root is a
		# plain Node (must be rejected).
		var good_root := Node3D.new()
		var good_scene := PackedScene.new()
		var pack_ok := good_scene.pack(good_root)
		good_root.free()
		_ok(pack_ok == OK, "Node3D-rooted helper scene packs")
		var bad_root := Node.new()
		var bad_scene := PackedScene.new()
		bad_scene.pack(bad_root)
		bad_root.free()

		instancer.set_item_scene(item_index, bad_scene)
		_ok(instancer.get_item_scene(item_index) == null,
			"set_item_scene rejects a non-Node3D scene root")
		instancer.set_item_scene(item_index, good_scene)
		_ok(instancer.get_item_scene(item_index) == good_scene,
			"set_item_scene/get_item_scene round-trip")

		var count := int(instancer.scatter_test(4))
		_ok(count == 4, "scatter_test returns 4 (got %d)" % count)
		# Assert by class and transform, not node names (naming is an
		# implementation detail): scatter_test places instances at x = 0..3.
		var scene_children := 0
		var positions := {}
		for child in instancer.get_children():
			if child is Node3D:
				scene_children += 1
				positions[int(roundf(child.position.x))] = true
		_ok(scene_children == 4,
			"scene item spawns one real Node3D per instance (got %d)" % scene_children)
		_ok(
			positions.has(0) and positions.has(1) and positions.has(2) and positions.has(3),
			"scene instances are placed at their scatter positions (x set: %s)" % str(positions.keys())
		)

		# Assigning a mesh flips the item back to MultiMesh and clears the scene.
		var mesh := BoxMesh.new()
		instancer.set_item_mesh(item_index, mesh)
		_ok(instancer.get_item_scene(item_index) == null,
			"set_item_mesh clears the scene slot")
		_ok(int(instancer.scatter_test(2)) == 2, "MultiMesh path still scatters after the flip")

		instancer.queue_free()

	# 11. FastNoise2.generate_image fills an uncompressed Image with
	#     grayscale noise pixels (R9 smoke coverage).
	fastnoise2_generate_image_writes_pixels()
	fastnoise2_encoded_node_tree()

	# 12. VoxelBlockSerializer round-trips a VoxelBuffer through an
	#     LZ4-compressed PackedByteArray (R9 smoke coverage: pinned static API).
	block_serializer_round_trips_bytes()
	properties_reach_the_inspector_or_a_file()


	# 13. A property declares the setter and getter Godot calls for it. A
	#     script written against upstream calls them by name, so they must be
	#     the names upstream binds, whatever the Rust functions are called.
	#     (`api/compare_upstream.py` checks them all; these are the ones a
	#     port once named otherwise.)
	var upstream_accessors := [
		["VoxelTerrain", "is_automatic_loading_enabled"],
		["VoxelTerrain", "set_automatic_loading_enabled"],
		["VoxelTerrain", "set_mesh_block_size"],
		["VoxelTerrain", "get_generator_use_gpu"],
		["VoxelTerrain", "set_generator_use_gpu"],
		["VoxelLodTerrain", "debug_get_draw_shadow_occluders"],
		["VoxelLodTerrain", "debug_set_draw_shadow_occluders"],
		["VoxelBlockyModel", "get_color"],
		["VoxelBlockyModel", "set_color"],
		["VoxelInstanceLibraryMultiMeshItem", "_get_mesh_lod0"],
		["VoxelInstanceLibraryMultiMeshItem", "_set_mesh_lod3"],
		["VoxelInstanceLibraryMultiMeshItem", "_get_mesh_lod1_distance_ratio"],
		["VoxelInstanceLibraryMultiMeshItem", "_set_mesh_lod_distance_ratios"],
	]
	var unnamed := []
	for entry: Array in upstream_accessors:
		if not ClassDB.class_has_method(entry[0], entry[1], true):
			unnamed.append("%s.%s" % [entry[0], entry[1]])
	_ok(
		unnamed.is_empty(),
		"properties answer to the accessors upstream binds (%d checks)" % upstream_accessors.size()
		if unnamed.is_empty() else
		"accessors upstream binds are missing: %s" % str(unnamed))

	print("=== result: %d failure(s) ===" % failures)
	get_tree().quit(1 if failures > 0 else 0)

## FastNoise2.generate_image must write grayscale noise into an uncompressed
## image: pixels change from a sentinel fill and stay gray (r == g == b).
func fastnoise2_generate_image_writes_pixels() -> void:
	var noise := ClassDB.instantiate("FastNoise2") as Resource
	_ok(noise != null, "FastNoise2 instantiated")
	if noise == null:
		return
	noise.set_seed(20260819)
	var img := Image.create_empty(16, 16, false, Image.FORMAT_RGBA8)
	var sentinel := Color(1.0, 0.0, 1.0, 1.0)
	img.fill(sentinel)
	noise.generate_image(img, false)
	var c: Color = img.get_pixel(0, 0)
	_ok(c != sentinel, "generate_image wrote pixel (0,0) (got %s)" % str(c))
	_ok(c.r == c.g and c.g == c.b, "written pixel is grayscale (r==g==b)")

	# FastNoise2 scalar samples from the pinned 44ef4bf1 C++ build.
	noise.seed = 1337
	noise.period = 8.0
	var floats := Image.create_empty(12, 8, false, Image.FORMAT_RF)
	noise.generate_image(floats, false)
	_ok(is_equal_approx(floats.get_pixel(5, 1).r, noise.sample_2d(5, 1) * 0.5 + 0.5),
		"ordinary pixels use a fixed intensity scale")
	noise.generate_image(floats, true)
	_ok(is_equal_approx(floats.get_pixel(5, 1).r, 0.078129977),
		"tileable images sample the same circular domain as GenTileable2D")
	noise.noise_type = FastNoise2.TYPE_CELLULAR
	noise.cellular_distance_function = FastNoise2.CELLULAR_DISTANCE_EUCLIDEAN_SQ
	noise.cellular_return_type = FastNoise2.CELLULAR_RETURN_INDEX_0_ADD_1
	noise.cellular_jitter = 0.63
	noise.cellular_index0 = 2
	noise.cellular_index1 = 3
	_ok(is_equal_approx(noise.get_noise_2d_single(Vector2(3.125, -11.75)), 1.76975083)
		and is_equal_approx(noise.get_noise_3d_single(Vector3(3.125, -11.75, 5.25)), 1.47340894),
		"cellular distance adds the third and fourth nearest distances")
	noise.noise_type = FastNoise2.TYPE_CELLULAR_VALUE
	noise.cellular_distance_function = FastNoise2.CELLULAR_DISTANCE_MAX_AXIS
	noise.cellular_jitter = 2.0
	noise.cellular_index0 = 1
	_ok(is_equal_approx(noise.sample_2d(3.125, -11.75), 0.5161832),
		"cellular value selects the second nearest cell by maximum axis")
	for format in [Image.FORMAT_R8, Image.FORMAT_RG8, Image.FORMAT_RGB8, Image.FORMAT_RGBA8, Image.FORMAT_RF]:
		var expected := Image.create_empty(13, 9, false, format)
		var actual := Image.create_empty(13, 9, false, format)
		for y in 9:
			for x in 13:
				var intensity: float = 0.5 * noise.sample_2d(x, y) + 0.5
				expected.set_pixel(x, y, Color(intensity, intensity, intensity, 1.0))
		noise.generate_image(actual, false)
		_ok(actual.get_data() == expected.get_data(),
			"bulk upload matches Godot pixel conversion for format %d" % format)
	noise.fractal_octaves = 500
	noise.cellular_index1 = 50
	_ok(noise.fractal_octaves == 32 and noise.cellular_index1 == 3 and noise.cellular_jitter == 1.0,
		"FastNoise2 limits octaves, cell indices and jitter")
	noise.remap_enabled = true
	noise.remap_output_min = 3.0
	noise.remap_output_max = 3.0
	noise.generate_image(floats, true)
	_ok(floats.get_pixel(5, 1).r == 2.0, "a constant remap keeps its HDR intensity")
	# Compare against the running engine. Half intensity maps to 127 on
	# 4.7 and 128 on 4.8. The same extension must also saturate HDR values.
	for format in [Image.FORMAT_R8, Image.FORMAT_RG8, Image.FORMAT_RGB8, Image.FORMAT_RGBA8]:
		var expected := Image.create_empty(3, 2, false, format)
		var actual := Image.create_empty(3, 2, false, format)
		var matches := true
		for intensity: float in [-0.5, 0.25, 0.5, 1.5]:
			noise.remap_output_min = 2.0 * intensity - 1.0
			noise.remap_output_max = noise.remap_output_min
			for y in 2:
				for x in 3:
					expected.set_pixel(x, y, Color(intensity, intensity, intensity, 1.0))
			noise.generate_image(actual, true)
			matches = matches and actual.get_data() == expected.get_data()
		_ok(matches, "tileable byte conversion at half intensity and beyond SDR for format %d" % format)

## The scalar 44ef4bf1 fixture uses a scaled fractal and a multiply.
## Its Perlin and Add nodes are shared through back-references.
func fastnoise2_encoded_node_tree() -> void:
	var noise := FastNoise2.new()
	noise.noise_type = FastNoise2.TYPE_ENCODED_NODE_TREE
	noise.seed = 1337
	noise.period = 95.0
	noise.fractal_type = FastNoise2.FRACTAL_PING_PONG
	noise.terrace_enabled = true
	noise.remap_enabled = true
	noise.remap_output_max = 70.0
	noise.encoded_node_tree = "EwAAAAA+GwANAAMAAAAAAABAGQAIAAEHAAH//wEAAAAAAAAB//8CAA=="
	noise.update_generator()
	_ok(noise.get_simd_level() == FastNoise2.SIMD_SCALAR,
		"a valid serialized generator selects the scalar backend")
	_ok(absf(noise.sample_2d(3.125, -11.75) - 0.025348941) < 1e-7
		and absf(noise.sample_3d(3.125, -11.75, 5.25) - 0.013441853) < 1e-7,
		"an encoded tree owns its own scale and transforms")
	var image := Image.create_empty(12, 8, false, Image.FORMAT_RF)
	noise.generate_image(image, true)
	_ok(absf(image.get_pixel(5, 1).r - 0.510166942) < 1e-7,
		"encoded generators also drive tileable images")
	var graph := VoxelGeneratorGraph.new()
	var function: VoxelGraphFunction = graph.get_main_function()
	var output := function.create_node(function.NODE_OUTPUT_SDF, Vector2.ZERO, 0)
	var node := function.create_node(function.NODE_FAST_NOISE_2_3D, Vector2.ZERO, 0)
	function.set_node_param(node, 0, noise)
	function.add_connection(node, 0, output, 0)
	_ok(absf(graph.compile_and_sample(3.125, -11.75, 5.25) - 0.013441853) < 1e-7,
		"a graph uses the decoded tree of its FastNoise2 resource")
	for invalid in ["", "AA", "KgA=", "//8AAA=="]:
		noise.encoded_node_tree = invalid
		_ok(noise.get_simd_level() == FastNoise2.SIMD_NULL,
			"an invalid encoded tree invalidates the previous generator")
	noise.encoded_node_tree = "AAAAAIA/"
	_ok(noise.sample_2d(3.125, -11.75) == 1.0,
		"a replacement tree restores sampling without a stale cached value")

## VoxelBlockSerializer's pinned static API must round-trip a buffer through
## an LZ4-compressed PackedByteArray: serialize produces non-empty bytes and
## deserializing them into a fresh buffer restores the written voxel.
func block_serializer_round_trips_bytes() -> void:
	var buf: RefCounted = ClassDB.instantiate("VoxelBuffer")
	_ok(buf != null, "VoxelBuffer instantiated for serialization")
	if buf == null:
		return
	buf.create(8, 8, 8)
	# Canonical order: value first, channel last and optional.
	buf.set_voxel(5, 2, 3, 4)

	var data: PackedByteArray = VoxelBlockSerializer.serialize_to_byte_array(buf, 1)
	_ok(data.size() > 0,
		"serialize_to_byte_array(LZ4) returns non-empty bytes (got %d)" % data.size())

	var restored: RefCounted = ClassDB.instantiate("VoxelBuffer")
	VoxelBlockSerializer.deserialize_from_byte_array(data, restored, true)
	var value = restored.get_voxel(2, 3, 4, 0)
	_ok(int(value) == 5,
		"deserialize_from_byte_array restores the voxel (got %d)" % int(value))


## A property the extension declares reaches the inspector, a file, or
## both. A gdext `#[var]` alone has usage NONE: it does neither, which once
## hid every setting of every class from the editor and from saved scenes.
## Upstream's deliberate exceptions (saved-only data, editor-only debug
## switches) and its hints hold here too.
func properties_reach_the_inspector_or_a_file() -> void:
	var hidden := []
	var checked := 0
	var types: PackedStringArray = ClassDB.get_class_list()
	for type in types:
		if int(ClassDB.class_get_api_type(type)) != ClassDB.API_EXTENSION:
			continue
		for p in ClassDB.class_get_property_list(type, true):
			var usage := int(p.usage)
			if (usage & PROPERTY_USAGE_GROUP) != 0:
				continue # a heading, not a property
			checked += 1
			if (usage & (PROPERTY_USAGE_EDITOR | PROPERTY_USAGE_STORAGE)) == 0:
				hidden.append("%s.%s" % [type, p.name])
	_ok(hidden.is_empty(), "%d declared properties are shown in the inspector or saved (%s)" % [checked, hidden])
	_ok(checked > 400, "every class takes part (%d properties)" % checked)

	var viewer := ClassDB.class_get_property_list("VoxelViewer", true)
	_ok(_has_usage(viewer, "view_distance", PROPERTY_USAGE_EDITOR | PROPERTY_USAGE_STORAGE), "a viewer's view distance is both shown and saved")
	var terrain := ClassDB.class_get_property_list("VoxelTerrain", true)
	_ok(_hint(terrain, "collision_layer") == [PROPERTY_HINT_LAYERS_3D_PHYSICS, ""], "a terrain's collision layer is a 3D physics layers field")
	_ok(_hint(terrain, "gi_mode") == [PROPERTY_HINT_ENUM, "Disabled,Static (VoxelGI/SDFGI/LightmapGI),Dynamic (VoxelGI only)"], "its GI mode a dropdown with upstream's items")
	_ok(_hint(terrain, "generator") == [PROPERTY_HINT_RESOURCE_TYPE, "Resource"], "and its generator a resource field")
	_ok(_has_usage(terrain, "debug_draw_enabled", PROPERTY_USAGE_EDITOR), "debug drawing is shown but not saved, as upstream")
	_ok(not _has_usage(terrain, "debug_draw_enabled", PROPERTY_USAGE_STORAGE), "and stays out of scenes")
	var format := ClassDB.class_get_property_list("VoxelFormat", true)
	_ok(_has_usage(format, "_data", PROPERTY_USAGE_STORAGE), "a format is saved through its data")
	_ok(not _has_usage(format, "_data", PROPERTY_USAGE_EDITOR), "which the inspector leaves alone")
	_ok(_hint(format, "type_depth") == [PROPERTY_HINT_ENUM, "8bit,16bit,32bit"], "while its channel depths are dropdowns")
	# This port's own switch of the region files: shown, saved, off by default.
	var region_files := ClassDB.class_get_property_list("VoxelStreamRegionFiles", true)
	_ok(_has_usage(region_files, "block_checksums", PROPERTY_USAGE_EDITOR | PROPERTY_USAGE_STORAGE), "a region files stream shows and saves `block_checksums`")
	_ok(ClassDB.class_has_method("VoxelStreamRegionFiles", "get_block_checksums") and ClassDB.class_has_method("VoxelStreamRegionFiles", "set_block_checksums"), "and answers to the accessors of `block_checksums`")
	var unsummed: Resource = ClassDB.instantiate("VoxelStreamRegionFiles")
	_ok(unsummed != null and unsummed.get("block_checksums") == false, "`block_checksums` is off on a fresh region files stream")
	# This port's own switch of the terrains: shown, saved, on by default.
	for type in ["VoxelTerrain", "VoxelLodTerrain"]:
		var own := ClassDB.class_get_property_list(type, true)
		_ok(_has_usage(own, "retain_mesh_geometry", PROPERTY_USAGE_EDITOR | PROPERTY_USAGE_STORAGE), "a %s shows and saves `retain_mesh_geometry`" % type)
		_ok(ClassDB.class_has_method(type, "get_retain_mesh_geometry") and ClassDB.class_has_method(type, "set_retain_mesh_geometry"), "and answers to the accessors of `retain_mesh_geometry`")
	var retaining: Node = ClassDB.instantiate("VoxelTerrain")
	var fresh: Variant = retaining.get("retain_mesh_geometry")
	retaining.set("retain_mesh_geometry", false)
	var off: Variant = [retaining.get("retain_mesh_geometry"), retaining.call("get_retain_mesh_geometry")]
	retaining.call("set_retain_mesh_geometry", true)
	_ok(
		fresh == true and off == [false, false] and retaining.get("retain_mesh_geometry") == true,
		"`retain_mesh_geometry` is on on a fresh terrain, off by its property and on again by its accessor: %s, %s, %s" % [fresh, str(off), str(retaining.get("retain_mesh_geometry"))]
	)
	retaining.free()
	# The headings sit where upstream puts its groups, ahead of the properties.
	var names := []
	for p in terrain:
		names.append(p.name)
	_ok(names.find("Bounds") != -1 and names.find("Bounds") < names.find("bounds") and names.find("Collisions") < names.find("generate_collisions"), "a terrain's properties are grouped as upstream groups them")
	# Dynamic properties are listed by the instance only.
	var cube: Resource = ClassDB.instantiate("VoxelBlockyModelCube")
	_ok(_is_saved(cube, "tile_top") and _is_saved(cube, "material_override_0"), "a cube's dynamic `tile_top` and `material_override_0` are saved with it")


func _has_usage(properties: Array, name: String, flag: int) -> bool:
	for p in properties:
		if p.name == name:
			return (int(p.usage) & flag) == flag
	return false


func _hint(properties: Array, name: String) -> Array:
	for p in properties:
		if p.name == name:
			return [int(p.hint), String(p.hint_string)]
	return []


func _is_saved(object: Object, name: String) -> bool:
	for p in object.get_property_list():
		if p.name == name:
			return (int(p.usage) & PROPERTY_USAGE_STORAGE) != 0
	return false
