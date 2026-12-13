@tool
extends Resource
## Serialized RivenVolume blueprint. Save this resource as .res to share one
## bake across scenes. The native loader verifies the source mesh and scale.

@export_storage var data: PackedByteArray
@export_storage var pitch: float
@export_storage var margin: int
@export_storage var adaptive: bool
