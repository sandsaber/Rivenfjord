use crate::{
    scene::{self, Vertex, View},
    stream::Gallery,
    wall::Wall,
    World,
};
use std::{collections::BTreeMap, io, path::Path, sync::Arc};
use wgpu::{util::DeviceExt, *};
use winit::window::Window;

const SIZE: Extent3d = Extent3d {
    width: 1280,
    height: 720,
    depth_or_array_layers: 1,
};
const FORMAT: TextureFormat = TextureFormat::Rgba8Unorm;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

struct ReadbackMapping<'a>(&'a Buffer);

impl Drop for ReadbackMapping<'_> {
    fn drop(&mut self) {
        self.0.unmap();
    }
}

fn water_cells(resident: u16) -> std::ops::Range<u32> {
    if resident == 0 {
        return 0..0;
    }
    let first = resident.trailing_zeros() / 2;
    let end = 8 - resident.leading_zeros() / 2;
    first * 512..end * 512
}

#[test]
fn water_covers_only_the_resident_bands() {
    assert_eq!(water_cells(0), 0..0);
    assert_eq!(water_cells(0b1100), 512..1024);
    assert_eq!(water_cells(u16::MAX), 0..4096);
}

pub struct Renderer {
    pub window: Arc<Window>,
    pub backend: String,
    surface: Surface<'static>,
    config: SurfaceConfiguration,
    device: Device,
    gpu_errors: std::sync::mpsc::Receiver<Error>,
    queue: Queue,
    uniforms: Buffer,
    scene: RenderPipeline,
    display: RenderPipeline,
    camera: BindGroup,
    image: BindGroup,
    frame: Texture,
    color: TextureView,
    depth: TextureView,
    readback: Option<Buffer>,
    buffers: BTreeMap<usize, Buffer>,
    staged: BTreeMap<usize, (i64, Buffer)>,
    pub reused: usize,
    sight: Option<Buffer>,
    spans: Option<Buffer>,
    timber: Option<Buffer>,
    water: Option<Water>,
}

struct Water {
    pipeline: RenderPipeline,
    group: BindGroup,
    levels: Buffer,
    tick: Option<u32>,
    cells: std::ops::Range<u32>,
}

#[derive(Clone, Copy, PartialEq)]
enum Pass {
    Scene,
    Water,
    Display,
}

