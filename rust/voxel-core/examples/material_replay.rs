//! Two local peers with independent tables exchange a length-prefixed TCP
//! material fixture. Run from rust/ with cargo run -p voxel-core --example material_replay.
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::time::Duration;
use voxel_core::{
    destruction::{
        archive::delta_mode_with_catalogue,
        catalogue::Catalogue,
        source::{SourceMesh, SourceTriangle},
        support::SupportConfig,
        volume::{Blueprint, Brush, Exposure, Mode, Operation, Volume},
    },
    math::Vector3f as V,
};

fn field(catalogue: Arc<Catalogue>) -> Result<Volume, &'static str> {
    // A timber panel. The sheet baker supplies the closed back and sides.
    let mut faces = Vec::new();
    for uv in [
        [[0., 0.], [1., 0.], [1., 1.]],
        [[0., 0.], [1., 1.], [0., 1.]],
    ] {
        faces.push(SourceTriangle {
            vertices: uv.map(|[x, y]| V::new(x * 2. - 1., y * 2. - 1., 0.)),
            uv,
            uv2: None,
            colors: [[1.; 4]; 3],
            surface: 0,
        });
    }
    let source = Arc::new(SourceMesh::new(faces)?);
    let base = Arc::new(Blueprint::prepare(source, 0.125, 2, false, 731)?);
    Ok(base.instance_with_catalogue(Mode::Smooth, catalogue))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let pack = std::fs::read_to_string("voxel-core/src/destruction/coast.json")?;
    let catalogue = Catalogue::coast()?;
    let peer = Catalogue::compile(&pack)?;
    let socket = TcpListener::bind("127.0.0.1:0")?;
    let mut client = TcpStream::connect(socket.local_addr()?)?;
    let (mut server, remote) = socket.accept()?;
    if remote != client.local_addr()? {
        return Err("unexpected peer".into());
    }
    client.set_read_timeout(Some(Duration::from_secs(2)))?;
    server.set_write_timeout(Some(Duration::from_secs(2)))?;
    let mut transfer = |data: &[u8]| -> std::io::Result<Vec<u8>> {
        server.write_all(&(data.len() as u32).to_le_bytes())?;
        server.write_all(data)?;
        let mut size = [0; 4];
        client.read_exact(&mut size)?;
        let len = u32::from_le_bytes(size) as usize;
        if len > 65536 {
            return Err(std::io::ErrorKind::InvalidData.into());
        }
        let mut buffer = vec![0; len];
        client.read_exact(&mut buffer)?;
        Ok(buffer)
    };
    if peer.manifest() != transfer(catalogue.manifest())? {
        return Err("peer has different materials".into());
    }

    let mut wall = field(catalogue.clone())?;
    let paint = catalogue
        .id("coast:charred_wood")
        .ok_or("missing charred wood")?;
    let at = V::new(0.7, 0., 0.);
    wall.edit(at, Brush::Sphere(0.25), Operation::Cut)?;
    wall.edit(at, Brush::Sphere(0.25), Operation::Build(paint))?;
    if wall.expose(V::zero(), Brush::Sphere(0.4), 2, Exposure::Heat)? == 0 {
        return Err("missed panel".into());
    }
    let mut pieces = wall.detach(
        &[],
        SupportConfig {
            faces: 0,
            ..Default::default()
        },
    )?;
    let piece = pieces.pop().ok_or("no detached panel")?;
    let bytes = piece.delta();
    let packet = &transfer(&bytes)?;
    let received = packet.len();
    delta_mode_with_catalogue(packet, true, &peer)?;
    let mut replica = field(peer)?.fork_delta(packet)?;
    if replica.delta() != bytes
        || replica.element_count() == 0
        || replica.material_at(at, 2) != Some(paint)
    {
        return Err("material or element replay mismatch".into());
    }
    let before = replica.relative_mass(2).ok_or("missing mass")? * 1600.;
    let reacted = replica.expose(V::zero(), Brush::Sphere(0.4), 2, Exposure::Heat)?;
    let after = replica
        .body_shape(32, false, 2, 1600., 0.04)
        .mass
        .ok_or("missing body")?;
    if reacted == 0 || after.mass_kg >= before {
        return Err("expected lighter charred timber".into());
    }
    println!(
        "REPLAY OK {received} bytes, {reacted} samples reacted, {before:.2} -> {:.2} kg",
        after.mass_kg
    );
    Ok(())
}
