use anyhow::{Result, ensure};
use std::sync::Arc;
use wgpu::util::{DeviceExt, TextureDataOrder};
use wgpu::*;
use winit::window::Window;

pub struct Gpu {
    pub device: Device,
    pub queue: Queue,
    pipeline: RenderPipeline,
    uniform: Buffer,
    bind: BindGroup,
    screen: Option<(Surface<'static>, SurfaceConfiguration)>,
}
pub type Frame = [[f32; 4]; 8];

fn atlas(device: &Device, queue: &Queue) -> Result<TextureView> {
    let mut reader = png::Decoder::new(&include_bytes!("../assets/ui.png")[..]).read_info()?;
    let mut data = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut data)?;
    ensure!(info.color_type == png::ColorType::Rgba);
    Ok(texture(
        device,
        queue,
        info.width,
        info.height,
        TextureFormat::Rgba8Unorm,
        &data,
    ))
}
fn texture(
    device: &Device,
    queue: &Queue,
    w: u32,
    h: u32,
    format: TextureFormat,
    data: &[u8],
) -> TextureView {
    device
        .create_texture_with_data(
            queue,
            &TextureDescriptor {
                label: None,
                size: Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format,
                usage: TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            TextureDataOrder::LayerMajor,
            data,
        )
        .create_view(&Default::default())
}
impl Gpu {
    pub async fn new(win: Option<Arc<Window>>) -> Result<Self> {
        let instance = Instance::new(&InstanceDescriptor {
            backends: Backends::VULKAN | Backends::DX12,
            ..Default::default()
        });
        let surface = win
            .as_ref()
            .map(|w| instance.create_surface(w.clone()))
            .transpose()?;
        let adapter = instance
            .request_adapter(&RequestAdapterOptions {
                compatible_surface: surface.as_ref(),
                power_preference: PowerPreference::HighPerformance,
                force_fallback_adapter: false,
            })
            .await?;
        let info = adapter.get_info();
        eprintln!("{} {:?} {:?}", info.name, info.backend, info.device_type);
        ensure!(
            info.device_type != DeviceType::Cpu,
            "O sistema não disponibilizou uma GPU"
        );
        let (device, queue) = adapter.request_device(&DeviceDescriptor::default()).await?;
        let mut format = TextureFormat::Rgba8Unorm;
        let screen = if let (Some(s), Some(w)) = (surface, win) {
            let size = w.inner_size();
            let mut cfg = s
                .get_default_config(&adapter, size.width.max(1), size.height.max(1))
                .unwrap();
            format = s
                .get_capabilities(&adapter)
                .formats
                .into_iter()
                .find(|f| matches!(f, TextureFormat::Bgra8Unorm | TextureFormat::Rgba8Unorm))
                .ok_or_else(|| anyhow::anyhow!("Formato de tela incompatível"))?;
            cfg.format = format;
            cfg.present_mode = PresentMode::Fifo;
            cfg.desired_maximum_frame_latency = 2;
            s.configure(&device, &cfg);
            Some((s, cfg))
        } else {
            None
        };
        let src = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("Constelação"),
            source: ShaderSource::Wgsl(crate::shader::WGSL.into()),
        });
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: None,
            layout: None,
            vertex: VertexState {
                module: &src,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(FragmentState {
                module: &src,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(format.into())],
            }),
            multiview: None,
            cache: None,
        });
        let uniform = device.create_buffer(&BufferDescriptor {
            label: None,
            size: std::mem::size_of::<Frame>() as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let ui = atlas(&device, &queue)?;
        let mut state = 673491u32;
        let bytes: Vec<u8> = (0..65536)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                (state >> 24) as u8
            })
            .collect();
        let noise = texture(&device, &queue, 256, 256, TextureFormat::R8Unorm, &bytes);
        let sampler = |mode| {
            device.create_sampler(&SamplerDescriptor {
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                address_mode_u: mode,
                address_mode_v: mode,
                ..Default::default()
            })
        };
        let s = sampler(AddressMode::ClampToEdge);
        let wrap = sampler(AddressMode::Repeat);
        let entries = [
            uniform.as_entire_binding(),
            BindingResource::TextureView(&ui),
            BindingResource::Sampler(&s),
            BindingResource::TextureView(&noise),
            BindingResource::Sampler(&wrap),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, resource)| BindGroupEntry {
            binding: i as u32,
            resource,
        })
        .collect::<Vec<_>>();
        let bind = device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &entries,
        });
        Ok(Self {
            device,
            queue,
            pipeline,
            uniform,
            bind,
            screen,
        })
    }
    pub(crate) fn encode(&self, view: &TextureView, data: &Frame) -> CommandEncoder {
        self.queue
            .write_buffer(&self.uniform, 0, bytemuck::bytes_of(data));
        let mut enc = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[Some(RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(Color::BLACK),
                        store: StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind, &[]);
            pass.draw(0..3, 0..1);
        }
        enc
    }
    pub fn resize(&mut self, w: u32, h: u32) {
        if let Some((s, c)) = &mut self.screen {
            c.width = w.max(1);
            c.height = h.max(1);
            s.configure(&self.device, c);
        }
    }
    pub fn show(&self, mut data: Frame) -> Result<()> {
        let (s, c) = self.screen.as_ref().unwrap();
        data[0][0] = c.width as f32;
        data[0][1] = c.height as f32;
        let out = match s.get_current_texture() {
            Ok(out) => out,
            Err(SurfaceError::Lost | SurfaceError::Outdated) => {
                s.configure(&self.device, c);
                return Ok(());
            }
            Err(SurfaceError::Timeout) => return Ok(()),
            Err(e) => return Err(e.into()),
        };
        let view = out.texture.create_view(&Default::default());
        self.queue.submit([self.encode(&view, &data).finish()]);
        out.present();
        Ok(())
    }
}
