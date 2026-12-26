//! A cold checkpoint records durable game identities, never native handles
//! or the live-world-only Oxijolt rollback buffer.
use super::{impacts::Ledger, Ground, Result, Server, HZ};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;
use tempfile::NamedTempFile;
use voxel_core::destruction::{catalogue::Catalogue, rigid::Body};
use voxel_core::streams::region::checksum::crc32c;

const MAGIC: &[u8; 8] = b"RVJOLT01";
const STATIC_MAGIC: &[u8; 8] = b"RVJSTAT1";
const MAX_BYTES: u64 = 256 << 20;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Checkpoint {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    compact: bool,
    hz: u32,
    tick: u64,
    capacity: usize,
    bodies: Vec<Body>,
    generations: BTreeMap<u64, u32>,
    members: BTreeMap<u64, u32>,
    ground: BTreeMap<u64, Ground>,
    materials: u32,
    impacts: Ledger,
    district: Value,
}

/// The immutable geometry and exact art bytes shared by the ticks of
/// a live castle slot. Each slot has its own durable copy.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StaticCheckpoint {
    ground: BTreeMap<u64, Ground>,
    visual: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    initial: Option<Checkpoint>,
}

impl StaticCheckpoint {
    pub fn capture(server: &Server, visual: String) -> Self {
        Self {
            ground: server.ground.clone(),
            visual,
            initial: None,
        }
    }

    /// Keep the original creation transforms. Reading them back from Jolt
    /// can round the centre of mass or normalize a quaternion a second time.
    /// The castle inserts bodies first, then terrain in ascending key order.
    pub fn capture_initial(server: &Server, visual: String, district: Value) -> Result<Self> {
        if server.tick != 0
            || !server
                .ground
                .values()
                .filter_map(|g| g.handle.map(|id| id.index()))
                .is_sorted()
        {
            return Err("expected ordered terrain at the replay origin".into());
        }
        let mut initial = server.capture_dynamic()?;
        for body in &mut initial.bodies {
            *body = server
                .bodies
                .get(&body.key.id)
                .ok_or("missing initial body")?
                .spec
                .clone();
        }
        initial.district = district;
        let mut baseline = Self::capture(server, visual);
        baseline.initial = Some(initial);
        Ok(baseline)
    }

    /// The initial and target checkpoints share the same immutable terrain.
    pub fn take_initial(&mut self) -> Result<Option<Checkpoint>> {
        self.initial
            .take()
            .map(|mut seed| {
                if !seed.compact || seed.tick != 0 || !seed.ground.is_empty() {
                    return Err("invalid replay origin".into());
                }
                seed.compact = false;
                seed.ground = self.ground.clone();
                Ok(seed)
            })
            .transpose()
    }

    pub fn write(&self, path: &Path) -> Result<()> {
        publish(stage(self, STATIC_MAGIC, path)?, path)
    }

    pub fn read(path: &Path) -> Result<Self> {
        read(path, STATIC_MAGIC)
    }
}

