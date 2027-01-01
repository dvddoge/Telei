//! GPU NV12 (BT.709 limited-range) video presenter for wgpu.
//! Uploads Y (R8Unorm) and UV (Rg8Unorm) planes directly (62.5% less transfer
//! than RGBA) and converts to RGB in the fragment shader with rounded corners.
use eframe::{
    egui::{self, Painter, Rect},
    egui_wgpu::{self, CallbackResources, RenderState},
};
use std::collections::HashMap;
use telei::codec::Nv12Frame;
use wgpu::*;

const WGSL: &str = r#"
struct Params {
    rect: vec4<f32>,   // width, height, radius, is_srgb
    bounds: vec4<f32>, // left, top, 0, 0
    crop: vec4<f32>,   // u0, v0, u1, v1
}
@group(0) @binding(0) var<uniform> P: Params;
@group(0) @binding(1) var Y_TEX: texture_2d<f32>;
@group(0) @binding(2) var UV_TEX: texture_2d<f32>;
@group(0) @binding(3) var LIN: sampler;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
}

@vertex
fn vs(@builtin(vertex_index) vi: u32) -> VsOut {
    var corners = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0)
    );
    var out: VsOut;
    out.pos = vec4<f32>(corners[vi], 0.0, 1.0);
    return out;
}

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    let low = c / 12.92;
    let high = pow((c + 0.055) / 1.055, vec3<f32>(2.4));
    return select(high, low, c <= vec3<f32>(0.04045));
}

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let res = max(P.rect.xy, vec2<f32>(1.0, 1.0));
    let local = pos.xy - P.bounds.xy;
    let t = clamp(local / res, vec2<f32>(0.0), vec2<f32>(1.0));
    let uv = mix(P.crop.xy, P.crop.zw, t);

    let y = textureSampleLevel(Y_TEX, LIN, uv, 0.0).r;
    let cbcr = textureSampleLevel(UV_TEX, LIN, uv, 0.0).rg;
    let yv = max(y - 16.0 / 255.0, 0.0) * 1.16438356;
    let cb = cbcr.x - 0.5;
    let cr = cbcr.y - 0.5;
    var rgb = clamp(vec3<f32>(
        yv + 1.79274107 * cr,
        yv - 0.21324861 * cb - 0.53290933 * cr,
        yv + 2.11240179 * cb
    ), vec3<f32>(0.0), vec3<f32>(1.0));

    if P.rect.w > 0.5 {
        rgb = srgb_to_linear(rgb);
    }

    let rad = min(P.rect.z, min(res.x, res.y) * 0.5);
    var alpha = 1.0;
    if rad > 0.0 {
        let q = abs(local - res * 0.5) - (res * 0.5 - vec2<f32>(rad));
        let dist = length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - rad;
        alpha = clamp(0.5 - dist, 0.0, 1.0);
    }
    return vec4<f32>(rgb, alpha);
}
"#;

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

struct Surface {
    size: (u32, u32),
    y: Texture,
    uv: Texture,
    y_view: TextureView,
    uv_view: TextureView,
    draws: Vec<(Buffer, BindGroup)>,
    next: usize,
}

pub struct Video {
    pipeline: RenderPipeline,
    layout: BindGroupLayout,
    device: Device,
    queue: Queue,
    sampler: Sampler,
    srgb: f32,
    surfaces: HashMap<u64, Surface>,
}

impl Video {
    pub fn new(rs: &RenderState) -> Self {
        let d = &rs.device;
        let module = d.create_shader_module(ShaderModuleDescriptor {
            label: Some("Telei NV12 Video"),
            source: ShaderSource::Wgsl(WGSL.into()),
        });
        let pipeline = d.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("Telei NV12 Pipeline"),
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
        let layout = pipeline.get_bind_group_layout(0);
        let sampler = d.create_sampler(&SamplerDescriptor {
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            address_mode_u: AddressMode::ClampToEdge,
            address_mode_v: AddressMode::ClampToEdge,
            ..Default::default()
        });
        Self {
            pipeline,
            layout,
            device: d.clone(),
            queue: rs.queue.clone(),
            sampler,
            srgb: if rs.target_format.is_srgb() { 1.0 } else { 0.0 },
            surfaces: HashMap::new(),
        }
    }

