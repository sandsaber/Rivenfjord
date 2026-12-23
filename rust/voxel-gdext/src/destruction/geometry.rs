//! Copy only plain vertex attributes across the worker boundary. Godot mesh
//! resources, their materials and all RenderingServer calls stay on the main thread.
use godot::classes::{
    mesh::{ArrayType, PrimitiveType},
    ArrayMesh, Mesh,
};
use godot::prelude::*;
use voxel_core::destruction::{
    mesh::Slot,
    publication::PublishedTile,
    source::{SourceTriangle, MAX_SOURCE_TRIANGLES},
};
use voxel_core::math::Vector3f;

pub(super) fn core(p: Vector3) -> Vector3f {
    Vector3f::new(p.x, p.y, p.z)
}
pub(super) fn gd(p: Vector3f) -> Vector3 {
    Vector3::new(p.x, p.y, p.z)
}

pub(super) fn extract(
    mesh: &Gd<Mesh>,
    scale: Vector3,
) -> Result<Vec<SourceTriangle>, &'static str> {
    if !scale.is_finite() || scale.x == 0.0 || scale.y == 0.0 || scale.z == 0.0 {
        return Err("mesh scale must be finite and nonzero");
    }
    if !(1..=256).contains(&mesh.get_surface_count()) {
        return Err("expected 1 to 256 triangle surfaces");
    }
    let mut faces = Vec::new();
    let array_mesh = mesh.clone().try_cast::<ArrayMesh>().ok();
    for surface in 0..mesh.get_surface_count() {
        if let Some(model) = &array_mesh {
            if model.surface_get_primitive_type(surface) != PrimitiveType::TRIANGLES {
                return Err("expected triangle surfaces");
            }
        }
        let arrays = mesh.surface_get_arrays(surface);
        let at = |ty: ArrayType| arrays.get(ty.ord() as usize).unwrap_or_else(Variant::nil);
        let positions = at(ArrayType::VERTEX)
            .try_to::<PackedVector3Array>()
            .map_err(|_| "missing positions")?;
        let indices = at(ArrayType::INDEX)
            .try_to::<PackedInt32Array>()
            .unwrap_or_default();
        let uv = at(ArrayType::TEX_UV)
            .try_to::<PackedVector2Array>()
            .unwrap_or_default();
        let uv2 = at(ArrayType::TEX_UV2)
            .try_to::<PackedVector2Array>()
            .unwrap_or_default();
        let colors = at(ArrayType::COLOR)
            .try_to::<PackedColorArray>()
            .unwrap_or_default();
        let positions = positions.as_slice();
        let indices = indices.as_slice();
        let uv = uv.as_slice();
        let uv2 = uv2.as_slice();
        let colors = colors.as_slice();
        let len = if indices.is_empty() {
            positions.len()
        } else {
            indices.len()
        };
        if len == 0
            || !len.is_multiple_of(3)
            || faces.len() + len / 3 > MAX_SOURCE_TRIANGLES
            || (!uv.is_empty() && uv.len() != positions.len())
            || (!uv2.is_empty() && uv2.len() != positions.len())
            || (!colors.is_empty() && colors.len() != positions.len())
        {
            return Err("invalid or oversized triangle attributes");
        }
        faces
            .try_reserve(len / 3)
            .map_err(|_| "triangle allocation failed")?;
        for start in (0..len).step_by(3) {
            let mut face = SourceTriangle {
                vertices: [Vector3f::zero(); 3],
                uv: [[0.0; 2]; 3],
                uv2: (!uv2.is_empty()).then_some([[0.0; 2]; 3]),
                colors: [[1.0; 4]; 3],
                surface: surface as u16,
            };
            for corner in 0..3 {
                let n = start + corner;
                let i = indices.get(n).map_or(n, |i| *i as usize);
                let p = positions.get(i).ok_or("triangle index out of bounds")?;
                face.vertices[corner] = core(*p * scale);
                if let Some(tex) = uv.get(i) {
                    face.uv[corner] = [tex.x, tex.y];
                }
                if let Some(values) = &mut face.uv2 {
                    values[corner] = [uv2[i].x, uv2[i].y];
                }
                if let Some(c) = colors.get(i) {
                    face.colors[corner] = [c.r, c.g, c.b, c.a];
                }
            }
            faces.push(face);
        }
    }
    Ok(faces)
}

pub(super) fn upload(tile: &PublishedTile, collision: bool, reduce_planar: bool) -> VarDictionary {
    let mut out = VarDictionary::new();
    let c = tile.coordinate;
    out.set("coord", Vector3i::new(c.x, c.y, c.z));
    let mut slots = PackedInt32Array::new();
    if tile.surfaces.is_empty() {
        out.set("mesh", &Variant::nil());
    } else {
        let mut mesh = ArrayMesh::new_gd();
        let reduced = (collision && reduce_planar)
            .then(|| tile.reduced_collision_faces())
            .flatten();
        let original_collision = collision && reduced.is_none();
        let mut faces: PackedVector3Array = reduced
            .map(|positions| positions.into_iter().map(gd).collect())
            .unwrap_or_default();
        for (&slot, vertices) in &tile.surfaces {
            let positions: PackedVector3Array = vertices.iter().map(|v| gd(v.position)).collect();
            let indices = tile.indices.get(&slot);
            // Static collision normally keeps every original triangle,
            // independently of whether visual attributes were welded.
            if original_collision {
                if let Some(indices) = indices {
                    let expanded: PackedVector3Array = indices
                        .iter()
                        .map(|&i| gd(vertices[i as usize].position))
                        .collect();
                    faces.extend_array(&expanded);
                } else {
                    faces.extend_array(&positions);
                }
            }
            let normals: PackedVector3Array = vertices.iter().map(|v| gd(v.normal)).collect();
            let tangents: PackedFloat32Array = vertices.iter().flat_map(|v| v.tangent).collect();
            let colors: PackedColorArray = vertices
                .iter()
                .map(|v| Color::from_rgba(v.color[0], v.color[1], v.color[2], v.color[3]))
                .collect();
            let uvs: PackedVector2Array = vertices
                .iter()
                .map(|v| Vector2::new(v.uv[0], v.uv[1]))
                .collect();
            let mut arrays = VarArray::new();
            for entry in [
                positions.to_variant(),
                normals.to_variant(),
                tangents.to_variant(),
                colors.to_variant(),
                uvs.to_variant(),
            ] {
                arrays.push(&entry);
            }
            if let Some(values) = tile.secondary_uv.get(&slot) {
                let uv2: PackedVector2Array =
                    values.iter().map(|p| Vector2::new(p[0], p[1])).collect();
                arrays.push(&uv2.to_variant());
            }
            while arrays.len() < ArrayType::MAX.ord() as usize {
                arrays.push(&Variant::nil());
            }
            if let Some(indices) = indices {
                let packed: PackedInt32Array = indices.iter().map(|&i| i as i32).collect();
                arrays.set(ArrayType::INDEX.ord() as usize, &packed.to_variant());
            }
            mesh.add_surface_from_arrays_ex(PrimitiveType::TRIANGLES, &arrays)
                .done();
            slots.push(match slot {
                Slot::Interior => -1,
                Slot::Built(id) => -1 - i32::from(id),
                Slot::Original(id) => i32::from(id),
            });
        }
        out.set("mesh", &mesh);
        if collision {
            out.set("faces", &faces);
        }
    }
    out.set("slots", &slots);
    out
}