fn parent(path: &Path) -> &Path {
    path.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

impl Server {
    /// Fingerprint the ordered terrain revisions, origins and collision meshes.
    pub fn terrain_crc(&self) -> Result<u32> {
        Ok(crc32c(&serde_json::to_vec(&self.ground)?))
    }

    /// Current poses in model space, with the original activation ticks.
    pub fn snapshot_bodies(&self) -> Result<Vec<Body>> {
        let mut bodies = Vec::new();
        for (a, state) in self.bodies.values().zip(self.states()?) {
            let mut body = a.spec.clone();
            body.position = state.position;
            body.rotation = state.rotation;
            body.linear = state.linear;
            body.angular = state.angular;
            body.sleeping = state.sleeping;
            bodies.push((a.handle.index(), body));
        }
        // Preserve relative insertion order without persisting native IDs.
        bodies.sort_unstable_by_key(|(index, _)| *index);
        Ok(bodies.into_iter().map(|(_, b)| b).collect())
    }

    /// Changes on terrain replacement or retirement, independent of body motion.
    pub fn terrain_epoch(&self) -> u64 {
        self.terrain_epoch
    }

    fn checkpoint(&self, district: &Value) -> Result<Checkpoint> {
        let mut checkpoint = self.capture_dynamic()?;
        checkpoint.compact = false;
        checkpoint.ground = self.ground.clone();
        checkpoint.district = district.clone();
        Ok(checkpoint)
    }

    /// Copy the portable dynamic state on the physics owner. No native world
    /// handle or immutable terrain mesh needs to cross to the writer.
    pub fn capture_dynamic(&self) -> Result<Checkpoint> {
        if self.faulted {
            return Err("cannot save a failed physics step".into());
        }
        Ok(Checkpoint {
            compact: true,
            tick: self.tick,
            hz: HZ,
            capacity: self.capacity,
            bodies: self.snapshot_bodies()?,
            generations: self.generations.clone(),
            members: self.members.clone(),
            ground: BTreeMap::new(),
            materials: crc32c(Catalogue::coast()?.manifest()),
            impacts: self.impacts.clone(),
            district: Value::Null,
        })
    }

    /// Save a completed tick and the caller's matching district (including
    /// any source deltas and stream metadata) in one atomic publication.
    /// The caller owns the single writer for this path.
    pub fn save(&self, path: &Path, district: &Value) -> Result<()> {
        publish(self.checkpoint(district)?.stage(path)?, path)
    }

    /// Build privately. No caller-visible server is modified on failure.
    pub fn load(path: &Path, threads: u32) -> Result<(Self, Value)> {
        Checkpoint::read(path)?.restore(threads)
    }
}

fn read<T: serde::de::DeserializeOwned>(path: &Path, magic: &[u8; 8]) -> Result<T> {
    let mut file = File::open(path)?;
    let mut header = [0; 12];
    file.read_exact(&mut header)?;
    if &header[..8] != magic {
        return Err("unknown Jolt checkpoint version".into());
    }
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_BYTES || header[8..] != crc32c(&bytes).to_le_bytes() {
        return Err("oversized or damaged Jolt checkpoint".into());
    }
    Ok(serde_json::from_slice(&bytes)?)
}

fn stage(value: &impl Serialize, magic: &[u8; 8], path: &Path) -> Result<NamedTempFile> {
    let bytes = serde_json::to_vec(value)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("checkpoint exceeds size limit".into());
    }
    let mut temp = NamedTempFile::new_in(parent(path))?;
    temp.write_all(magic)?;
    temp.write_all(&crc32c(&bytes).to_le_bytes())?;
    temp.write_all(&bytes)?;
    temp.as_file().sync_all()?;
    Ok(temp)
}

fn publish(staged: NamedTempFile, path: &Path) -> Result<()> {
    staged.persist(path)?;
    // A failure here means the rename happened but its durability is unknown.
    #[cfg(unix)]
    File::open(parent(path))?.sync_all()?;
    Ok(())
}

impl Checkpoint {
    pub fn read(path: &Path) -> Result<Self> {
        read(path, MAGIC)
    }

    /// Advance a private world from its contact-free base. The owner validates
    /// scene identity and supplies the accepted inputs for each fixed step.
    /// Return the original solver with its warm contacts only after the entire
    /// checkpoint, including the owner's payload, matches the durable target.
    pub fn replay_verified<T>(
        &self,
        mut world: T,
        expected_tick: u64,
        max_steps: u64,
        server: impl Fn(&T) -> &Server,
        mut advance: impl FnMut(&mut T, u64) -> Result<()>,
        payload: impl FnOnce(&T) -> Result<Value>,
    ) -> Result<T> {
        let start = server(&world).tick();
        if self.compact
            || self.tick != expected_tick
            || start > self.tick
            || self.tick - start > max_steps
        {
            return Err("invalid replay window".into());
        }
        for tick in start..self.tick {
            advance(&mut world, tick)?;
            if server(&world).tick() != tick + 1 {
                return Err("replay did not advance one fixed step".into());
            }
        }
        self.verify_replay(server(&world), &payload(&world)?)?;
        Ok(world)
    }

    /// Verify a bounded replay without replacing its live solver or contact cache.
    /// The caller reconstructs the game payload independently from the base and inputs.
    pub fn verify_replay(&self, server: &Server, district: &Value) -> Result<()> {
        if self.compact
            || self.tick != server.tick
            || serde_json::to_vec(self)? != serde_json::to_vec(&server.checkpoint(district)?)?
        {
            return Err("replayed Jolt checkpoint diverged".into());
        }
        Ok(())
    }

    pub fn district(&self) -> &Value {
        &self.district
    }

    pub fn publish(mut self, path: &Path, district: Value) -> Result<()> {
        self.district = district;
        publish(self.stage(path)?, path)
    }

