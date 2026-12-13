//! Bounded layered generator and synchronous script workload limits.

use godot::prelude::*;

pub(crate) const MAX_MULTIPASS_PASSES: i32 = 256;
/// At most eight million full-buffer voxel visits may run synchronously from
/// one `generate_layers` script call. This still permits 256 passes over a
/// 32³ buffer or 32 passes over a 64³ buffer.
const MAX_MULTIPASS_VOXEL_VISITS: u64 = 8_388_608;

fn validate_multipass_count(count: i32) -> Result<i32, &'static str> {
    if !(1..=MAX_MULTIPASS_PASSES).contains(&count) {
        return Err("pass count must be within the script workload limit");
    }
    Ok(count)
}

fn validate_multipass_work(pass_count: i32, buffer_volume: u64) -> Result<u64, &'static str> {
    let pass_count = u64::try_from(validate_multipass_count(pass_count)?)
        .map_err(|_| "pass count must be non-negative")?;
    let work = pass_count
        .checked_mul(buffer_volume)
        .ok_or("multipass voxel visit count overflowed")?;
    if work > MAX_MULTIPASS_VOXEL_VISITS {
        return Err("multipass voxel visit count exceeds the script workload limit");
    }
    Ok(work)
}

fn checked_nonnegative_volume(size: voxel_core::math::Vector3i) -> Result<u64, &'static str> {
    let x = u64::try_from(size.x).map_err(|_| "buffer width must be non-negative")?;
    let y = u64::try_from(size.y).map_err(|_| "buffer height must be non-negative")?;
    let z = u64::try_from(size.z).map_err(|_| "buffer depth must be non-negative")?;
    x.checked_mul(y)
        .and_then(|area| area.checked_mul(z))
        .ok_or("buffer volume overflowed")
}

// ---------------------------------------------------------------------------
// VoxelGeneratorMultipassGD — Resource for multipass generator
// ---------------------------------------------------------------------------
/// Multipass terrain generator (layered generation with caching).
///
/// The functional API runs `pass_count` layered `Flat`-generator passes over a
/// `VoxelBufferGD`, each at an increasing height threshold, and returns the
/// number of voxels set solid — exercising the multi-pass generation pipeline
/// through the binding.
#[derive(GodotClass)]
#[class(base = Resource, tool, rename = VoxelGeneratorMultipass)]
pub struct VoxelGeneratorMultipassGD {
    base: Base<Resource>,
    /// Number of generation passes (layers). Plain field exposed via
    /// `get/set_pass_count` #[func]s.
    pass_count: i32,
}
#[godot_api]
impl IResource for VoxelGeneratorMultipassGD {
    fn init(base: Base<Resource>) -> Self {
        Self {
            base,
            pass_count: 1,
        }
    }
}

#[godot_api]
impl VoxelGeneratorMultipassGD {
    /// Number of generation passes.
    #[func]
    fn get_pass_count(&self) -> i32 {
        self.pass_count
    }

    /// Set the pass count within the script workload limit.
    #[func]
    fn set_pass_count(&mut self, count: i32) {
        let Ok(count) = validate_multipass_count(count) else {
            godot_error!(
                "VoxelGeneratorMultipass.set_pass_count: pass count must be between 1 and MAX_MULTIPASS_PASSES"
            );
            return;
        };
        self.pass_count = count;
    }

    /// Run `pass_count` layered passes over a `VoxelBufferGD`'s Type channel.
    /// Each pass fills voxels below a rising height threshold (`layer_height`
    /// per pass) with a distinct solid id. Returns the total voxels set solid,
    /// or -1 if `buffer` is not a `VoxelBufferGD`.
    #[func]
    fn generate_layers(&self, buffer: Gd<RefCounted>, layer_height: i32) -> i64 {
        if validate_multipass_count(self.pass_count).is_err() {
            godot_error!(
                "VoxelGeneratorMultipass.generate_layers: pass count exceeds the script workload limit"
            );
            return -1;
        }
        let Ok(mut buf) = buffer.try_cast::<crate::voxel_buffer::VoxelBufferGD>() else {
            return -1;
        };
        let bound = buf.bind();
        let core = bound.core_buffer();
        let size = core.size();
        drop(bound);
        let Ok(buffer_volume) = checked_nonnegative_volume(size) else {
            godot_error!("VoxelGeneratorMultipass.generate_layers: buffer volume overflow");
            return -1;
        };
        if validate_multipass_work(self.pass_count, buffer_volume).is_err() {
            godot_error!(
                "VoxelGeneratorMultipass.generate_layers: combined pass and buffer workload exceeds the script workload limit"
            );
            return -1;
        }
        let mut bound = buf.bind_mut();
        let core = bound.core_buffer_mut();
        const TYPE_CHANNEL: usize = 0;
        let mut total: i64 = 0;
        for pass in 0..self.pass_count {
            let threshold = layer_height.saturating_mul(pass.saturating_add(1));
            let Ok(voxel_id) = u64::try_from(pass.saturating_add(1)) else {
                godot_error!("VoxelGeneratorMultipass.generate_layers: invalid layer id");
                return -1;
            };
            for z in 0..size.z {
                for x in 0..size.x {
                    for y in 0..size.y {
                        if y < threshold {
                            // Layer id = pass+1 (distinct per pass).
                            let prev = core.get_voxel(x, y, z, TYPE_CHANNEL);
                            if prev == 0 {
                                core.set_voxel(voxel_id, x, y, z, TYPE_CHANNEL);
                                let Some(next_total) = total.checked_add(1) else {
                                    godot_error!(
                                        "VoxelGeneratorMultipass.generate_layers: changed voxel count overflow"
                                    );
                                    return -1;
                                };
                                total = next_total;
                            }
                        }
                    }
                }
            }
        }
        total
    }
}

#[cfg(test)]
mod validation_tests {
    use super::*;
    #[test]
    fn script_work_limits_reject_oversized_pass_counts_without_replacing_state() {
        assert!(validate_multipass_count(MAX_MULTIPASS_PASSES + 1).is_err());

        let mut pass_count = 2;
        if let Ok(next) = validate_multipass_count(MAX_MULTIPASS_PASSES + 1) {
            pass_count = next;
        }
        assert_eq!(pass_count, 2);
    }

    #[test]
    fn multipass_compound_work_rejects_individually_valid_inputs() {
        let buffer_volume = crate::voxel_buffer::MAX_SCRIPT_VOXELS;
        assert!(validate_multipass_count(MAX_MULTIPASS_PASSES).is_ok());
        assert!(buffer_volume <= crate::voxel_buffer::MAX_SCRIPT_VOXELS);
        assert!(validate_multipass_work(MAX_MULTIPASS_PASSES, buffer_volume).is_err());
    }

    #[test]
    fn multipass_compound_work_accepts_an_ordinary_workload() {
        let volume_32_cubed = 32 * 32 * 32;
        assert_eq!(
            validate_multipass_work(MAX_MULTIPASS_PASSES, volume_32_cubed),
            Ok(8_388_608)
        );
    }

    #[test]
    fn multipass_compound_work_rejects_overflow() {
        assert!(validate_multipass_work(2, u64::MAX).is_err());
    }

    #[test]
    fn checked_volume_uses_checked_arithmetic() {
        let size = voxel_core::math::Vector3i::new(2, 3, 4);
        assert_eq!(checked_nonnegative_volume(size), Ok(24));

        let overflowing = voxel_core::math::Vector3i::new(i32::MAX, i32::MAX, i32::MAX);
        assert!(checked_nonnegative_volume(overflowing).is_err());
    }
}
