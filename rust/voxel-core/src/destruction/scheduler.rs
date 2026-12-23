//! Per-surface routing. Timings are local microseconds, never device names.
use std::time::{Duration, Instant};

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
    Predict,
    Sustained,
    Cpu,
    Gpu,
}

/// Optional exploration by the two forecast policies. Normal routing,
/// including device loss and queue pressure, never waits for a probe.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum ProbeMode {
    #[default]
    Periodic,
    Disabled,
    Adaptive,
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
    pub keep: bool,
    pub pressure: u8,
    pub probe: bool,
    pub penalty_us: u32,
    pub baseline_us: u32,
    budget_us: u32,
}

#[derive(Default)]
struct Conditions {
    level: u8,
    cool_samples: u8,
    overload_us: u32,
}

impl Conditions {
    fn sample(&mut self, level: u8) {
        if level >= self.level {
            self.level = level;
            self.cool_samples = 0;
        } else {
            self.cool_samples += 1;
            if self.cool_samples == 3 {
                self.level = level;
                self.cool_samples = 0;
            }
        }
    }

    fn observe_frame(&mut self, us: u32, budget: u32) {
        if us > budget + budget / 10 {
            self.overload_us = (self.overload_us + us.min(100_000)).min(3_000_000);
        } else {
            self.overload_us = self.overload_us.saturating_sub(us.min(100_000));
        }
    }

    fn pressure(&self) -> u8 {
        self.level.max(u8::from(self.overload_us >= 1_500_000))
    }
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
    published: Option<i64>,
    steady: [History; 3],
    penalties: [History; 3],
    conditions: Conditions,
    consecutive: u32,
    probes: ProbeMode,
    since: Option<Instant>,
    last_was_probe: bool,
    probe_reversed: bool,
}

impl Scheduler {
    /// Signal normalized by the owner. 0 = nominal, 1 = elevated, 2 = hot.
    /// A zero power ratio means unavailable. Call once per sensor sample.
    pub fn environment(&mut self, thermal: u8, saver: bool, load_permille: u32) -> u8 {
        let power = if saver {
            2
        } else {
            u8::from(load_permille >= 1500)
        };
        self.conditions.sample(thermal.min(2).max(power));
        self.conditions.pressure()
    }

    pub fn set_probe_mode(&mut self, mode: ProbeMode) {
        self.probes = mode;
    }

    fn probe_due(&self, current: Path, other: Path, load: Load) -> bool {
        if self.consecutive < WINDOW as u32 {
            return false;
        }
        let Some(since) = self.since else {
            return false;
        };
        let age = since.elapsed();
        if age < Duration::from_secs(4) {
            return false;
        }
        let running = self.history[current as usize].estimate();
        let candidate = self.history[other as usize].estimate();
        let queue = if other == Path::Cpu {
            load.cpu_queue_us
        } else {
            load.gpu_queue_us
        };
        let extra = self.penalty(other);
        let limit = load.budget_us.clamp(1, MAX_US).max(running.frame);
        // Avoid spending more than a quarter of the interval on a switch,
        // or probing a destination already expected to miss the interval.
        if extra > limit / 4 || candidate.host + extra + queue.min(MAX_US) > limit {
            return false;
        }
        // A one-build excursion gives little reason to try again soon.
        // Leave the short interval for close estimates with frame headroom.
        let close = running.frame.abs_diff(candidate.frame) <= running.frame / 10;
        (close && running.frame <= load.budget_us && !self.probe_reversed)
            || age >= Duration::from_secs(12)
    }

    fn penalty(&self, destination: Path) -> u32 {
        self.penalties[destination as usize].estimate().host
    }

