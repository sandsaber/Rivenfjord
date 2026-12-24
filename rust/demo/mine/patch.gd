extends RefCounted
## One owner, one fixed padded colour buffer. Zero is air, all finishes are opaque.
const MESH := 1
const COLLIDER := 2
const SUPPORT := 4
const FULL := MESH | COLLIDER | SUPPORT
var cursor := -1
var support := PackedInt32Array()


func prepare(logbook: RivenEditJournal, cells: VoxelBuffer, mesher: VoxelMesherCubes,
		origin: Vector3i, size: Vector3i, slot: int) -> Dictionary:
	var plan := logbook.plan_patch(slot,cursor,origin,size)
	if plan.is_empty():
		return {}
	var job := build(cells,mesher,plan[2])
	job.ticket = plan[0]
	job.cursor = plan[1]
	return job


static func build(cells: VoxelBuffer, mesher: VoxelMesherCubes, work: int) -> Dictionary:
	var job := {"work":work}
	if work & COLLIDER:
		var pair := mesher.build_mesh_with_collision(cells)
		job.mesh = pair.get("mesh")
		job.shape = pair.get("shape")
	elif work & MESH:
		job.mesh = mesher.build_mesh(cells,[],{})
	if work & SUPPORT:
		job.support = RivenEditJournal.floor_support(cells)
	return job


func publish(job: Dictionary, logbook: RivenEditJournal, slot: int,
		surface: MeshInstance3D, collider: CollisionShape3D) -> bool:
	if job.is_empty() or (job.work & SUPPORT and job.support.size()!=3):
		return false
	if logbook and not logbook.accept(slot,job.ticket):
		return false
	if job.work & MESH:
		surface.mesh = job.mesh
	if job.work & COLLIDER:
		collider.shape = job.shape
	if job.work & SUPPORT:
		support = job.support
	if logbook:
		cursor = job.cursor
	return true