fn pipeline(device: &Device, code: &str, format: TextureFormat, pass: Pass) -> RenderPipeline {
    let module = device.create_shader_module(ShaderModuleDescriptor {
        label: None,
        source: ShaderSource::Wgsl(code.into()),
    });
    let layout = [VertexBufferLayout {
        array_stride: size_of::<Vertex>() as u64,
        step_mode: VertexStepMode::Vertex,
        attributes: &vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3,3=>Float32],
    }];
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: None,
        layout: None,
        vertex: VertexState {
            module: &module,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: if pass == Pass::Scene { &layout } else { &[] },
        },
        primitive: Default::default(),
        depth_stencil: (pass != Pass::Display).then_some(DepthStencilState {
            format: TextureFormat::Depth32Float,
            depth_write_enabled: Some(pass == Pass::Scene),
            depth_compare: Some(CompareFunction::Less),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        fragment: Some(FragmentState {
            module: &module,
            entry_point: Some(if format.is_srgb() { "srgb" } else { "fs" }),
            compilation_options: Default::default(),
            targets: &[Some(ColorTargetState {
                format,
                blend: (pass == Pass::Water).then_some(BlendState::ALPHA_BLENDING),
                write_mask: ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn upload(device: &Device, vertices: &[Vertex]) -> Buffer {
    device.create_buffer_init(&util::BufferInitDescriptor {
        label: None,
        contents: bytemuck::cast_slice(vertices),
        usage: BufferUsages::VERTEX,
    })
}

impl Renderer {
    pub async fn new(window: Arc<Window>, world: &World, record: bool) -> Result<Self> {
        let instance = Instance::default();
        let surface = instance.create_surface(window.clone())?;
        let adapter = instance
            .request_adapter(&RequestAdapterOptions {
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await?;
        let backend = format!("{:?}", adapter.get_info().backend);
        let (device, queue) = adapter
            .request_device(&DeviceDescriptor {
                required_limits: Limits::downlevel_defaults().using_resolution(adapter.limits()),
                ..Default::default()
            })
            .await?;
        let (errors, gpu_errors) = std::sync::mpsc::sync_channel(1);
        device.on_uncaptured_error(Arc::new(move |error| {
            let _ = errors.try_send(error);
        }));
        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("no display configuration")?;
        // The first advertised Vulkan mode may allow unpaced submission.
        config.present_mode = PresentMode::Fifo;
        surface.configure(&device, &config);
        let texture = |format, usage| {
            device.create_texture(&TextureDescriptor {
                label: None,
                size: SIZE,
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            })
        };
        let frame = texture(
            FORMAT,
            TextureUsages::RENDER_ATTACHMENT
                | TextureUsages::TEXTURE_BINDING
                | TextureUsages::COPY_SRC,
        );
        let color = frame.create_view(&Default::default());
        let depth = texture(
            TextureFormat::Depth32Float,
            TextureUsages::RENDER_ATTACHMENT,
        )
        .create_view(&Default::default());
        let uniforms = device.create_buffer(&BufferDescriptor {
            label: None,
            size: size_of::<View>() as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let shader = match world {
            World::Wall(_) => include_str!("gallery.wgsl"),
            World::Mine(_) => include_str!("deep.wgsl"),
        };
        let scene = pipeline(&device, shader, FORMAT, Pass::Scene);
        let display = pipeline(
            &device,
            include_str!("present.wgsl"),
            config.format,
            Pass::Display,
        );
        let camera = device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &scene.get_bind_group_layout(0),
            entries: &[BindGroupEntry {
                binding: 0,
                resource: uniforms.as_entire_binding(),
            }],
        });
        let sampler = device.create_sampler(&SamplerDescriptor {
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..Default::default()
        });
        let image = device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &display.get_bind_group_layout(0),
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: BindingResource::TextureView(&color),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::Sampler(&sampler),
                },
            ],
        });
        let mut buffers = BTreeMap::new();
        if let World::Wall(w) = world {
            buffers.insert(0, upload(&device, &scene::gallery()));
            buffers.insert(1, upload(&device, &scene::masonry(w)));
        }
        let timber = match world {
            World::Mine(m) if m.rack().is_some() => Some(upload(&device, &scene::timber())),
            World::Mine(m) if m.drift().is_some() => Some(upload(&device, &scene::fragments())),
            _ => None,
        };
        let readback = record.then(|| {
            device.create_buffer(&BufferDescriptor {
                label: None,
                size: u64::from(SIZE.width * SIZE.height * 4),
                usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        Ok(Self {
            window,
            backend,
            surface,
            config,
            device,
            gpu_errors,
            queue,
            uniforms,
            scene,
            display,
            camera,
            image,
            frame,
            color,
            depth,
            readback,
            buffers,
            sight: None,
            spans: None,
            timber,
            water: None,
            staged: BTreeMap::new(),
            reused: 0,
        })
    }

    pub fn replace_wall(&mut self, world: &Wall) {
        self.buffers
            .insert(1, upload(&self.device, &scene::masonry(world)));
    }

    pub fn enable_sight(&mut self) {
        let water = pipeline(
            &self.device,
            include_str!("water.wgsl"),
            FORMAT,
            Pass::Water,
        );
        let levels = self.device.create_buffer(&BufferDescriptor {
            label: Some("mine water"),
            size: 32 * 128 * 16,
            usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = self.device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &water.get_bind_group_layout(0),
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: self.uniforms.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: levels.as_entire_binding(),
                },
            ],
        });
        self.water = Some(Water {
            pipeline: water,
            group,
            levels,
            tick: None,
            cells: 0..0,
        });
        self.spans = Some(upload(&self.device, &scene::spans()));
        self.sight = Some(upload(&self.device, &scene::sight()));
    }

    pub fn clear_chunks(&mut self) {
        self.buffers.clear();
        self.invalidate_world();
    }

    pub fn invalidate_world(&mut self) {
        self.staged.clear();
        if let Some(w) = &mut self.water {
            w.tick = None;
        }
        self.reused = 0;
    }

    pub fn staged_bytes(&self) -> u64 {
        self.staged.values().map(|(_, b)| b.size()).sum()
    }

    pub fn page_bytes(&self) -> u64 {
        self.buffers.values().map(Buffer::size).sum()
    }

    pub fn sync_chunks(&mut self, m: &mut Gallery) -> Result<()> {
        if let Some(w) = &mut self.water {
            // Both X chunks of each contiguous 16-row band travel together.
            w.cells = water_cells(m.resident);
            if w.tick != Some(m.tick()) {
                self.queue
                    .write_buffer(&w.levels, 0, bytemuck::cast_slice(m.surface()));
                w.tick = Some(m.tick());
            }
        }
        self.buffers.retain(|id, _| m.resident & (1 << id) != 0);
        for (&id, chunk) in &m.chunks {
            if m.changed & (1 << id) != 0 || !self.buffers.contains_key(&id) {
                let buffer = match self.staged.remove(&id) {
                    Some((ticket, buffer)) if ticket == chunk.ticket => {
                        self.reused += 1;
                        buffer
                    }
                    _ => upload(&self.device, &scene::chunk(id, chunk)),
                };
                self.buffers.insert(id, buffer);
            }
        }
        self.staged.retain(|id, (ticket, _)| {
            m.ahead
                .ready
                .get(id)
                .is_some_and(|chunk| chunk.ticket == *ticket)
        });
        // Only spend a spare upload on frames with no mandatory replacements.
        if m.changed == 0 {
            if let Some((&id, chunk)) = m
                .ahead
                .ready
                .iter()
                .find(|(id, _)| !self.staged.contains_key(id))
            {
                let buffer = upload(&self.device, &scene::chunk(id, chunk));
                self.staged.insert(id, (chunk.ticket, buffer));
            }
        }
        m.changed = 0;
        if self.buffers.keys().ne(m.chunks.keys()) {
            return Err("GPU page set diverged from collision".into());
        }
        Ok(())
    }

    pub fn resize(&mut self) {
        let size = self.window.inner_size();
        if size.width > 0 && size.height > 0 {
            self.config.width = size.width;
            self.config.height = size.height;
            self.surface.configure(&self.device, &self.config);
        }
    }

    pub fn draw(
        &self,
        target: Option<SurfaceTexture>,
        view: View,
        save: Option<&Path>,
    ) -> Result<()> {
        self.queue
            .write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&view));
        let mut encoder = self.device.create_command_encoder(&Default::default());
        fn attachment(texture: &TextureView) -> Option<RenderPassColorAttachment<'_>> {
            Some(RenderPassColorAttachment {
                view: texture,
                depth_slice: None,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Clear(Color {
                        r: 0.035,
                        g: 0.053,
                        b: 0.095,
                        a: 1.,
                    }),
                    store: StoreOp::Store,
                },
            })
        }
        {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[attachment(&self.color)],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: &self.depth,
                    depth_ops: Some(Operations {
                        load: LoadOp::Clear(1.),
                        store: StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_pipeline(&self.scene);
            pass.set_bind_group(0, &self.camera, &[]);
            for b in self.buffers.values() {
                pass.set_vertex_buffer(0, b.slice(..));
                pass.draw(0..(b.size() / size_of::<Vertex>() as u64) as u32, 0..1);
            }
            if let Some(spans) = &self.spans {
                pass.set_vertex_buffer(0, spans.slice(..));
                pass.draw(0..(spans.size() / size_of::<Vertex>() as u64) as u32, 0..1);
            }
            if let Some(buffer) = &self.timber {
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..(buffer.size() / size_of::<Vertex>() as u64) as u32, 0..1);
            }
            if let Some(sight) = &self.sight {
                pass.set_vertex_buffer(0, sight.slice(..));
                pass.draw(0..6, 0..1);
            }
            if let Some(w) = self.water.as_ref().filter(|w| !w.cells.is_empty()) {
                pass.set_pipeline(&w.pipeline);
                pass.set_bind_group(0, &w.group, &[]);
                pass.draw(0..6, w.cells.clone());
            }
        }
        if let Some(target) = &target {
            let screen = target.texture.create_view(&Default::default());
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[attachment(&screen)],
                ..Default::default()
            });
            let (w, h) = (self.config.width as f32, self.config.height as f32);
            let scale = (w / 1280.).min(h / 720.);
            pass.set_viewport(
                (w - 1280. * scale) * 0.5,
                (h - 720. * scale) * 0.5,
                1280. * scale,
                720. * scale,
                0.,
                1.,
            );
            pass.set_pipeline(&self.display);
            pass.set_bind_group(0, &self.image, &[]);
            pass.draw(0..3, 0..1);
        }
        if let (Some(buffer), Some(_)) = (&self.readback, save) {
            encoder.copy_texture_to_buffer(
                self.frame.as_image_copy(),
                TexelCopyBufferInfo {
                    buffer,
                    layout: TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(4 * SIZE.width),
                        rows_per_image: None,
                    },
                },
                SIZE,
            );
        }
        self.queue.submit([encoder.finish()]);
        if let Ok(error) = self.gpu_errors.try_recv() {
            return Err(error.into());
        }
        if let Some(target) = target {
            self.window.pre_present_notify();
            target.present();
        }
        if let (Some(buffer), Some(path)) = (&self.readback, save) {
            let slice = buffer.slice(..);
            let (tx, rx) = std::sync::mpsc::channel();
            slice.map_async(MapMode::Read, move |r| {
                let _ = tx.send(r);
            });
            let _mapping = ReadbackMapping(buffer);
            self.device.poll(PollType::Wait {
                submission_index: None,
                timeout: Some(std::time::Duration::from_secs(10)),
            })?;
            rx.recv()??;
            let mut file = io::BufWriter::new(std::fs::File::create(path)?);
            jpeg_encoder::Encoder::new(&mut file, 91).encode(
                &slice.get_mapped_range(),
                SIZE.width as u16,
                SIZE.height as u16,
                jpeg_encoder::ColorType::Rgba,
            )?;
            io::Write::flush(&mut file)?;
        }
        Ok(())
    }

    pub fn acquire(&mut self) -> Result<Option<SurfaceTexture>> {
        match self.surface.get_current_texture() {
            CurrentSurfaceTexture::Success(frame) | CurrentSurfaceTexture::Suboptimal(frame) => {
                Ok(Some(frame))
            }
            CurrentSurfaceTexture::Lost | CurrentSurfaceTexture::Outdated => {
                self.resize();
                Ok(None)
            }
            CurrentSurfaceTexture::Timeout | CurrentSurfaceTexture::Occluded => Ok(None),
            CurrentSurfaceTexture::Validation => Err("invalid display surface".into()),
        }
    }
}
