//! Owner-thread adapter. Workers only receive immutable input snapshots.
use crate::voxel_buffer::VoxelBufferGD;
use godot::prelude::*;
use voxel_core::edition::grouping::World;
use voxel_core::edition::journal::{self, Journal, Stamp};
use voxel_core::edition::selection::{Calibration, Grid};

#[derive(GodotClass)]
#[class(base=RefCounted, init, rename = RivenEditJournal)]
pub struct RivenEditJournalGD {
    log: Journal,
    grid: Option<Grid>,
    coupled: Option<World>,
    calibration: Calibration,
}

fn xyz(p: Vector3i) -> [i32; 3] {
    [p.x, p.y, p.z]
}
fn stamp(s: Stamp) -> [i64; 5] {
    let [a, b, c, d] = s.revisions;
    [s.lifetime, a, b, c, d]
}

#[godot_api]
impl RivenEditJournalGD {
    #[func]
    fn coupled_reset(&mut self, side: i32, gate: i32, cells: PackedByteArray) -> bool {
        self.coupled = World::new(side as usize, gate as usize, cells.as_slice());
        self.coupled.is_some()
    }

    #[func]
    fn coupled_step(
        &mut self,
        expected: i64,
        edits: PackedInt32Array,
        #[opt(default = 5)] arm: i32,
        #[opt(default = false)] reload: bool,
    ) -> PackedInt64Array {
        self.coupled
            .as_mut()
            .and_then(|w| w.step(expected, edits.as_slice(), arm as usize, reload))
            .map(|r| PackedInt64Array::from(r.as_slice()))
            .unwrap_or_default()
    }

    #[func]
    fn coupled_passage(&self) -> PackedByteArray {
        self.coupled
            .as_ref()
            .map(|w| PackedByteArray::from(w.passage().as_slice()))
            .unwrap_or_default()
    }

    #[func]
    fn coupled_checkpoint(&self) -> PackedByteArray {
        self.coupled
            .as_ref()
            .map(|w| PackedByteArray::from(w.checkpoint().as_slice()))
            .unwrap_or_default()
    }

    #[func]
    fn coupled_restore(&mut self, data: PackedByteArray) -> i64 {
        let Some(world) = World::restore(data.as_slice()) else {
            return -1;
        };
        let tick = world.tick();
        self.coupled = Some(world);
        tick
    }

    #[func]
    fn coupled_face_update(
        &mut self,
        expected: i64,
        capacity: i32,
        adaptive: bool,
    ) -> VarDictionary {
        let mut out = VarDictionary::new();
        if capacity < 0 {
            return out;
        }
        let start = std::time::Instant::now();
        let Some(patch) = self
            .coupled
            .as_mut()
            .and_then(|w| w.face_update(expected, capacity as usize, adaptive))
        else {
            return out;
        };
        let built = start.elapsed().as_nanos() as i64;
        let mut offsets = PackedInt32Array::new();
        let mut blocks = Array::<PackedFloat32Array>::new();
        for r in patch.ranges {
            offsets.push(r.start as i32);
            blocks.push(&PackedFloat32Array::from(patch.records[r].as_flattened()));
        }
        out.set("count", patch.records.len() as i64);
        out.set("offsets", &offsets);
        out.set("blocks", &blocks);
        out.set("generated", patch.generated as i64);
        out.set("relocated", patch.relocated as i64);
        out.set("changed", patch.changed as i64);
        out.set("runs", patch.runs as i64);
        out.set("rebuilt", patch.rebuilt);
        out.set("fallback", patch.fallback);
        out.set("cache_bytes", patch.cache_bytes as i64);
        out.set("build_ns", built);
        out
    }

    #[func]
    fn coupled_faces_match(&self, records: PackedFloat32Array) -> bool {
        self.coupled
            .as_ref()
            .is_some_and(|w| w.matches_faces(records.as_slice()))
    }

    #[func]
    fn coupled_matches(&self, other: Gd<RivenEditJournalGD>) -> bool {
        self.coupled
            .as_ref()
            .is_some_and(|w| other.bind().coupled.as_ref().is_some_and(|b| w.matches(b)))
    }

    #[func]
    fn coupled_instances(&self) -> PackedFloat32Array {
        self.coupled
            .as_ref()
            .and_then(World::instances)
            .map(|v| PackedFloat32Array::from(v.as_slice()))
            .unwrap_or_default()
    }

    /// Bounded synchronous replay, separate from the asynchronous patch cursor.
    #[func]
    fn selection_reset(&mut self, side: i32, cells: PackedByteArray) -> bool {
        self.grid = Grid::new(side as usize, cells.as_slice());
        self.grid.is_some()
    }

    #[func]
    fn selection_step(
        &mut self,
        expected: i64,
        edits: PackedInt32Array,
        #[opt(default = -1)] strategy: i32,
    ) -> PackedInt64Array {
        self.grid
            .as_mut()
            .and_then(|grid| {
                if strategy == -1 {
                    grid.apply(expected, edits.as_slice())
                } else {
                    grid.update(expected, edits.as_slice(), strategy, &mut self.calibration)
                }
            })
            .map(|r| PackedInt64Array::from(r.as_slice()))
            .unwrap_or_default()
    }

