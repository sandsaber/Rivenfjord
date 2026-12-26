//! Same edits and cart dimensions as demo/tools/journal_wall.gd.
use glam::Vec3;
use std::{
    fs,
    io::{self, Read, Write},
    path::Path,
};
use voxel_core::{
    edition::journal::apply_palette,
    math::{Color8, Vector3i},
    meshers::{
        cubes::{arrays::CubesArrays, palette::ColorPalette},
        CubesColorMode, CubesMesher, MesherInput, MesherOutput, SurfaceArrays, VoxelMesher,
    },
    storage::{ChannelId, VoxelBuffer},
    streams::{
        block_serializer::{deserialize_with_limits, serialize},
        DecodeLimits,
    },
};

const ORIGIN: [i32; 3] = [7, -1, 14];
const BOUNDS: [([i32; 3], [i32; 3]); 6] = [
    ([8, 0, 15], [24, 12, 17]),
    ([15, 2, 15], [16, 3, 16]),
    ([13, 0, 15], [19, 6, 16]),
    ([14, 0, 15], [18, 5, 17]),
    ([14, 0, 15], [18, 5, 17]),
    ([15, 2, 16], [16, 3, 17]),
];
const MAX_FILE: usize = 65536;
const MAGIC: &[u8] = b"RFW1";

fn invalid() -> io::Error {
    io::Error::other("invalid rail wall or edit")
}

fn size() -> Vector3i {
    Vector3i::new(18, 14, 4)
}

fn edit(buffer: &mut VoxelBuffer, step: u8) -> io::Result<usize> {
    let &([x0, y0, z0], [x1, y1, z1]) = BOUNDS.get(step as usize).ok_or_else(invalid)?;
    let mut batch = Vec::new();
    for x in x0..x1 {
        for y in y0..y1 {
            for z in z0..z1 {
                let old = buffer.get_voxel(
                    x - ORIGIN[0],
                    y - ORIGIN[1],
                    z - ORIGIN[2],
                    ChannelId::Color.index(),
                );
                let next = match step {
                    0 => 1 + (x * 17 + y * 7 + z * 13 + x * y * 3) % 6,
                    1 => 8,
                    5 => 7,
                    _ => 0,
                };
                batch.extend([x, y, z, old as i32, next]);
            }
        }
    }
    apply_palette(buffer, ORIGIN, step.into(), &batch, None).ok_or_else(invalid)
}

fn mesh(buffer: &VoxelBuffer) -> io::Result<CubesArrays> {
    palette_mesh(
        buffer,
        &[
            0x545569u32,
            0x797590,
            0x655d72,
            0x787185,
            0x4b5367,
            0x606279,
            0xe89633,
            0x23dac6,
        ],
    )
}

pub(crate) fn palette_mesher(colors: &[u32]) -> CubesMesher {
    let mut palette = ColorPalette::default();
    for (i, &c) in colors.iter().enumerate() {
        palette.set_color8(
            i as u8 + 1,
            Color8::new((c >> 16) as u8, (c >> 8) as u8, c as u8, 255),
        );
    }
    CubesMesher::new()
        .with_color_mode(CubesColorMode::Palette)
        .with_palette(palette)
}

pub(crate) fn palette_mesh(buffer: &VoxelBuffer, colors: &[u32]) -> io::Result<CubesArrays> {
    let mesher = palette_mesher(colors);
    let mut out = MesherOutput::default();
    mesher.build(&mut out, &MesherInput::new(buffer, Vector3i::zero(), 0));
    cube_arrays(out)
}

pub(crate) fn cube_arrays(out: MesherOutput) -> io::Result<CubesArrays> {
    match out.surfaces.into_iter().next().map(|s| s.arrays) {
        Some(SurfaceArrays::Cubes(a)) if !a.indices.is_empty() => Ok(a),
        _ => Err(invalid()),
    }
}

// Each greedy quad is an axis-aligned rectangle. Its two triangles
// cover their shared bounds exactly. This is specific to cube meshes.
pub(crate) struct Quad {
    pub lo: Vec3,
    pub hi: Vec3,
}

pub(crate) fn rectangles(mesh: &CubesArrays, pitch: f32, origin: Vec3) -> io::Result<Vec<Quad>> {
    if !mesh.indices.len().is_multiple_of(6) {
        return Err(invalid());
    }
    let mut faces = Vec::new();
    for indices in mesh.indices.chunks_exact(6) {
        let mut lo = Vec3::splat(f32::INFINITY);
        let mut hi = -lo;
        for &i in indices {
            let p = mesh.positions[i as usize];
            let p = Vec3::new(p.x, p.y, p.z) * pitch + origin;
            lo = lo.min(p);
            hi = hi.max(p);
        }
        if (hi - lo).cmpeq(Vec3::ZERO).bitmask().count_ones() != 1 {
            return Err(invalid());
        }
        faces.push(Quad { lo, hi });
    }
    Ok(faces)
}

pub struct Wall {
    cells: VoxelBuffer,
    pub step: u8,
    pub mesh: CubesArrays,
    faces: Vec<Quad>,
}

impl Wall {
    fn build(cells: VoxelBuffer, step: u8) -> io::Result<Self> {
        let mesh = mesh(&cells)?;
        let faces = rectangles(&mesh, 0.2, Vec3::new(-1.6, 0., -0.2))?;
        Ok(Self {
            cells,
            step,
            mesh,
            faces,
        })
    }

