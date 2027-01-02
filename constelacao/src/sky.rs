//! One GPU draw per visible world. Its viewport belongs to egui, not to a fixed canvas.
use crate::worlds::Worlds;
use eframe::{
    egui::{self, Painter, Rect},
    egui_wgpu::{self, CallbackResources, RenderState},
};
use wgpu::*;

pub struct Sky {
    pipeline: RenderPipeline,
    layout: BindGroupLayout,
    slots: Vec<(Buffer, BindGroup)>,
    device: Device,
    queue: Queue,
    next: usize,
    pub worlds: Worlds,
    pub time: f32,
}
struct Draw(RenderPipeline, BindGroup, BindGroup);
impl egui_wgpu::CallbackTrait for Draw {
    fn paint(
        &self,
        _: egui::PaintCallbackInfo,
        pass: &mut RenderPass<'static>,
        _: &CallbackResources,
    ) {
        pass.set_pipeline(&self.0);
        pass.set_bind_group(0, &self.1, &[]);
        pass.set_bind_group(1, &self.2, &[]);
        pass.draw(0..3, 0..1);
    }
}

/// What every scenery shader shares: its numbers, and the two plates of a world.
pub fn scenery(
    rs: &RenderState,
    label: &str,
    code: &str,
    worlds: &Worlds,
) -> (RenderPipeline, BindGroupLayout) {
    let d = &rs.device;
    let module = d.create_shader_module(ShaderModuleDescriptor {
        label: Some(label),
        source: ShaderSource::Wgsl(code.into()),
    });
    let numbers = d.create_bind_group_layout(&BindGroupLayoutDescriptor {
        label: Some(label),
        entries: &[BindGroupLayoutEntry {
            binding: 0,
            visibility: ShaderStages::FRAGMENT,
            ty: BindingType::Buffer {
                ty: BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    });
    let layout = d.create_pipeline_layout(&PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &[&numbers, worlds.layout()],
        push_constant_ranges: &[],
    });
    let pipeline = d.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(&layout),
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
    (pipeline, numbers)
}

impl Sky {
    pub fn new(rs: &RenderState) -> Self {
        let worlds = Worlds::new(rs);
        let (pipeline, layout) =
            scenery(rs, "Mundos do Telei", include_str!("worlds.wgsl"), &worlds);
        Self {
            pipeline,
            layout,
            slots: Vec::new(),
            device: rs.device.clone(),
            queue: rs.queue.clone(),
            next: 0,
            worlds,
            time: 0.,
        }
    }
    fn ensure_slot(&mut self) {
        if self.next == self.slots.len() {
            let buffer = self.device.create_buffer(&BufferDescriptor {
                size: 48,
                label: None,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let group = self.device.create_bind_group(&BindGroupDescriptor {
                label: None,
                layout: &self.layout,
                entries: &[BindGroupEntry {
                    binding: 0,
                    resource: buffer.as_entire_binding(),
                }],
            });
            self.slots.push((buffer, group));
        }
    }
    pub fn drew(&self) -> bool {
        self.next > 0
    }
    pub fn frame(&mut self, time: f32) {
        self.time = time;
        self.next = 0;
        self.worlds.frame();
    }
    pub fn panorama(&mut self, p: &Painter, r: Rect, i: usize, radius: f32, flip: bool) {
        if !p.clip_rect().intersects(r) || !r.is_positive() {
            return;
        }
        self.ensure_slot();
        let (buf, group) = &self.slots[self.next];
        self.next += 1;
        let scale = p.ctx().pixels_per_point();
        let data = [
            [r.width() * scale, r.height() * scale, self.time, i as f32],
            [
                (r.left() * scale).round(),
                (r.top() * scale).round(),
                radius * scale,
                flip as u8 as f32,
            ],
            [self.worlds.ready(i), 0., 0., 0.],
        ];
        self.queue.write_buffer(buf, 0, bytemuck::bytes_of(&data));
        // A clipped scroll area must not stretch its contents when the viewport is clamped.
        let clipped = r.intersect(p.ctx().viewport_rect());
        if clipped.is_positive() {
            p.add(egui_wgpu::Callback::new_paint_callback(
                clipped,
                Draw(self.pipeline.clone(), group.clone(), self.worlds.group(i)),
            ));
        }
    }
}
