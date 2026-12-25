mod gpu;
mod scene;
mod wall;

use gpu::Renderer;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};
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

struct Host {
    gpu: Option<Renderer>,
    frame: u32,
    wall: Wall,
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

impl Host {
    fn new(root: &Path, mode: &str) -> Result<Self> {
        let (mode, folder) = match mode {
            "play" => (Mode::Play, "play"),
            "record" => (Mode::Record, "record"),
            "resume" => (Mode::Resume, "record"),
            "time" => (Mode::Time, "time"),
            _ => return Err("expected play, record, resume or time".into()),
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
        if mode != Mode::Resume && !path.try_exists()? {
            Wall::fresh()?.save(&path)?;
        }
        let wall = Wall::load(&path)?;
        if mode == Mode::Resume && wall.step != 5 {
            return Err("wrong checkpoint".into());
        }
        let frame = if mode == Mode::Resume { 180 } else { 0 };
        let cart = if wall.step == 5 { 1.7 } else { -2.44 };
        Ok(Self {
            gpu: None,
            wall,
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

    fn fail(&mut self, el: &ActiveEventLoop, e: Box<dyn std::error::Error>) {
        eprintln!("Host failed: {e}");
        self.error = Some(e.to_string());
        el.exit();
    }

    fn action(&mut self, reload: bool) -> Result<()> {
        let path = self.dir.join("wall.rv");
        if reload {
            self.wall = Wall::load(&path)?;
            self.dirty = true;
        } else if self.wall.step == 5 {
            self.wall = Wall::fresh()?;
            self.cart = -2.44;
            self.dirty = true;
        } else {
            self.dirty |= self.wall.advance()?;
        }
        if !reload {
            self.wall.save(&path)?;
        }
        Ok(())
    }

    fn tick(&mut self) -> Result<bool> {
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
            gpu.draw(target, scene::view(0., self.cart, 0), None)?;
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
        if self.mode != Mode::Play && STEPS.contains(&i) {
            if (1..180).contains(&i) {
                self.action(false)?;
            }
            if i == 180 && self.mode == Mode::Time {
                self.action(true)?;
            }
            if record {
                fs::write(self.dir.join(format!("{i}.cells")), self.wall.cells())?;
                fs::write(self.dir.join(format!("{i}.tri")), self.wall.triangles())?;
                fs::write(
                    self.dir.join(format!("{i}.clear")),
                    if self.wall.clear() { "open" } else { "blocked" },
                )?;
            }
        }
        let gpu = self.gpu.as_mut().ok_or("missing renderer")?;
        if self.dirty {
            gpu.replace_wall(&self.wall);
            self.dirty = false;
        }
        let t = if self.mode == Mode::Play {
            if self.wall.clear() {
                self.cart = (self.cart + delta.unwrap_or_default().as_secs_f32() * 1.55).min(1.7);
            }
            if self.wall.step >= 3 {
                330.
            } else {
                120.
            }
        } else {
            let t = i as f32 * 3.;
            if self.wall.clear() {
                let u = ((t - 292.) / 155.).clamp(0., 1.);
                self.cart = -2.44 + 4.14 * u * u * (3. - 2. * u);
            }
            t
        };
        let shot = record.then(|| self.dir.join(format!("{i:04}.jpg")));
        gpu.draw(
            target,
            scene::view(t, self.cart, self.wall.step),
            shot.as_deref(),
        )?;
        if self.mode == Mode::Play {
            return Ok(false);
        }
        self.frame += 1;
        if self.mode == Mode::Record && self.frame == 180 {
            fs::write(self.dir.join("saved"), &gpu.backend)?;
            return Ok(true);
        }
        if self.frame == 200 {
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
            .with_title("Rivenfjord  /  Haulage 04  •  Space or tap to edit  •  R to reload")
            .with_inner_size(LogicalSize::new(1088., 612.));
        let result = el
            .create_window(attrs)
            .map_err(Into::into)
            .and_then(|window| {
                pollster::block_on(Renderer::new(
                    Arc::new(window),
                    &self.wall,
                    matches!(self.mode, Mode::Record | Mode::Resume),
                ))
            });
        match result {
            Ok(mut gpu) => {
                if self.offscreen {
                    gpu.backend.push_str("-offscreen");
                }
                gpu.window.request_redraw();
                self.gpu = Some(gpu);
            }
            Err(e) => self.fail(el, e),
        }
    }

    fn suspended(&mut self, _: &ActiveEventLoop) {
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
        let reload = match event {
            WindowEvent::CloseRequested => return el.exit(),
            WindowEvent::Resized(_) => return gpu.resize(),
            WindowEvent::RedrawRequested => {
                let start = Instant::now();
                match self.tick() {
                    Ok(true) => el.exit(),
                    Ok(false) => {
                        if matches!(self.mode, Mode::Time | Mode::Play) {
                            // A queued presentation can return long before scanout.
                            // Pace normal draws and drop missed deadlines instead of bursting.
                            let period = Duration::from_secs_f64(1. / 60.);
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
                    PhysicalKey::Code(KeyCode::Escape) => return el.exit(),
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
            if !reload && self.wall.step == 4 && self.cart < 1.35 {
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