    pub fn frame(&mut self) {
        for s in self.surfaces.values_mut() {
            s.next = 0;
        }
    }

    pub fn retain(&mut self, mut keep: impl FnMut(u64) -> bool) {
        self.surfaces.retain(|&id, _| keep(id));
    }

    pub fn upload(&mut self, id: u64, frame: &Nv12Frame) {
        let size = (frame.w, frame.h);
        if size.0 < 2 || size.1 < 2 {
            return;
        }
        let recreate = self.surfaces.get(&id).is_none_or(|s| s.size != size);
        if recreate {
            let make_tex = |w: u32, h: u32, format: TextureFormat| {
                self.device.create_texture(&TextureDescriptor {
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
                    usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
                    view_formats: &[],
                })
            };
            let y = make_tex(size.0, size.1, TextureFormat::R8Unorm);
            let uv = make_tex(size.0 / 2, size.1 / 2, TextureFormat::Rg8Unorm);
            let y_view = y.create_view(&Default::default());
            let uv_view = uv.create_view(&Default::default());
            self.surfaces.insert(
                id,
                Surface {
                    size,
                    y,
                    uv,
                    y_view,
                    uv_view,
                    draws: Vec::new(),
                    next: 0,
                },
            );
        }
        let surface = self.surfaces.get(&id).unwrap();
        self.queue.write_texture(
            TexelCopyTextureInfo {
                texture: &surface.y,
                mip_level: 0,
                origin: Origin3d::ZERO,
                aspect: TextureAspect::All,
            },
            &frame.y,
            TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(frame.w),
                rows_per_image: Some(frame.h),
            },
            Extent3d {
                width: frame.w,
                height: frame.h,
                depth_or_array_layers: 1,
            },
        );
        self.queue.write_texture(
            TexelCopyTextureInfo {
                texture: &surface.uv,
                mip_level: 0,
                origin: Origin3d::ZERO,
                aspect: TextureAspect::All,
            },
            &frame.uv,
            TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(frame.w),
                rows_per_image: Some(frame.h / 2),
            },
            Extent3d {
                width: frame.w / 2,
                height: frame.h / 2,
                depth_or_array_layers: 1,
            },
        );
    }

    pub fn paint(&mut self, p: &Painter, id: u64, r: Rect, uv: Rect, rad: f32) -> bool {
        let Some(surface) = self.surfaces.get_mut(&id) else {
            return false;
        };
        if !p.clip_rect().intersects(r) || !r.is_positive() {
            return true;
        }
        if surface.next == surface.draws.len() {
            let buffer = self.device.create_buffer(&BufferDescriptor {
                size: 48,
                label: None,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let group = self.device.create_bind_group(&BindGroupDescriptor {
                label: None,
                layout: &self.layout,
                entries: &[
                    BindGroupEntry {
                        binding: 0,
                        resource: buffer.as_entire_binding(),
                    },
                    BindGroupEntry {
                        binding: 1,
                        resource: BindingResource::TextureView(&surface.y_view),
                    },
                    BindGroupEntry {
                        binding: 2,
                        resource: BindingResource::TextureView(&surface.uv_view),
                    },
                    BindGroupEntry {
                        binding: 3,
                        resource: BindingResource::Sampler(&self.sampler),
                    },
                ],
            });
            surface.draws.push((buffer, group));
        }
        let (buf, group) = &surface.draws[surface.next];
        surface.next += 1;
        let scale = p.ctx().pixels_per_point();
        let rect = [r.width() * scale, r.height() * scale, rad * scale, self.srgb];
        let bounds = [(r.left() * scale).round(), (r.top() * scale).round(), 0., 0.];
        let crop = [uv.left(), uv.top(), uv.right(), uv.bottom()];
        self.queue
            .write_buffer(buf, 0, bytemuck::bytes_of(&[rect, bounds, crop]));
        let clipped = r.intersect(p.ctx().viewport_rect());
        if clipped.is_positive() {
            p.add(egui_wgpu::Callback::new_paint_callback(
                clipped,
                Draw(self.pipeline.clone(), group.clone()),
            ));
        }
        true
    }
}