    pub fn fresh() -> io::Result<Self> {
        let mut cells = VoxelBuffer::with_size(size());
        edit(&mut cells, 0)?;
        Self::build(cells, 0)
    }

    pub fn advance(&mut self) -> io::Result<bool> {
        let next = self.step + 1;
        let mut cells = self.cells.copy_to_owned();
        if edit(&mut cells, next)? == 0 {
            self.step = next;
            return Ok(false);
        }
        *self = Self::build(cells, next)?;
        Ok(true)
    }

    // Exact swept volume for translation along Z without rotation.
    pub fn clear(&self) -> bool {
        let lo = Vec3::new(-0.39, 0.01, -1.35);
        let hi = Vec3::new(0.39, 0.99, 1.35);
        !self
            .faces
            .iter()
            .any(|q| q.lo.cmple(hi).all() && q.hi.cmpge(lo).all())
    }

    pub fn cells(&self) -> Vec<u8> {
        self.cells
            .channel_bytes_in_full(ChannelId::Color.index())
            .into_owned()
    }

    pub fn triangles(&self) -> Vec<u8> {
        self.mesh
            .indices
            .iter()
            .flat_map(|&i| {
                let p = self.mesh.positions[i as usize];
                [p.x as u8, p.y as u8, p.z as u8]
            })
            .collect()
    }

    fn encode(&self) -> io::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        serialize(&self.cells, &mut bytes).map_err(|_| invalid())?;
        let mut data = MAGIC.to_vec();
        data.push(self.step);
        data.extend(bytes);
        data.extend(crc32fast::hash(&data).to_le_bytes());
        Ok(data)
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        let tmp = path.with_extension("tmp");
        let mut file = fs::File::create(&tmp)?;
        file.write_all(&self.encode()?)?;
        file.sync_all()?;
        drop(file);
        fs::rename(tmp, path)?;
        #[cfg(unix)]
        fs::File::open(
            path.parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new(".")),
        )?
        .sync_all()?;
        Ok(())
    }

    fn decode(bytes: &[u8]) -> io::Result<Self> {
        if bytes.len() < 10 || bytes.len() > MAX_FILE || !bytes.starts_with(MAGIC) || bytes[4] >= 6
        {
            return Err(invalid());
        }
        let (data, crc) = bytes.split_at(bytes.len() - 4);
        if crc32fast::hash(data).to_le_bytes() != crc {
            return Err(invalid());
        }
        let mut cells = VoxelBuffer::with_size(size());
        deserialize_with_limits(
            &data[5..],
            &mut cells,
            DecodeLimits {
                max_bytes: MAX_FILE,
                max_block_voxels: 1008,
                ..Default::default()
            },
        )
        .map_err(|_| invalid())?;
        if cells.size() != size() {
            return Err(invalid());
        }
        let raw = cells.channel_bytes_in_full(ChannelId::Color.index());
        if raw.len() != 1008
            || raw.iter().enumerate().any(|(i, &v)| {
                let border = matches!(i % 14, 0 | 13)
                    || matches!(i / 14 % 18, 0 | 17)
                    || matches!(i / 252, 0 | 3);
                v > 8 || (v != 0 && border)
            })
        {
            return Err(invalid());
        }
        Self::build(cells, data[4])
    }

    pub fn load(path: &Path) -> io::Result<Self> {
        let mut data = Vec::new();
        fs::File::open(path)?
            .take(MAX_FILE as u64 + 1)
            .read_to_end(&mut data)?;
        Self::decode(&data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn published_pairs_survive_each_reload() {
        let mut w = Wall::fresh().unwrap();
        for (i, n) in [384, 384, 348, 328, 328, 329].into_iter().enumerate() {
            if i > 0 {
                assert_eq!(w.advance().unwrap(), i != 4);
            }
            assert_eq!(w.cells().iter().filter(|&&c| c != 0).count(), n);
            assert_eq!(w.clear(), matches!(i, 3 | 4));
            let restored = Wall::decode(&w.encode().unwrap()).unwrap();
            assert_eq!(restored.cells(), w.cells());
            assert_eq!(restored.clear(), w.clear());
            assert_eq!(restored.triangles(), w.triangles());
            w = restored;
        }
        assert!(w.advance().is_err());
    }
    #[test]
    fn repeat_keeps_the_mesh_and_repair_replaces_collision() {
        let mut w = Wall::fresh().unwrap();
        let initial = w.triangles();
        w.advance().unwrap();
        assert_eq!(initial, w.triangles());
        w.advance().unwrap();
        w.advance().unwrap();
        let ptr = w.mesh.positions.as_ptr();
        assert!(!w.advance().unwrap());
        assert_eq!(w.mesh.positions.as_ptr(), ptr);
        let open = w.encode().unwrap();
        assert!(w.clear());
        w.advance().unwrap();
        assert!(!w.clear());
        assert!(Wall::decode(&open).unwrap().clear());
    }

    #[test]
    fn damaged_saves_fail_closed() {
        let mut bytes = Wall::fresh().unwrap().encode().unwrap();
        for n in 0..bytes.len() {
            assert!(Wall::decode(&bytes[..n]).is_err());
        }
        bytes[4] ^= 1;
        assert!(Wall::decode(&bytes).is_err());
    }
}