    fn stage(&self, path: &Path) -> Result<NamedTempFile> {
        stage(self, MAGIC, path)
    }

    /// Pair compact state with its immutable geometry before restore or
    /// verified replay. The host checks the returned art against its manifest.
    pub fn with_static(mut self, baseline: StaticCheckpoint) -> Result<(Self, String)> {
        if !self.compact || !self.ground.is_empty() {
            return Err("compact checkpoint contains terrain".into());
        }
        self.compact = false;
        self.ground = baseline.ground;
        Ok((self, baseline.visual))
    }

    /// Restore a compact checkpoint using the matching immutable slot data.
    pub fn restore_with_static(
        self,
        threads: u32,
        baseline: StaticCheckpoint,
    ) -> Result<(Server, Value, String)> {
        let (full, visual) = self.with_static(baseline)?;
        let (server, district) = full.restore(threads)?;
        Ok((server, district, visual))
    }

    pub fn restore(mut self, threads: u32) -> Result<(Server, Value)> {
        if self.compact
            || self.hz != HZ
            || self.tick == u64::MAX
            || self.materials != crc32c(Catalogue::coast()?.manifest())
        {
            return Err("incompatible clock or materials".into());
        }
        let mut world = Server::new(self.capacity, threads)?;
        world.tick = self.tick;
        let mut births = Vec::new();
        for b in &mut self.bodies {
            if b.activation_tick > self.tick
                || self.generations.get(&b.key.id) != Some(&b.key.generation)
                || b.members
                    .iter()
                    .any(|m| self.members.get(&m.key.id) != Some(&m.key.generation))
            {
                return Err("inconsistent ownership ledger".into());
            }
            births.push((b.key.id, b.activation_tick));
            b.activation_tick = self.tick;
        }
        world.replace(&[], self.bodies)?;
        for (id, birth) in births {
            world
                .bodies
                .get_mut(&id)
                .ok_or("lost restored body")?
                .spec
                .activation_tick = birth;
        }
        world.generations = self.generations;
        world.members = self.members;
        for (id, g) in self.ground {
            world.replace_terrain(id, g.revision, g.origin, g.faces)?;
        }
        self.impacts.validate(&world)?;
        if self.impacts.enabled {
            world.enable_damage();
        }
        world.impacts = self.impacts;
        Ok((world, self.district))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use voxel_core::destruction::rigid::Key;

    #[test]
    fn replay_rejects_bad_boundaries_and_partial_steps() -> Result<()> {
        let mut target = Server::new(1, 1)?;
        target.step()?;
        let checkpoint = target.checkpoint(&json!("same"))?;
        let attempt = |tick, max, steps, label: &str| {
            checkpoint.replay_verified(
                Server::new(1, 1)?,
                tick,
                max,
                |s| s,
                |s, _| {
                    for _ in 0..steps {
                        s.step()?;
                    }
                    Ok(())
                },
                |_| Ok(json!(label)),
            )
        };
        assert!(attempt(2, 2, 1, "same").is_err());
        assert!(attempt(1, 0, 1, "same").is_err());
        assert!(attempt(1, 1, 0, "same").is_err());
        assert!(attempt(1, 1, 2, "same").is_err());
        assert!(attempt(1, 1, 1, "other").is_err());
        assert_eq!(attempt(1, 1, 1, "same")?.tick(), 1);
        Ok(())
    }

    #[test]
    fn interrupted_publication_preserves_exactly_one_generation() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("world.rvj");
        let mut server = Server::new(2, 1)?;
        let old = Key {
            id: 1,
            generation: 1,
        };
        server.replace(&[], vec![Body::cuboid(old, 0, [0., 3., 0.], [1.; 3], 100.)])?;
        server.save(&path, &json!({"generation":1}))?;
        let children = [1, 2].map(|id| {
            Body::cuboid(
                Key { id, generation: 2 },
                0,
                [id as f32, 3., 0.],
                [0.5; 3],
                50.,
            )
        });
        server.replace(&[old], children.to_vec())?;
        let next = json!({"generation":2});
        // Interrupt after writing the new generation, before the one rename.
        let staged = server.checkpoint(&next)?.stage(&path)?;
        staged.as_file().set_len(16)?;
        assert!(Server::load(staged.path(), 1).is_err());
        let (original, district) = Server::load(&path, 1)?;
        assert_eq!(district["generation"], 1);
        assert_eq!(original.states()?.len(), 1);
        assert_eq!(original.states()?[0].key, old);
        server.save(&path, &next)?;
        let (mut current, district) = Server::load(&path, 1)?;
        assert_eq!(district, next);
        assert_eq!(
            current.states()?.iter().map(|s| s.key).collect::<Vec<_>>(),
            children.map(|b| b.key)
        );
        assert!(current.replace(&[old], vec![]).is_err());
        let mut bad = std::fs::read(&path)?;
        bad[23] ^= 1;
        std::fs::write(&path, bad)?;
        assert!(Server::load(&path, 1).is_err());
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn kill_at_publication_boundary() -> Result<()> {
        use std::{
            env, fs, os::unix::process::ExitStatusExt, process::Command, thread, time::Duration,
        };

        const CHILD: &str = "RIVENFJORD_CHECKPOINT_CHILD";
        if let Some(phase) = env::var_os(CHILD) {
            let path = Path::new("world.rvj");
            let mut server = Server::new(4, 1)?;
            let key = Key {
                id: 1,
                generation: 1,
            };
            let mut body = Body::cuboid(key, 0, [0., 5., 0.], [0.5; 3], 200.);
            let mut top = body.members[0].clone();
            top.key.id = 2;
            top.offset[1] = 1.;
            body.members.push(top);
            server.replace(&[], vec![body])?;
            let mesh = vec![[0., 0., 0.], [0., 0., 2.], [2., 0., 0.]];
            server.replace_terrain(7, 1, [0.; 3], mesh.clone())?;
            server.step()?;
            server.save(path, &json!({"revision":1,"parts":[[1,2]]}))?;
            assert!(server.split_host(key, 2)?);
            server.replace_terrain(7, 2, [0., -1., 0.], mesh)?;
            server.step()?;
            let district = json!({"revision":2,"parts":[[1],[2]]});
            let _staged = if phase == "before" {
                Some(server.checkpoint(&district)?.stage(path)?)
            } else {
                server.save(path, &district)?;
                None
            };
            // Signal the parent only after file sync (before rename) or
            // after directory sync (committed). No Rust destructors on kill.
            fs::write("ready", b"")?;
            thread::sleep(Duration::from_secs(15));
            return Err("parent did not interrupt test process".into());
        }
        for (phase, version) in [("before", 1), ("after", 2)] {
            let dir = tempfile::tempdir()?;
            let mut child = Command::new(env::current_exe()?)
                .args(["--exact", "checkpoint::tests::kill_at_publication_boundary"])
                .current_dir(dir.path())
                .env(CHILD, phase)
                .spawn()?;
            for _ in 0..500 {
                if dir.path().join("ready").exists() || child.try_wait()?.is_some() {
                    break;
                }
                thread::sleep(Duration::from_millis(10));
            }
            child.kill()?;
            assert_eq!(child.wait()?.signal(), Some(9));
            assert!(dir.path().join("ready").exists());
            let (loaded, district) = Server::load(&dir.path().join("world.rvj"), 1)?;
            assert_eq!(loaded.terrain_revision(7), Some(version));
            assert_eq!(loaded.tick(), version);
            assert_eq!(district["revision"], version);
            let bodies = loaded.snapshot_bodies()?;
            assert_eq!(bodies.len(), version as usize);
            let mut parts = Vec::new();
            for body in bodies {
                assert!(body
                    .members
                    .iter()
                    .all(|m| u64::from(m.key.generation) == version));
                parts.push(body.members.iter().map(|m| m.key.id).collect::<Vec<_>>());
            }
            parts.sort();
            assert_eq!(district["parts"], json!(parts));
            assert_eq!(parts.into_iter().flatten().collect::<Vec<_>>(), [1, 2]);
        }
        Ok(())
    }

    #[test]
    fn invalid_generation_or_duplicate_member_does_not_restore() -> Result<()> {
        let mut s = Server::new(2, 1)?;
        let key = Key {
            id: 1,
            generation: 1,
        };
        s.replace(&[], vec![Body::cuboid(key, 0, [0., 3., 0.], [1.; 3], 100.)])?;
        let mut saved = s.checkpoint(&Value::Null)?;
        saved.members.clear();
        assert!(saved.restore(1).is_err());
        let mut saved = s.checkpoint(&Value::Null)?;
        let duplicate = saved.bodies[0].members[0].clone();
        saved.bodies[0].members.push(duplicate);
        assert!(saved.restore(1).is_err());
        Ok(())
    }
}
