//! One GPU draw per visible world. Its viewport belongs to egui, not to a fixed canvas.
use eframe::{
    egui::{self, Painter, Rect},
    egui_wgpu::{self, CallbackResources, RenderState},
};
use wgpu::{
    util::{DeviceExt, TextureDataOrder},
    *,
};

pub struct Sky {
    pipeline: RenderPipeline,
    slots: Vec<(Buffer, BindGroup)>,
    device: Device,
    noise: TextureView,
    wrap: Sampler,
    queue: Queue,
    next: usize,
    pub time: f32,
}
struct Draw(RenderPipeline, BindGroup);
impl egui_wgpu::CallbackTrait for Draw {
    fn paint(
        &self,
        _: egui::PaintCallbackInfo,
        pass: &mut RenderPass<'static>,
        _: &CallbackResources,
    ) {
        pass.set_pipeline(&self.0);
        pass.set_bind_group(0, &self.1, &[]);
        pass.draw(0..3, 0..1);
    }
}
impl Sky {
    pub fn new(rs: &RenderState) -> Self {
        let d = &rs.device;
        let module = d.create_shader_module(ShaderModuleDescriptor {
            label: Some("Mundos do Telei"),
            source: ShaderSource::Wgsl(crate::shader::WGSL.into()),
        });
        let pipeline = d.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("Constelação"),
            layout: None,
            vertex: VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(ColorTargetState {
                    format: rs.target_format,
                    blend: Some(BlendState::ALPHA_BLENDING),
                    write_mask: ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        });
        let mut n = 673491u32;
        let noise: Vec<u8> = (0..65536)
            .map(|_| {
                n ^= n << 13;
                n ^= n >> 17;
                n ^= n << 5;
                n as u8
            })
            .collect();
        let view = d
            .create_texture_with_data(
                &rs.queue,
                &TextureDescriptor {
                    size: Extent3d {
                        width: 256,
                        height: 256,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: TextureDimension::D2,
                    format: TextureFormat::R8Unorm,
                    usage: TextureUsages::TEXTURE_BINDING,
                    label: None,
                    view_formats: &[],
                },
                TextureDataOrder::LayerMajor,
                &noise,
            )
            .create_view(&Default::default());
        let sampler = d.create_sampler(&SamplerDescriptor {
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            address_mode_u: AddressMode::Repeat,
            address_mode_v: AddressMode::Repeat,
            ..Default::default()
        });
        Self {
            pipeline,
            slots: Vec::new(),
            device: d.clone(),
            noise: view,
            wrap: sampler,
            queue: rs.queue.clone(),
            next: 0,
            time: 0.,
        }
    }
    fn ensure_slot(&mut self) {
        if self.next == self.slots.len() {
            let d = &self.device;
            let buffer = d.create_buffer(&BufferDescriptor {
                size: 64,
                label: None,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let group = d.create_bind_group(&BindGroupDescriptor {
                label: None,
                layout: &self.pipeline.get_bind_group_layout(0),
                entries: &[
                    BindGroupEntry {
                        binding: 0,
                        resource: buffer.as_entire_binding(),
                    },
                    BindGroupEntry {
                        binding: 1,
                        resource: BindingResource::TextureView(&self.noise),
                    },
                    BindGroupEntry {
                        binding: 2,
                        resource: BindingResource::Sampler(&self.wrap),
                    },
                ],
            });
            self.slots.push((buffer, group));
        }
    }
    pub fn frame(&mut self, time: f32) {
        self.time = time;
        self.next = 0;
    }
    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &mut self,
        p: &Painter,
        r: Rect,
        i: usize,
        radius: f32,
        hover: f32,
        voice: [f32; 4],
        lens: [f32; 4],
    ) {
        if !p.clip_rect().intersects(r) || !r.is_positive() {
            return;
        }
        self.ensure_slot();
        let (buf, group) = &self.slots[self.next];
        self.next += 1;
        let scale = p.ctx().pixels_per_point();
        let rect = [r.width() * scale, r.height() * scale, self.time, i as f32];
        let bounds = [
            (r.left() * scale).round(),
            (r.top() * scale).round(),
            radius * scale,
            hover,
        ];
        self.queue
            .write_buffer(buf, 0, bytemuck::bytes_of(&[rect, bounds, voice, lens]));
        // A clipped scroll area must not stretch its contents when the viewport is clamped.
        let clipped = r.intersect(p.ctx().viewport_rect());
        if clipped.is_positive() {
            p.add(egui_wgpu::Callback::new_paint_callback(
                clipped,
                Draw(self.pipeline.clone(), group.clone()),
            ));
        }
    }
    pub fn panorama(&mut self, p: &Painter, r: Rect, i: usize, radius: f32, flip: bool) {
        self.paint(
            p,
            r,
            i,
            radius,
            0.,
            [0.; 4],
            [0., 1., flip as u8 as f32, 0.],
        );
    }
}
#[derive(Clone, Copy)]
pub enum Scene {
    BlackHole,
    Planet,
    Dust,
}
impl Sky {
    pub fn scene(
        &mut self,
        p: &Painter,
        rect: Rect,
        i: usize,
        rad: f32,
        style: Scene,
        center: [f32; 2],
        radius: f32,
    ) {
        let code = match style {
            Scene::BlackHole => -1.,
            Scene::Planet => -2.,
            Scene::Dust => -3.,
        };
        self.paint(
            p,
            rect,
            i,
            rad,
            0.,
            [0.; 4],
            [center[0], center[1], radius, code],
        );
    }
}
