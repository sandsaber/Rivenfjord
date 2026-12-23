//! Per-surface routing. Timings are local microseconds, never device names.
const WINDOW: usize = 9;
const WARM: usize = 4;
const MAX_US: u32 = 10_000_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Path {
    Cpu,
    Upload,
    Resident,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Policy {
    Auto,
    Cpu,
    Gpu,
}

#[derive(Clone, Copy, Default)]
struct Cost {
    host: u32,
    frame: u32,
}

#[derive(Default)]
struct History {
    samples: [Cost; WINDOW],
    len: usize,
    next: usize,
}

impl History {
    fn push(&mut self, cost: Cost) {
        self.samples[self.next] = cost;
        self.next = (self.next + 1) % WINDOW;
        self.len = (self.len + 1).min(WINDOW);
    }

    fn estimate(&self) -> Cost {
        let mut samples = self.samples;
        let mid = self.len / 2;
        samples[..self.len].sort_unstable_by_key(|s| s.frame);
        let frame = samples[mid].frame;
        samples[..self.len].sort_unstable_by_key(|s| s.host);
        Cost {
            frame,
            host: samples[mid].host,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Load {
    pub cpu_queue_us: u32,
    pub gpu_queue_us: u32,
    pub viewport_us: u32,
    pub budget_us: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Decision {
    pub ticket: i64,
    pub path: Path,
    pub switched: bool,
}

/// One stream of monotonically increasing field revisions at a fixed size.
/// A request supersedes the previous ticket even at the same revision.
#[derive(Default)]
pub struct Scheduler {
    revision: Option<i64>,
    resident: Option<i64>,
    pending: Option<Decision>,
    ticket: i64,
    last: Option<Path>,
    history: [History; 3],
}

impl Scheduler {
    fn choose(&self, gpu: Path, load: Load) -> Path {
        let cpu = &self.history[Path::Cpu as usize];
        let device = &self.history[gpu as usize];
        let budget = load.budget_us.clamp(1, MAX_US);
        // Never explore a queue already a frame behind its alternative.
        if load.gpu_queue_us.saturating_sub(load.cpu_queue_us) >= budget {
            return Path::Cpu;
        }
        if load.cpu_queue_us.saturating_sub(load.gpu_queue_us) >= budget {
            return gpu;
        }
        if cpu.len < WARM {
            return Path::Cpu;
        }
        // A fast upload frame can borrow time from the frames that follow.
        // Once reuse has a history, avoid a one-frame excursion onto a slower
        // device just to collect more upload samples.
        let reuse = &self.history[Path::Resident as usize];
        let predict_reuse = gpu == Path::Upload && reuse.len >= WARM && device.len > 0;
        if device.len < WARM && !predict_reuse {
            return gpu;
        }
        let c = cpu.estimate();
        let mut g = device.estimate();
        if predict_reuse {
            g.frame = g.frame.max(reuse.estimate().frame);
        }
        let draw = load.viewport_us.min(MAX_US);
        // Prefer spare host time within budget. When drawing already fills
        // the frame, rank by frame latency and outstanding work instead.
        let mut left = c.frame.max(draw).max(c.host) + load.cpu_queue_us.min(MAX_US);
        let mut right = g.frame.max(draw).max(g.host) + load.gpu_queue_us.min(MAX_US);
        if left.max(right) <= budget {
            left += c.host / 8;
            right += g.host / 8;
        }
        let margin = (left.min(right) / 50).max(100);
        if left.abs_diff(right) <= margin {
            return if self.last == Some(Path::Cpu) {
                Path::Cpu
            } else {
                gpu
            };
        }
        if left < right {
            Path::Cpu
        } else {
            gpu
        }
    }

    pub fn request(
        &mut self,
        revision: i64,
        available: bool,
        policy: Policy,
        load: Load,
    ) -> Option<Decision> {
        if revision < 0 || self.revision.is_some_and(|r| revision < r) {
            return None;
        }
        let ticket = self.ticket.checked_add(1)?;
        if !available || self.pending.is_some_and(|p| p.path != Path::Cpu) {
            // A superseded write might still touch the input buffer.
            self.resident = None;
        }
        let gpu = if self.resident == Some(revision) {
            Path::Resident
        } else {
            Path::Upload
        };
        let path = match policy {
            _ if !available => Path::Cpu,
            Policy::Cpu => Path::Cpu,
            Policy::Gpu => gpu,
            Policy::Auto => self.choose(gpu, load),
        };
        self.revision = Some(revision);
        self.ticket = ticket;
        let switched = self
            .last
            .is_some_and(|prev| (prev == Path::Cpu) != (path == Path::Cpu));
        let decision = Decision {
            ticket,
            path,
            switched,
        };
        self.pending = Some(decision);
        Some(decision)
    }

    pub fn is_current(&self, ticket: i64) -> bool {
        self.pending.is_some_and(|p| p.ticket == ticket)
    }

    /// Reject late callbacks before they affect either ownership or timing.
    pub fn finish(&mut self, ticket: i64, success: bool, host_us: u32, frame_us: u32) -> bool {
        let Some(p) = self.pending.filter(|p| p.ticket == ticket) else {
            return false;
        };
        self.pending = None;
        if !success {
            if p.path != Path::Cpu {
                self.resident = None;
            }
            return false;
        }
        if p.path != Path::Cpu {
            self.resident = self.revision;
        }
        self.last = Some(p.path);
        if host_us > 0 && frame_us > 0 {
            self.history[p.path as usize].push(Cost {
                host: host_us.min(MAX_US),
                frame: frame_us.min(MAX_US),
            });
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const IDLE: Load = Load {
        cpu_queue_us: 0,
        gpu_queue_us: 0,
        viewport_us: 3000,
        budget_us: 16667,
    };
    fn trained() -> Scheduler {
        let mut s = Scheduler::default();
        for rev in 0..6 {
            for (policy, host, frame) in [
                (Policy::Cpu, 3000, 8900),
                (Policy::Gpu, 1200, 11400),
                (Policy::Gpu, 50, 8300),
            ] {
                let d = s.request(rev, true, policy, IDLE).unwrap();
                assert!(s.finish(d.ticket, true, host, frame));
            }
        }
        s
    }

    #[test]
    fn upload_and_reuse_have_different_costs() {
        let mut s = trained();
        let same = s.request(5, true, Policy::Auto, IDLE).unwrap();
        assert_eq!(same.path, Path::Resident);
        s.finish(same.ticket, true, 0, 0);
        let fresh = s.request(6, true, Policy::Auto, IDLE).unwrap();
        assert_eq!(fresh.path, Path::Cpu);
        assert!(fresh.switched);
        s.finish(fresh.ticket, true, 0, 0);
        let load = Load {
            cpu_queue_us: 5000,
            ..IDLE
        };
        assert_eq!(
            s.request(6, true, Policy::Auto, load).unwrap().path,
            Path::Upload
        );
    }

    #[test]
    fn render_backlog_failure_and_device_loss_use_safe_paths() {
        let mut s = trained();
        let load = Load {
            gpu_queue_us: 5000,
            ..IDLE
        };
        let d = s.request(5, true, Policy::Auto, load).unwrap();
        assert_eq!(d.path, Path::Cpu);
        s.finish(d.ticket, true, 3000, 8900);
        let d = s.request(5, true, Policy::Gpu, IDLE).unwrap();
        assert_eq!(d.path, Path::Resident);
        assert!(!s.finish(d.ticket, false, 1, 1));
        assert_eq!(
            s.request(5, true, Policy::Gpu, IDLE).unwrap().path,
            Path::Upload
        );
        let lost = s.request(5, false, Policy::Gpu, IDLE).unwrap();
        assert_eq!(lost.path, Path::Cpu);
        s.finish(lost.ticket, true, 0, 0);
        assert_eq!(
            s.request(5, true, Policy::Gpu, IDLE).unwrap().path,
            Path::Upload
        );
    }

    #[test]
    fn superseded_and_replayed_work_cannot_publish_or_train() {
        let mut s = trained();
        let first = s.request(6, true, Policy::Gpu, IDLE).unwrap();
        assert!(s.request(5, false, Policy::Cpu, IDLE).is_none());
        assert!(s.is_current(first.ticket));
        let next = s.request(7, true, Policy::Gpu, IDLE).unwrap();
        assert!(!s.is_current(first.ticket));
        assert!(!s.finish(first.ticket, true, 1, 1));
        assert!(s.is_current(next.ticket));
        assert!(s.finish(next.ticket, true, 0, 0));
        assert!(!s.finish(next.ticket, true, 1, 1));
        assert_eq!(s.history[Path::Upload as usize].len, 6);
        assert_eq!(
            s.request(7, true, Policy::Gpu, IDLE).unwrap().path,
            Path::Resident
        );
    }

    #[test]
    fn bounded_feedback_rejects_spikes_and_tracks_sustained_regression() {
        let mut s = trained();
        for i in 0..6 {
            let d = s.request(5, true, Policy::Gpu, IDLE).unwrap();
            s.finish(d.ticket, true, 50, 30000);
            if i == 0 {
                assert_eq!(s.choose(Path::Resident, IDLE), Path::Resident);
            }
        }
        assert_eq!(s.choose(Path::Resident, IDLE), Path::Cpu);
        assert_eq!(s.history[Path::Resident as usize].len, WINDOW);
    }

    #[test]
    fn meeting_budget_breaks_ties_by_host_time_without_flapping() {
        let mut s = trained();
        let pressure = Load {
            viewport_us: 22000,
            ..IDLE
        };
        assert_eq!(s.choose(Path::Upload, pressure), Path::Upload);
        let d = s.request(5, true, Policy::Cpu, IDLE).unwrap();
        s.finish(d.ticket, true, 0, 0);
        assert_eq!(s.choose(Path::Upload, pressure), Path::Cpu);
        let slack = Load {
            budget_us: 25000,
            viewport_us: 12000,
            ..IDLE
        };
        assert_eq!(s.choose(Path::Resident, slack), Path::Resident);
    }

    #[test]
    fn cold_probe_yields_to_a_full_frame_of_backlog() {
        let mut s = Scheduler::default();
        let cpu_busy = Load {
            cpu_queue_us: IDLE.budget_us,
            ..IDLE
        };
        assert_eq!(
            s.request(0, true, Policy::Auto, cpu_busy).unwrap().path,
            Path::Upload
        );
        let gpu_busy = Load {
            gpu_queue_us: IDLE.budget_us,
            ..IDLE
        };
        assert_eq!(
            s.request(0, true, Policy::Auto, gpu_busy).unwrap().path,
            Path::Cpu
        );
        assert_eq!(
            s.request(0, false, Policy::Auto, cpu_busy).unwrap().path,
            Path::Cpu
        );
    }

    #[test]
    fn quick_upload_does_not_hide_expensive_resident_frames() {
        let mut s = Scheduler::default();
        for _ in 0..4 {
            s.history[Path::Cpu as usize].push(Cost {
                host: 3000,
                frame: 22000,
            });
            s.history[Path::Resident as usize].push(Cost {
                host: 20,
                frame: 33000,
            });
        }
        s.history[Path::Upload as usize].push(Cost {
            host: 800,
            frame: 18000,
        });
        assert_eq!(s.choose(Path::Upload, IDLE), Path::Cpu);
    }
}
