//! Thin adapter for one visual surface and its device-local measurements.
use godot::prelude::*;
use voxel_core::destruction::scheduler::{Load, Path, Policy, ProbeMode, Scheduler};

#[derive(GodotClass)]
#[class(base=RefCounted, init, rename = RivenSurfaceScheduler)]
pub struct RivenSurfaceSchedulerGD {
    scheduler: Scheduler,
}

#[godot_api]
impl RivenSurfaceSchedulerGD {
    #[func]
    fn configure_probes(&mut self, mode: i32) -> bool {
        let mode = match mode {
            0 => ProbeMode::Periodic,
            1 => ProbeMode::Disabled,
            2 => ProbeMode::Adaptive,
            _ => return false,
        };
        self.scheduler.set_probe_mode(mode);
        true
    }

    #[func]
    fn environment(&mut self, thermal: i32, saver: bool, load_permille: i32) -> i32 {
        if !(0..=2).contains(&thermal) || load_permille < 0 {
            return -1;
        }
        i32::from(
            self.scheduler
                .environment(thermal as u8, saver, load_permille as u32),
        )
    }

    #[func]
    #[allow(clippy::too_many_arguments)]
    fn request(
        &mut self,
        revision: i64,
        gpu_available: bool,
        cpu_queue_us: i32,
        gpu_queue_us: i32,
        viewport_us: i32,
        budget_us: i32,
        #[opt(default = 0)] policy: i32,
    ) -> VarDictionary {
        let mut out = VarDictionary::new();
        let policy = match policy {
            0 => Policy::Auto,
            1 => Policy::Cpu,
            2 => Policy::Gpu,
            3 => Policy::Predict,
            4 => Policy::Sustained,
            _ => return out,
        };
        if cpu_queue_us < 0 || gpu_queue_us < 0 || viewport_us < 0 || budget_us <= 0 {
            return out;
        }
        let load = Load {
            cpu_queue_us: cpu_queue_us as u32,
            gpu_queue_us: gpu_queue_us as u32,
            viewport_us: viewport_us as u32,
            budget_us: budget_us as u32,
        };
        if let Some(d) = self
            .scheduler
            .request(revision, gpu_available, policy, load)
        {
            out.set("ticket", d.ticket);
            out.set(
                "path",
                match d.path {
                    Path::Cpu => "cpu",
                    Path::Upload => "upload",
                    Path::Resident => "resident",
                },
            );
            out.set("switched", d.switched);
            if matches!(policy, Policy::Predict | Policy::Sustained) {
                out.set("keep", d.keep);
                out.set("pressure", i32::from(d.pressure));
                out.set("probe", d.probe);
                out.set("penalty_us", i64::from(d.penalty_us));
                out.set("baseline_us", i64::from(d.baseline_us));
            }
        }
        out
    }

    #[func]
    fn is_current(&self, ticket: i64) -> bool {
        self.scheduler.is_current(ticket)
    }

    #[func]
    fn finish(&mut self, ticket: i64, success: bool, host_us: i32, frame_us: i32) -> bool {
        self.scheduler.finish(
            ticket,
            success,
            host_us.max(0) as u32,
            frame_us.max(0) as u32,
        )
    }
}
