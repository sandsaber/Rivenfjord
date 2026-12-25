mod aim;
mod checkpoint;
mod gpu;
mod scene;
mod stream;
mod wall;
mod writer;

use gpu::Renderer;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};
use stream::Gallery;
use wall::Wall;
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::{ElementState, MouseButton, StartCause, TouchPhase, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{Window, WindowId},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const STEPS: [u32; 7] = [0, 20, 48, 70, 115, 160, 180];

#[derive(PartialEq, Clone, Copy)]
enum Mode {
    Play,
    Record,
    Resume,
    Time,
}

pub(crate) enum World {
    Wall(Box<Wall>),
    Mine(Box<Gallery>),
}

#[derive(PartialEq, Clone, Copy)]
enum Streaming {
    Original,
    Sync,
    Prefetch,
}

struct Host {
    crash_replay: bool,
    roof_replay: bool,
    spawn: fn() -> aim::Player,
    flood_replay: bool,
    jam_replay: bool,
    drift_replay: bool,
    route: aim::DriftRoute,
    player: Option<aim::Player>,
    streaming: Streaming,
    gpu: Option<Renderer>,
    frame: u32,
    world: World,
    trace: String,
    dir: PathBuf,
    mode: Mode,
    offscreen: bool,
    next_frame: Option<Instant>,
    warmup: Option<Instant>,
    last: Option<Instant>,
    intervals: Vec<u128>,
    cart: f32,
    dirty: bool,
    error: Option<String>,
}

/// Alternate the two in-process paths on the same pair of durable slots.
/// Include buffer submission and keep geometry and state checks outside the timer.
fn compare_reload(m: &mut Gallery, gpu: &mut Renderer, dir: &Path) -> Result<()> {
    let reference = m.records()?;
    let geometry = m.fingerprint();
    let centre = m.centre;
    let mut report = String::from("pair,mode,restore_ns,submit_ns,rebuilt\n");
    for round in 0..12 {
        for fast in [round % 2 == 1, round % 2 == 0] {
            let start = Instant::now();
            let mode = if fast {
                m.restore_at(dir, true, centre)?;
                gpu.invalidate_world();
                "reuse"
            } else {
                m.reload(dir, true)?;
                m.focus(centre)?;
                gpu.clear_chunks();
                "rebuild"
            };
            let restored = start.elapsed().as_nanos();
            gpu.sync_chunks(m)?;
            let submit = start.elapsed().as_nanos() - restored;
            if m.records()? != reference || m.fingerprint() != geometry {
                return Err("reload changed the world or its mesh".into());
            }
            report.push_str(&format!(
                "{round},{mode},{restored},{submit},{}\n",
                m.rebuilt
            ));
        }
    }
    fs::write(dir.join("reload.csv"), report)?;
    Ok(())
}

impl Host {
    fn new(root: &Path, mode: &str) -> Result<Self> {
        let crash_replay = matches!(mode, "save-crash" | "save-recover");
        let roof_replay = mode.starts_with("roof-");
        let flood_replay = mode.starts_with("flood-");
        let jam_replay = mode.starts_with("jam-");
        let drift_replay =
            mode.starts_with("drift-") || mode.starts_with("twin-") || mode.starts_with("retry-");
        use aim::DriftRoute;
        let route = match mode {
            m if m.starts_with("retry-") => DriftRoute::Retry,
            "twin-offset" => DriftRoute::Offset,
            "drift-wide" | "drift-wide-time" => DriftRoute::Wide,
            m if m.starts_with("twin") => DriftRoute::Twin,
            _ => DriftRoute::Narrow,
        };
        let spawn: fn() -> aim::Player = match mode {
            "roof" => aim::Player::at_roof,
            "flood" => aim::Player::at_lake,
            "jam" => aim::Player::at_rack,
            "drift" | "twin" => aim::Player::at_frame,
            _ => aim::Player::default,
        };
        let background = drift_replay
            || matches!(mode, "drift" | "twin")
            || jam_replay
            || mode == "jam"
            || roof_replay
            || flood_replay
            || crash_replay
            || matches!(mode, "save-time" | "dig" | "roof" | "flood");
        let player = (background
            || matches!(mode, "dig-sync" | "dig-record" | "dig-resume" | "dig-time"))
        .then(spawn);
        let streaming = match mode {
            _ if player.is_some() => Streaming::Prefetch,
            "mine" | "ahead" | "ahead-time" | "ahead-resume" => Streaming::Prefetch,
            "mine-sync" | "sync" | "sync-time" | "sync-resume" => Streaming::Sync,
            _ => Streaming::Original,
        };
        let (mode, folder) = match mode {
            "dig" | "dig-sync" | "roof" | "flood" => (Mode::Play, "dig"),
            "retry-control" => (Mode::Record, "retry-full"),
            "retry-record" => (Mode::Record, "retry"),
            "retry-resume" => (Mode::Resume, "retry"),
            "twin" => (Mode::Play, "twin-play"),
            "twin-time" => (Mode::Time, "twin-time"),
            "twin-offset" => (Mode::Record, "twin-offset"),
            "twin-control" => (Mode::Record, "twin-full"),
            "twin-record" => (Mode::Record, "twin"),
            "twin-resume" => (Mode::Resume, "twin"),
            "drift" => (Mode::Play, "drift-play"),
            "drift-wide" => (Mode::Record, "drift-wide"),
            "drift-control" => (Mode::Record, "drift-full"),
            "drift-record" => (Mode::Record, "drift"),
            "drift-resume" => (Mode::Resume, "drift"),
            "drift-time" => (Mode::Time, "drift-time"),
            "drift-wide-time" => (Mode::Time, "drift-wide-time"),
            "jam" => (Mode::Play, "jam-play"),
            "jam-fixed" => (Mode::Record, "jam-fixed"),
            "jam-control" => (Mode::Record, "jam-full"),
            "jam-record" => (Mode::Record, "jam"),
            "jam-resume" => (Mode::Resume, "jam"),
            "jam-time" => (Mode::Time, "jam-time"),
            "jam-fixed-time" => (Mode::Time, "jam-fixed-time"),
            "flood-control" => (Mode::Record, "flood-full"),
            "flood-record" => (Mode::Record, "flood"),
            "flood-resume" => (Mode::Resume, "flood"),
            "flood-time" => (Mode::Time, "flood-time"),
            "flood-full-time" => (Mode::Time, "flood-full-time"),
            "roof-control" => (Mode::Record, "roof-full"),
            "roof-record" => (Mode::Record, "roof"),
            "roof-resume" => (Mode::Resume, "roof"),
            "roof-time" => (Mode::Time, "roof-time"),
            "roof-full-time" => (Mode::Time, "roof-full-time"),
            "save-time" => (Mode::Time, "save-time"),
            "save-crash" => (Mode::Record, "crash"),
            "save-recover" => (Mode::Resume, "crash"),
            "dig-record" => (Mode::Record, "aim"),
            "dig-resume" => (Mode::Resume, "aim"),
            "dig-time" => (Mode::Time, "aim-time"),
            "play" => (Mode::Play, "play"),
            "record" => (Mode::Record, "record"),
            "resume" => (Mode::Resume, "record"),
            "time" => (Mode::Time, "time"),
            "mine" | "mine-sync" => (Mode::Play, "mine"),
            "ahead" => (Mode::Record, "ahead"),
            "ahead-resume" => (Mode::Resume, "ahead"),
            "ahead-time" => (Mode::Time, "ahead-time"),
            "sync" => (Mode::Record, "sync"),
            "sync-resume" => (Mode::Resume, "sync"),
            "sync-time" => (Mode::Time, "sync-time"),
            "mine-record" => (Mode::Record, "stream"),
            "mine-resume" => (Mode::Resume, "stream"),
            "mine-time" => (Mode::Time, "stream-time"),
            "resident" => (Mode::Record, "resident"),
            "resident-time" => (Mode::Time, "resident-time"),
            _ => return Err("unknown host mode".into()),
        };
        let dir = root.join(folder);
        let path = dir.join("wall.rv");
        fs::create_dir_all(root)?;
        match mode {
            Mode::Play => fs::create_dir_all(&dir)?,
            Mode::Record | Mode::Time => fs::create_dir(&dir)?,
            Mode::Resume if !dir.join("saved").is_file() || dir.join("done").exists() => {
                return Err("missing or completed capture".into())
            }
            Mode::Resume => (),
        }
        let (world, frame, cart) = if matches!(folder, "play" | "record" | "time") {
            if mode != Mode::Resume && !path.try_exists()? {
                Wall::fresh()?.save(&path)?;
            }
            let wall = Wall::load(&path)?;
            if mode == Mode::Resume && wall.step != 5 {
                return Err("wrong wall checkpoint".into());
            }
            let cart = if wall.step == 5 { 1.7 } else { -2.44 };
            (
                World::Wall(Box::new(wall)),
                if mode == Mode::Resume { 180 } else { 0 },
                cart,
            )
        } else {
            let seed = root.join("seed.0");
            if player.is_none() && matches!(mode, Mode::Record | Mode::Time) && seed.try_exists()? {
                fs::copy(seed, dir.join("shift.0"))?;
            }
            if crash_replay && mode == Mode::Resume {
                let tmp = dir.join("shift.tmp");
                if !dir.join("partial").is_file() || !tmp.is_file() {
                    return Err("missing interrupted write".into());
                }
                fs::copy(tmp, dir.join("torn.part"))?;
            }
            if (folder.starts_with("drift") || route.twin() || route == DriftRoute::Retry)
                && mode != Mode::Resume
            {
                Gallery::seed_frame(&dir, route == DriftRoute::Wide, route.twin())?;
            }
            if folder.starts_with("jam") && mode != Mode::Resume {
                Gallery::seed_channel(&dir, folder.starts_with("jam-fixed"))?;
            }
            let mut mine = if route.twin() && mode == Mode::Resume {
                let mut m = Gallery::read(&dir, false, true, true, true)?;
                m.focus(54)?;
                m
            } else {
                Gallery::load(
                    &dir,
                    folder.starts_with("resident")
                        || folder.starts_with("roof-full")
                        || folder.starts_with("flood-full")
                        || folder == "jam-full"
                        || folder == "drift-full"
                        || folder == "twin-full"
                        || folder == "retry-full",
                    mode == Mode::Resume,
                    player.is_some(),
                )?
            };
            if background {
                mine.enable_writer(&dir, crash_replay && mode == Mode::Record)?;
            }
            if let Some(player) = &player {
                if !(route.twin() && mode == Mode::Resume) {
                    mine.focus(player.centre())?;
                }
            }
            let expected = if route == DriftRoute::Retry {
                7
            } else if route.twin() {
                340
            } else if drift_replay {
                150
            } else if jam_replay {
                74
            } else if flood_replay {
                299
            } else if roof_replay {
                44
            } else if crash_replay {
                37
            } else if player.is_some() {
                38
            } else {
                45
            };
            if mode == Mode::Resume && mine.tick() != expected {
                return Err("wrong mine checkpoint".into());
            }
            (
                World::Mine(Box::new(mine)),
                if mode == Mode::Resume {
                    if drift_replay {
                        route.resume()
                    } else if jam_replay {
                        61
                    } else if flood_replay {
                        160
                    } else if roof_replay {
                        74
                    } else if crash_replay {
                        152
                    } else {
                        stream::RESTART
                    }
                } else {
                    0
                },
                0.,
            )
        };
        Ok(Self {
            crash_replay,
            roof_replay,
            spawn,
            flood_replay,
            jam_replay,
            drift_replay,
            route,
            player,
            streaming,
            gpu: None,
            world,
            trace: String::new(),
            dir,
            frame,
            mode,
            offscreen: mode != Mode::Play && std::env::var_os("RIVEN_HOST_OFFSCREEN").is_some(),
            next_frame: None,
            warmup: None,
            last: None,
            intervals: Vec::new(),
            cart,
            dirty: false,
            error: None,
        })
    }

    fn flush(&mut self) -> Result<()> {
        if let World::Mine(m) = &mut self.world {
            m.flush(&self.dir)?;
        }
        Ok(())
    }

    fn close(&mut self, el: &ActiveEventLoop) {
        match self.flush() {
            Ok(()) => el.exit(),
            Err(e) => eprintln!("Keeping unsaved edits open: {e}"),
        }
    }

    fn fail(&mut self, el: &ActiveEventLoop, e: Box<dyn std::error::Error>) {
        eprintln!("Host failed: {e}");
        self.error = Some(e.to_string());
        el.exit();
    }

    fn action(&mut self, reload: bool) -> Result<()> {
        let wall = match &mut self.world {
            World::Mine(m) => {
                if reload {
                    let centre = if self.player.is_some() {
                        (self.spawn)().centre()
                    } else {
                        32
                    };
                    if let Err(e) = m.restore_at(&self.dir, self.player.is_some(), centre) {
                        eprintln!("Reload refused: {e}");
                        return Ok(());
                    }
                    // Loading time is outside the simulated fall. Present
                    // the restored pose before accumulating another step.
                    self.last = None;
                    if let Some(player) = &mut self.player {
                        *player = (self.spawn)();
                    }
                    if let Some(g) = self.gpu.as_mut() {
                        g.invalidate_world();
                    }
                } else {
                    m.next_cut(&self.dir)?;
                }
                return Ok(());
            }
            World::Wall(w) => w.as_mut(),
        };
        let path = self.dir.join("wall.rv");
        if reload {
            *wall = Wall::load(&path)?;
            self.dirty = true;
        } else if wall.step == 5 {
            *wall = Wall::fresh()?;
            self.cart = -2.44;
            self.dirty = true;
        } else {
            self.dirty |= wall.advance()?;
        }
        if !reload {
            wall.save(&path)?;
        }
        Ok(())
    }

    fn tick(&mut self) -> Result<bool> {
        if let World::Mine(m) = &mut self.world {
            if let Some(writer) = &mut m.writer {
                writer.poll()?;
            }
        }
        let Some(gpu) = &mut self.gpu else {
            return Ok(false);
        };
        let target = if self.offscreen {
            None
        } else if let Some(frame) = gpu.acquire()? {
            Some(frame)
        } else {
            return Ok(false);
        };
        let now = Instant::now();
        // Window creation can precede the first display-paced acquisition.
        // Warm the same draw path without advancing the edit trace.
        if self.mode == Mode::Time
            && now
                .duration_since(*self.warmup.get_or_insert(now))
                .as_secs_f32()
                < 1.5
        {
            let view = match &self.world {
                World::Wall(_) => scene::view(0., self.cart, 0),
                World::Mine(m) => scene::deep_view(m, 0, false),
            };
            gpu.draw(target, view, None)?;
            return Ok(false);
        }
        let delta = self.last.map(|t| now.duration_since(t));
        self.last = Some(now);
        let i = self.frame;
        let record = matches!(self.mode, Mode::Record | Mode::Resume);
        if self.mode == Mode::Time && i >= 10 {
            if let Some(d) = delta {
                self.intervals.push(d.as_micros());
            }
        }
        if matches!(self.world, World::Wall(_))
            && self.mode != Mode::Play
            && STEPS.contains(&i)
            && i > 0
        {
            self.action(i == 180)?;
        }
        let gpu = self.gpu.as_mut().ok_or("missing renderer")?;
        let (view, restart, end) = match &mut self.world {
            World::Wall(wall) => {
                if STEPS.contains(&i) && record {
                    fs::write(self.dir.join(format!("{i}.cells")), wall.cells())?;
                    fs::write(self.dir.join(format!("{i}.tri")), wall.triangles())?;
                    fs::write(
                        self.dir.join(format!("{i}.clear")),
                        if wall.clear() { "open" } else { "blocked" },
                    )?;
                }
                if self.dirty {
                    gpu.replace_wall(wall);
                    self.dirty = false;
                }
                let t = if self.mode == Mode::Play {
                    if wall.clear() {
                        self.cart =
                            (self.cart + delta.unwrap_or_default().as_secs_f32() * 1.55).min(1.7);
                    }
                    if wall.step >= 3 {
                        330.
                    } else {
                        120.
                    }
                } else {
                    let t = i as f32 * 3.;
                    if wall.clear() {
                        let u = ((t - 292.) / 155.).clamp(0., 1.);
                        self.cart = -2.44 + 4.14 * u * u * (3. - 2. * u);
                    }
                    t
                };
                (scene::view(t, self.cart, wall.step), 180, 200)
            }
            World::Mine(m) => {
                let start = Instant::now();
                let mut stroke = aim::Stroke::default();
                let mut retry = 0;
                if self.mode == Mode::Play && self.player.is_some() {
                    m.update_physics(delta.unwrap_or_default(), &self.dir)?;
                } else if self.drift_replay {
                    if self.route == aim::DriftRoute::Retry && !m.full {
                        retry = m.probe_retry(i, &self.dir)?;
                    }
                    if i == self.route.resume() && self.mode == Mode::Time {
                        if self.route.twin() {
                            m.restore_at(&self.dir, true, m.centre)?;
                            gpu.invalidate_world();
                        } else {
                            m.reload(&self.dir, true)?;
                            gpu.clear_chunks();
                        }
                    }
                    stroke = self
                        .player
                        .as_mut()
                        .ok_or("missing replay camera")?
                        .drift_replay(m, i, &self.dir, self.route)?;
                    if i + 1 == self.route.resume() && record {
                        m.flush(&self.dir)?;
                    }
                } else if self.jam_replay {
                    if i == 61 && self.mode == Mode::Time {
                        m.reload(&self.dir, true)?;
                        gpu.clear_chunks();
                    }
                    stroke = self
                        .player
                        .as_mut()
                        .ok_or("missing replay camera")?
                        .jam_replay(m, i, &self.dir)?;
                    if i == 60 && record {
                        m.flush(&self.dir)?;
                    }
                } else if self.roof_replay || self.flood_replay {
                    let resume = if self.flood_replay { 160 } else { 74 };
                    if i == resume && self.mode == Mode::Time && !m.full {
                        m.reload(&self.dir, true)?;
                        gpu.clear_chunks();
                    }
                    let player = self.player.as_mut().ok_or("missing replay camera")?;
                    stroke = if self.flood_replay {
                        player.flood_replay(m, i, &self.dir)?
                    } else {
                        player.roof_replay(m, i, &self.dir)?
                    };
                    if i + 1 == resume && record {
                        m.flush(&self.dir)?;
                    }
                } else if self.mode != Mode::Play {
                    if i == stream::RESTART && self.mode == Mode::Time && !m.full {
                        m.reload(&self.dir, self.player.is_some())?;
                        gpu.clear_chunks();
                    }
                    if let Some(player) = &mut self.player {
                        // The isolated crash replay loses the last unconfirmed stroke.
                        // Show the restored opening first, then repeat the same aim.
                        if self.crash_replay && i == 151 {
                            m.flush(&self.dir)?;
                        }
                        let input = if self.crash_replay && i == 153 {
                            151
                        } else {
                            i
                        };
                        stroke = player.replay(m, input, &self.dir)?;
                    } else {
                        m.replay(i, &self.dir, record, self.streaming != Streaming::Original)?;
                    }
                }
                if self.streaming == Streaming::Prefetch {
                    m.prepare()?;
                }
                let changed = m.changed;
                gpu.sync_chunks(m)?;
                if self.mode != Mode::Play {
                    self.trace.push_str(&format!(
                        "{i},{},{},{changed},{},{},{},{}",
                        m.tick(),
                        m.resident,
                        m.rebuilt,
                        m.evicted,
                        gpu.page_bytes(),
                        start.elapsed().as_nanos()
                    ));
                    if self.streaming != Streaming::Original {
                        let stats = &m.ahead;
                        self.trace.push_str(&format!(
                            ",{},{},{},{},{},{}",
                            stats.submitted,
                            stats.accepted,
                            stats.rejected,
                            gpu.reused,
                            gpu.staged_bytes(),
                            if record { m.fingerprint() } else { 0 }
                        ));
                    }
                    if self.player.is_some() {
                        let [x, y, z] = stroke.at.unwrap_or([0; 3]);
                        self.trace.push_str(&format!(
                            ",{x},{y},{z},{},{},{}",
                            stroke.removed, stroke.elapsed, stroke.save_ns
                        ));
                        if let Some(writer) = &m.writer {
                            self.trace
                                .push_str(&format!(",{},{}", writer.confirmed, writer.latency_ns));
                        }
                        if self.drift_replay {
                            let drift = m.drift().ok_or("missing frame state")?;
                            let total: i64 = m.water_regions().iter().sum();
                            self.trace.push_str(&format!(
                                ",{},{},{},{},{}",
                                drift.beams.len(),
                                drift.bridge_ticks,
                                total,
                                m.beyond_throat(),
                                crc32fast::hash(bytemuck::cast_slice(m.surface()))
                            ));
                            if self.route == aim::DriftRoute::Retry {
                                self.trace
                                    .push_str(&format!(",{retry},{}", m.frame_version()?));
                            }
                            if let Some(pair) = &drift.pair {
                                self.trace.push_str(&format!(
                                    ",{},{},{},{}",
                                    pair.second_ticks,
                                    pair.masks[0],
                                    pair.masks[1],
                                    m.past_bearings()
                                ));
                            }
                            for b in &drift.beams {
                                for v in [b.centre, b.axis, b.up, b.velocity, b.spin] {
                                    for x in [v.x, v.y, v.z] {
                                        self.trace
                                            .push_str(&format!(",{}", (x * 10000.).round() as i32));
                                    }
                                }
                            }
                            if record {
                                m.audit_roof(&self.dir, i)?;
                            }
                        } else if self.jam_replay {
                            let rack = m.rack().ok_or("missing timber state")?;
                            let total: i64 = m.water_regions().iter().sum();
                            self.trace.push_str(&format!(
                                ",{},{},{},{},{},{},{}",
                                rack.caught,
                                rack.load_n,
                                rack.filtered_n,
                                rack.released,
                                total,
                                m.downstream_ml(),
                                crc32fast::hash(bytemuck::cast_slice(m.surface()))
                            ));
                            for tie in rack.ties {
                                self.trace.push_str(&format!(
                                    ",{},{},{},{}",
                                    tie.z, tie.y, tie.vz, tie.vy
                                ));
                            }
                            if record {
                                m.audit_roof(&self.dir, i)?;
                            }
                        } else if self.roof_replay || self.flood_replay {
                            for (id, r) in m.roofs().iter().enumerate() {
                                let clear = |cart| m.roof_passage(id, cart).map_or(-1, i32::from);
                                self.trace.push_str(&format!(
                                    ",{},{},{},{}",
                                    r.release,
                                    r.bottom_mm,
                                    clear(false),
                                    clear(true)
                                ));
                            }
                            if self.flood_replay {
                                let [pool, west, south, east] = m.water_regions();
                                let crc = crc32fast::hash(bytemuck::cast_slice(m.surface()));
                                self.trace
                                    .push_str(&format!(",{pool},{west},{south},{east},{crc}"));
                            }
                            if record {
                                m.audit_roof(&self.dir, i)?;
                            }
                        } else if record
                            && (stroke.elapsed > 0
                                || matches!(i, 0 | 225 | 240)
                                || self.crash_replay && i == 152)
                        {
                            m.audit(&self.dir, i)?;
                        }
                    }
                    self.trace.push('\n');
                    if self.route.twin() && self.mode == Mode::Time && i == self.route.resume() {
                        compare_reload(m, gpu, &self.dir)?;
                    }
                }
                (
                    match &mut self.player {
                        Some(player) => player.view(m),
                        None => scene::deep_view(m, i, self.mode == Mode::Play),
                    },
                    if self.crash_replay {
                        152
                    } else if self.drift_replay {
                        if m.full || self.route.continuous() {
                            u32::MAX
                        } else {
                            self.route.resume()
                        }
                    } else if self.jam_replay {
                        if m.full || m.rack().is_some_and(|r| r.fixed) {
                            u32::MAX
                        } else {
                            61
                        }
                    } else if self.flood_replay && !m.full {
                        160
                    } else if self.roof_replay && !m.full {
                        74
                    } else if m.full {
                        u32::MAX
                    } else {
                        stream::RESTART
                    },
                    if self.route == aim::DriftRoute::Retry {
                        216
                    } else if self.route.twin() {
                        424
                    } else if self.drift_replay {
                        274
                    } else if self.jam_replay {
                        192
                    } else if self.flood_replay {
                        312
                    } else if self.roof_replay {
                        204
                    } else {
                        stream::LENGTH
                    },
                )
            }
        };
        let shot = record.then(|| self.dir.join(format!("{i:04}.jpg")));
        gpu.draw(target, view, shot.as_deref())?;
        if self.mode == Mode::Play {
            return Ok(false);
        }
        self.frame += 1;
        if matches!(self.world, World::Mine(_))
            && (self.frame == end || (self.mode == Mode::Record && self.frame == restart))
        {
            let name = if self.mode == Mode::Resume {
                "resume.csv"
            } else {
                "pages.csv"
            };
            fs::write(self.dir.join(name), &self.trace)?;
        }
        if self.mode == Mode::Record && self.frame == restart {
            if self.crash_replay {
                // Only this fresh recording directory uses fault injection.
                let start = Instant::now();
                while !self.dir.join("partial").is_file() {
                    if start.elapsed() > Duration::from_secs(5) {
                        return Err("writer did not reach crash point".into());
                    }
                    std::thread::sleep(Duration::from_millis(1));
                }
                fs::write(self.dir.join("saved"), &gpu.backend)?;
                // Skip Drop and all normal drains with the temporary file open.
                std::process::exit(86);
            }
            fs::write(self.dir.join("saved"), &gpu.backend)?;
            return Ok(true);
        }
        if self.frame == end {
            if let World::Mine(m) = &mut self.world {
                m.flush(&self.dir)?;
            }
            if self.mode == Mode::Time {
                let times = self
                    .intervals
                    .iter()
                    .map(u128::to_string)
                    .collect::<Vec<_>>()
                    .join("\n");
                fs::write(self.dir.join("intervals.us"), times)?;
            }
            fs::write(self.dir.join("done"), &gpu.backend)?;
            return Ok(true);
        }
        Ok(false)
    }
}

impl ApplicationHandler for Host {
    fn new_events(&mut self, el: &ActiveEventLoop, cause: StartCause) {
        if matches!(cause, StartCause::ResumeTimeReached { .. }) {
            el.set_control_flow(ControlFlow::Wait);
            if let Some(gpu) = &self.gpu {
                gpu.window.request_redraw();
            }
        }
    }

    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.gpu.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_visible(!self.offscreen)
            .with_title(if self.player.is_some() {
                "Rivenfjord  /  Free dig  •  Drag to aim  •  Click to mine  •  WASD to move  •  R to reload"
            } else if matches!(self.world, World::Mine(_)) {
                "Rivenfjord  /  Deep Shift  •  W and S to travel  •  Space to cut  •  R to reload"
            } else {
                "Rivenfjord  /  Haulage 04  •  Space or tap to edit  •  R to reload"
            })
            .with_inner_size(LogicalSize::new(1088., 612.));
        let result = el
            .create_window(attrs)
            .map_err(Into::into)
            .and_then(|window| {
                pollster::block_on(Renderer::new(
                    Arc::new(window),
                    &self.world,
                    matches!(self.mode, Mode::Record | Mode::Resume),
                ))
            });
        match result {
            Ok(mut gpu) => {
                if self.player.is_some() {
                    gpu.enable_sight();
                }
                if self.offscreen {
                    gpu.backend.push_str("-offscreen");
                }
                if let World::Mine(m) = &mut self.world {
                    m.changed = m.resident;
                    if let Err(e) = gpu.sync_chunks(m) {
                        self.fail(el, e);
                        return;
                    }
                }
                gpu.window.request_redraw();
                self.gpu = Some(gpu);
            }
            Err(e) => self.fail(el, e),
        }
    }

    fn suspended(&mut self, _: &ActiveEventLoop) {
        if let Err(e) = self.flush() {
            eprintln!("Could not save before suspension: {e}");
        }
        self.gpu = None;
        self.last = None;
        self.warmup = None;
        self.next_frame = None;
    }

    fn window_event(&mut self, el: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(gpu) = &mut self.gpu else { return };
        if gpu.window.id() != id {
            return;
        }
        if let World::Mine(m) = &mut self.world {
            if self.mode == Mode::Play && self.player.is_some() {
                if let Some(player) = &mut self.player {
                    match player.input(&event, gpu.window.inner_size(), m, &self.dir) {
                        Ok(true) => return,
                        Ok(false) => (),
                        Err(e) => {
                            self.fail(el, e.into());
                            return;
                        }
                    }
                }
            } else if self.mode == Mode::Play {
                let travel = match &event {
                    WindowEvent::KeyboardInput { event: k, .. }
                        if k.state == ElementState::Pressed =>
                    {
                        match k.physical_key {
                            PhysicalKey::Code(KeyCode::KeyW | KeyCode::ArrowUp) => 4,
                            PhysicalKey::Code(KeyCode::KeyS | KeyCode::ArrowDown) => -4,
                            _ => 0,
                        }
                    }
                    WindowEvent::Touch(t) if t.phase == TouchPhase::Started => {
                        let u = t.location.x / f64::from(gpu.window.inner_size().width);
                        if u < 0.25 {
                            -16
                        } else if u > 0.75 {
                            16
                        } else {
                            0
                        }
                    }
                    _ => 0,
                };
                if travel != 0 {
                    if let Err(e) = m.travel(travel) {
                        self.fail(el, e.into());
                    }
                    return;
                }
            }
        }
        let reload = match event {
            WindowEvent::CloseRequested => return self.close(el),
            WindowEvent::Resized(_) => return gpu.resize(),
            WindowEvent::RedrawRequested => {
                let start = Instant::now();
                match self.tick() {
                    Ok(true) => el.exit(),
                    Ok(false) => {
                        if matches!(self.mode, Mode::Time | Mode::Play) {
                            // A queued presentation can return long before scanout.
                            // Pace normal draws and drop missed deadlines instead of bursting.
                            let period = Duration::from_secs_f64(
                                1. / if self.roof_replay
                                    || self.flood_replay
                                    || self.jam_replay
                                    || self.drift_replay
                                {
                                    30.
                                } else {
                                    60.
                                },
                            );
                            let mut next = self.next_frame.unwrap_or(start) + period;
                            if next <= start {
                                next = start + period;
                            }
                            self.next_frame = Some(next);
                            el.set_control_flow(ControlFlow::WaitUntil(next));
                        } else if let Some(gpu) = &self.gpu {
                            gpu.window.request_redraw();
                        }
                    }
                    Err(e) => self.fail(el, e),
                }
                return;
            }
            WindowEvent::KeyboardInput { event: k, .. }
                if k.state == ElementState::Pressed && !k.repeat =>
            {
                match k.physical_key {
                    PhysicalKey::Code(KeyCode::Space) => false,
                    PhysicalKey::Code(KeyCode::KeyR) => true,
                    PhysicalKey::Code(KeyCode::Escape) => return self.close(el),
                    _ => return,
                }
            }
            WindowEvent::Touch(t) if t.phase == TouchPhase::Started => false,
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => false,
            _ => return,
        };
        if self.mode == Mode::Play {
            if !reload && matches!(&self.world,World::Wall(w) if w.step==4) && self.cart < 1.35 {
                return;
            }
            if let Err(e) = self.action(reload) {
                self.fail(el, e);
            }
        }
    }
}

pub fn run(el: EventLoop<()>, root: &Path, mode: &str) -> Result<()> {
    let mut host = Host::new(root, mode)?;
    el.run_app(&mut host)?;
    host.flush()?;
    if let Some(e) = host.error {
        return Err(e.into());
    }
    Ok(())
}

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: winit::platform::android::activity::AndroidApp) {
    use winit::platform::android::EventLoopBuilderExtAndroid;
    let Some(root) = app.internal_data_path() else {
        return;
    };
    let mode = fs::read_to_string(root.join("mode")).unwrap_or_else(|_| "play".into());
    let result = EventLoop::builder()
        .with_android_app(app)
        .build()
        .map_err(Into::into)
        .and_then(|el| run(el, &root, mode.trim()));
    if let Err(e) = result {
        let _ = fs::write(root.join("failure"), e.to_string());
    }
}