    #[func]
    fn selection_fit(&mut self) -> PackedFloat64Array {
        self.calibration
            .fit()
            .map(|r| PackedFloat64Array::from(r.as_slice()))
            .unwrap_or_default()
    }

    #[func]
    fn selection_offline(&self, costs: PackedInt64Array) -> PackedInt32Array {
        self.calibration
            .offline(costs.as_slice())
            .map(|r| PackedInt32Array::from(r.as_slice()))
            .unwrap_or_default()
    }

    #[func]
    fn selection_matches(&self, cells: PackedByteArray) -> bool {
        self.grid
            .as_ref()
            .is_some_and(|grid| grid.matches(cells.as_slice()))
    }

    #[func]
    fn selection_occupied(&self, p: Vector3i) -> bool {
        self.grid
            .as_ref()
            .and_then(|grid| grid.occupied(xyz(p)))
            .unwrap_or(true)
    }

    #[func]
    fn selection_instances(&self) -> PackedFloat32Array {
        self.grid
            .as_ref()
            .and_then(Grid::instances)
            .map(|r| PackedFloat32Array::from(r.as_slice()))
            .unwrap_or_default()
    }

    #[func]
    fn apply_palette(
        &mut self,
        mut buffer: Gd<VoxelBufferGD>,
        origin: Vector3i,
        tick: i64,
        rows: PackedInt32Array,
    ) -> i64 {
        journal::apply_palette(
            buffer.bind_mut().core_buffer_mut(),
            xyz(origin),
            tick,
            rows.as_slice(),
            Some(&mut self.log),
        )
        .map_or(-1, |n| n as i64)
    }

    #[func]
    fn apply_untracked(
        mut buffer: Gd<VoxelBufferGD>,
        origin: Vector3i,
        tick: i64,
        rows: PackedInt32Array,
    ) -> i64 {
        journal::apply_palette(
            buffer.bind_mut().core_buffer_mut(),
            xyz(origin),
            tick,
            rows.as_slice(),
            None,
        )
        .map_or(-1, |n| n as i64)
    }

    #[func]
    fn sequence(&self) -> i64 {
        self.log.sequence()
    }

    #[func]
    fn residency(&mut self, tick: i64, region: Vector3i, present: bool) -> i64 {
        self.log.residency(tick, xyz(region), present).unwrap_or(-1)
    }

    #[func]
    fn revision(&self, region: Vector3i) -> PackedInt64Array {
        PackedInt64Array::from(stamp(self.log.stamp(xyz(region))).as_slice())
    }

    #[func]
    fn request(&mut self, slot: i64, regions: PackedInt32Array) -> i64 {
        let data = regions.as_slice();
        if !data.len().is_multiple_of(4) || data.len() / 4 > journal::MAX_INPUTS {
            return -1;
        }
        let mut reads = Vec::with_capacity(data.len() / 4);
        for r in data.chunks_exact(4) {
            let Ok(mask) = u8::try_from(r[3]) else {
                return -1;
            };
            reads.push(([r[0], r[1], r[2]], mask));
        }
        self.log.request(slot, &reads).unwrap_or(-1)
    }

    #[func]
    fn accept(&mut self, slot: i64, token: i64) -> bool {
        self.log.accept(slot, token)
    }

    #[func]
    fn plan_patch(
        &mut self,
        slot: i64,
        cursor: i64,
        origin: Vector3i,
        size: Vector3i,
    ) -> PackedInt64Array {
        match self.log.plan_patch(slot, cursor, xyz(origin), xyz(size)) {
            Some(plan) => {
                PackedInt64Array::from([plan.ticket, plan.cursor, i64::from(plan.work)].as_slice())
            }
            None => PackedInt64Array::new(),
        }
    }

    #[func]
    fn floor_support(buffer: Gd<VoxelBufferGD>) -> PackedInt32Array {
        match voxel_core::edition::patch::floor_support(buffer.bind().core_buffer()) {
            Some(counts) => PackedInt32Array::from(counts.map(|n| n as i32).as_slice()),
            None => PackedInt32Array::new(),
        }
    }

    #[func]
    fn since(&self, cursor: i64) -> VarDictionary {
        let mut out = VarDictionary::new();
        let Some(events) = self.log.since(cursor) else {
            return out;
        };
        let mut changes = Vec::new();
        let mut updates = Vec::new();
        for event in events {
            for c in &event.changes {
                changes.push(event.id);
                changes.extend(c.cell.map(i64::from));
                changes.extend([i64::from(c.mask), i64::from(c.before), i64::from(c.after)]);
            }
            for u in &event.updates {
                updates.extend([event.id, event.tick]);
                updates.extend(u.region.map(i64::from));
                updates.push(i64::from(u.mask));
                updates.extend(stamp(u.before));
                updates.extend(stamp(u.after));
            }
        }
        out.set("cursor", self.log.sequence());
        out.set("changes", &PackedInt64Array::from(changes.as_slice()));
        out.set("regions", &PackedInt64Array::from(updates.as_slice()));
        out
    }
}