    fn forecast(&self, gpu: Path, mut load: Load, pressure: u8) -> (Path, bool) {
        let budget = load.budget_us.clamp(1, MAX_US);
        // Actual backlog takes priority over exploration and predicted cost.
        if load.cpu_queue_us.abs_diff(load.gpu_queue_us) >= budget {
            return (self.choose(gpu, load), false);
        }
        let Some(prev) = self.last else {
            return (self.choose(gpu, load), false);
        };
        let other = if prev == Path::Cpu { gpu } else { Path::Cpu };
        // A probe always rebuilds. Cached displays do not age cost samples.
        if self.probes == ProbeMode::Periodic && self.consecutive >= 120 && pressure == 0 {
            return (other, true);
        }
        // Spread the extra host work over a short four-rebuild horizon.
        let actual = load;
        let amortized = self.penalty(other).div_ceil(4);
        let queue = if other == Path::Cpu {
            &mut load.cpu_queue_us
        } else {
            &mut load.gpu_queue_us
        };
        *queue = queue.saturating_add(amortized);
        let selected = self.choose(gpu, load);
        if self.probes == ProbeMode::Adaptive
            && pressure == 0
            && selected != other
            && self.probe_due(prev, other, actual)
        {
            return (other, true);
        }
        (selected, false)
    }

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
        let pressure = if policy == Policy::Sustained {
            self.conditions.pressure()
        } else {
            0
        };
        // A kept result must have completed publication on this owner.
        let reusable = self.last.filter(|&path| {
            pressure > 0
                && self.published == Some(revision)
                && self.pending.is_none()
                && (path == Path::Cpu || (available && self.resident == Some(revision)))
        });
        let (path, probe) = if let Some(cached) = reusable {
            (cached, false)
        } else {
            match policy {
                _ if !available => (Path::Cpu, false),
                Policy::Cpu => (Path::Cpu, false),
                Policy::Gpu => (gpu, false),
                Policy::Auto => (self.choose(gpu, load), false),
                Policy::Predict | Policy::Sustained => self.forecast(gpu, load, pressure),
            }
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
            keep: reusable.is_some(),
            pressure,
            probe,
            penalty_us: if switched { self.penalty(path) } else { 0 },
            baseline_us: self.steady[path as usize].estimate().host,
            budget_us: load.budget_us.clamp(1, MAX_US),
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
        if p.probe || (success && (self.last.is_none() || p.switched)) {
            // A failed probe must not trigger a retry on every frame.
            self.since = Some(Instant::now());
        }
        if !success {
            if p.path != Path::Cpu {
                self.resident = None;
            }
            return false;
        }
        if frame_us > 0 {
            self.conditions.observe_frame(frame_us, p.budget_us);
        }
        if p.keep {
            return true;
        }
        if self.last_was_probe {
            self.probe_reversed = p.switched;
        }
        self.last_was_probe = p.probe;
        self.published = self.revision;
        self.consecutive = if p.switched {
            1
        } else {
            self.consecutive.saturating_add(1)
        };
        if p.path != Path::Cpu {
            self.resident = self.revision;
        }
        self.last = Some(p.path);
        if host_us > 0 && frame_us > 0 {
            let cost = Cost {
                host: host_us.min(MAX_US),
                frame: frame_us.min(MAX_US),
            };
            let slot = p.path as usize;
            self.history[slot].push(cost);
            if !p.switched {
                self.steady[slot].push(cost);
            } else if p.baseline_us > 0 {
                self.penalties[slot].push(Cost {
                    host: cost.host.saturating_sub(p.baseline_us),
                    frame: 0,
                });
            }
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
    #[test]
    fn only_a_published_revision_can_skip_work_and_cooling_is_debounced() {
        let mut s = Scheduler::default();
        assert_eq!(s.environment(1, false, 0), 1);
        let first = s.request(1, true, Policy::Sustained, IDLE).unwrap();
        assert!(!first.keep);
        assert!(s.finish(first.ticket, true, 200, 8000));
        let cached = s.request(1, true, Policy::Sustained, IDLE).unwrap();
        assert!(cached.keep);
        assert!(s.finish(cached.ticket, true, 10, 7000));
        assert_eq!(s.history[0].len, 1);
        let edit = s.request(2, true, Policy::Sustained, IDLE).unwrap();
        assert!(!edit.keep);
        assert!(!s.finish(edit.ticket, false, 0, 0));
        assert!(!s.request(2, true, Policy::Sustained, IDLE).unwrap().keep);
        assert_eq!(s.environment(0, true, 0), 2);
        for _ in 0..2 {
            assert_eq!(s.environment(0, false, 0), 2);
        }
        assert_eq!(s.environment(0, false, 0), 0);
        assert_eq!(s.environment(0, false, 1500), 1);
    }

    #[test]
    fn sustained_misses_reduce_refresh_work_and_recover() {
        let mut s = Scheduler::default();
        for rev in 0..80 {
            let d = s.request(rev, false, Policy::Sustained, IDLE).unwrap();
            assert!(!d.keep);
            s.finish(d.ticket, true, 500, 25000);
        }
        let d = s.request(79, false, Policy::Sustained, IDLE).unwrap();
        assert!(d.keep);
        for _ in 0..80 {
            let d = s.request(79, false, Policy::Sustained, IDLE).unwrap();
            s.finish(d.ticket, true, 500, 10000);
        }
        assert!(!s.request(79, false, Policy::Sustained, IDLE).unwrap().keep);
    }

    #[test]
    fn learn_directional_switch_cost_and_amortize_it() {
        let mut s = Scheduler::default();
        for rev in 0..5 {
            let d = s.request(rev, true, Policy::Cpu, IDLE).unwrap();
            s.finish(d.ticket, true, 3000, 8900);
        }
        for rev in 5..10 {
            let d = s.request(rev, true, Policy::Gpu, IDLE).unwrap();
            s.finish(d.ticket, true, 1000, 11400);
        }
        let measured = s.request(10, true, Policy::Cpu, IDLE).unwrap();
        assert_eq!(measured.baseline_us, 3000);
        s.finish(measured.ticket, true, 19000, 19000);
        let d = s.request(11, true, Policy::Gpu, IDLE).unwrap();
        s.finish(d.ticket, true, 1000, 11400);
        assert_eq!(s.choose(Path::Upload, IDLE), Path::Cpu);
        let forecast = s.request(12, true, Policy::Predict, IDLE).unwrap();
        assert_eq!(forecast.path, Path::Upload);
        let forced = s.request(12, true, Policy::Cpu, IDLE).unwrap();
        assert_eq!(forced.penalty_us, 16000);
        assert!(!s.finish(forecast.ticket, true, 99999, 99999));
        assert_eq!(s.penalty(Path::Cpu), 16000);
    }

    fn probe_ready(age: u64) -> Scheduler {
        let mut s = trained();
        s.set_probe_mode(ProbeMode::Adaptive);
        s.consecutive = 120;
        s.since = Some(Instant::now() - Duration::from_secs(age));
        s
    }

    #[test]
    fn adaptive_uses_elapsed_time_and_distinguishes_close_estimates() {
        let mut s = probe_ready(0);
        let early = s.request(5, true, Policy::Predict, IDLE).unwrap();
        assert!(!early.probe && early.path == Path::Resident);
        s.finish(early.ticket, true, 50, 8300);
        s.since = Some(Instant::now() - Duration::from_secs(5));
        let probe = s.request(5, true, Policy::Predict, IDLE).unwrap();
        assert!(probe.probe && probe.switched && probe.path == Path::Cpu);
        assert!(!s.finish(probe.ticket, false, 0, 0));
        assert!(!s.request(5, true, Policy::Predict, IDLE).unwrap().probe);

        let mut slower = probe_ready(5);
        for _ in 0..WINDOW {
            slower.history[0].push(Cost {
                frame: 15000,
                host: 3000,
            });
        }
        let stay = slower.request(5, true, Policy::Predict, IDLE).unwrap();
        assert!(!stay.probe && !stay.switched);
        slower.finish(stay.ticket, true, 50, 8300);
        slower.since = Some(Instant::now() - Duration::from_secs(13));
        assert!(
            slower
                .request(5, true, Policy::Predict, IDLE)
                .unwrap()
                .probe
        );
    }

    #[test]
    fn a_reversed_probe_or_an_overrun_defers_the_next_trial() {
        let mut s = probe_ready(5);
        let probe = s.request(5, true, Policy::Predict, IDLE).unwrap();
        assert!(probe.probe);
        s.finish(probe.ticket, true, 3000, 8900);
        let back = s.request(5, true, Policy::Predict, IDLE).unwrap();
        assert!(back.switched && !back.probe);
        s.finish(back.ticket, true, 50, 8300);
        s.consecutive = 120;
        s.since = Some(Instant::now() - Duration::from_secs(6));
        assert!(!s.probe_due(Path::Resident, Path::Cpu, IDLE));
        s.since = Some(Instant::now() - Duration::from_secs(13));
        assert!(s.probe_due(Path::Resident, Path::Cpu, IDLE));

        let s = probe_ready(6);
        let over = Load {
            budget_us: 8000,
            ..IDLE
        };
        assert!(!s.probe_due(Path::Resident, Path::Cpu, over));
        assert!(s.probe_due(Path::Resident, Path::Cpu, IDLE));
    }

    #[test]
    fn expensive_or_pressured_probes_wait_but_queue_switches_do_not() {
        let mut s = probe_ready(15);
        for _ in 0..WINDOW {
            s.penalties[0].push(Cost {
                frame: 0,
                host: 5000,
            });
        }
        let cost = s.request(5, true, Policy::Predict, IDLE).unwrap();
        assert!(!cost.probe && !cost.switched);
        s.finish(cost.ticket, true, 50, 8300);
        s.penalties[0] = History::default();
        s.environment(2, false, 0);
        let kept = s.request(5, true, Policy::Sustained, IDLE).unwrap();
        assert!(kept.keep && !kept.probe);
        s.finish(kept.ticket, true, 0, 8300);
        let load = Load {
            gpu_queue_us: IDLE.budget_us,
            ..IDLE
        };
        let forced = s.request(6, true, Policy::Sustained, load).unwrap();
        assert!(forced.switched && !forced.probe && forced.path == Path::Cpu);
        s.finish(forced.ticket, true, 3000, 8900);
        assert!(s.since.unwrap().elapsed() < Duration::from_secs(4));
    }

    #[test]
    fn disabling_probes_still_allows_economic_switches() {
        let mut s = probe_ready(15);
        s.set_probe_mode(ProbeMode::Disabled);
        let stay = s.request(5, true, Policy::Predict, IDLE).unwrap();
        assert!(!stay.probe && !stay.switched);
        s.finish(stay.ticket, true, 50, 8300);
        let change = s.request(6, true, Policy::Predict, IDLE).unwrap();
        assert!(change.switched && !change.probe && change.path == Path::Cpu);
    }

    #[test]
    fn reprobe_only_with_headroom_and_no_backlog() {
        let mut s = trained();
        s.consecutive = 120;
        let p = s.request(5, true, Policy::Predict, IDLE).unwrap();
        assert!(p.probe && p.switched && p.path == Path::Cpu);
        s.environment(2, false, 0);
        assert!(!s.request(6, true, Policy::Sustained, IDLE).unwrap().probe);
        let load = Load {
            gpu_queue_us: 60000,
            ..IDLE
        };
        assert_eq!(
            s.request(7, true, Policy::Predict, load).unwrap().path,
            Path::Cpu
        );
    }
}
