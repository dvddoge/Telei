//! The landscapes of Telei. Each one was sculpted and lit in `design/paisagens` and
//! arrives here as two plates: the ground, already inside its air, and the sky behind it.
use eframe::egui_wgpu::RenderState;
use std::{
    sync::{
        Arc,
        mpsc::{Receiver, channel},
    },
    thread,
    time::Instant,
};
use wgpu::*;

/// The six worlds, and the daybreak of the way in.
pub const DAYBREAK: usize = 6;
const COUNT: usize = 7;

macro_rules! plates {
    ($($n:literal),*) => {
        [$([
            include_bytes!(concat!("../assets/mundos/", $n, "-frente.jpg")).as_slice(),
            include_bytes!(concat!("../assets/mundos/", $n, "-recorte.png")).as_slice(),
            include_bytes!(concat!("../assets/mundos/", $n, "-fundo.jpg")).as_slice(),
            include_bytes!(concat!("../assets/mundos/", $n, "-vivo.png")).as_slice(),
        ]),*]
    };
}
static PLATES: [[&[u8]; 4]; COUNT] = plates!("0", "1", "2", "3", "4", "5", "6");

/// A picture and its halves, down to one pixel.
struct Plate {
    size: [u32; 2],
    levels: Vec<Vec<u8>>,
}
struct World {
    group: BindGroup,
    since: Option<Instant>,
}
pub struct Worlds {
    device: Device,
    queue: Queue,
    layout: BindGroupLayout,
    sampler: Sampler,
    list: Vec<World>,
    incoming: Receiver<(usize, Plate, Plate)>,
}

/// Colour from one file, the fourth channel from another.
fn open(colour: &[u8], extra: &[u8]) -> Option<Plate> {
    let c = image::load_from_memory_with_format(colour, image::ImageFormat::Jpeg)
        .ok()?
        .into_rgb8();
    let mut reader = png::Decoder::new(extra).read_info().ok()?;
    let mut a = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut a).ok()?;
    let size = [c.width(), c.height()];
    if [info.width, info.height] != size || info.color_type != png::ColorType::Grayscale {
        return None;
    }
    let first = c
        .pixels()
        .zip(&a)
        .flat_map(|(p, a)| [p[0], p[1], p[2], *a])
        .collect();
    let mut levels: Vec<Vec<u8>> = vec![first];
    let [mut w, mut h] = size.map(|v| v as usize);
    while w > 1 || h > 1 {
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let old = levels.last()?;
        let mut new = Vec::with_capacity(nw * nh * 4);
        for y in 0..nh {
            for x in 0..nw {
                let (x0, y0) = (x * 2, y * 2);
                let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
                for k in 0..4 {
                    let at = |x: usize, y: usize| old[(y * w + x) * 4 + k] as u32;
                    new.push(((at(x0, y0) + at(x1, y0) + at(x0, y1) + at(x1, y1) + 2) / 4) as u8);
                }
            }
        }
        levels.push(new);
        (w, h) = (nw, nh);
    }
    Some(Plate { size, levels })
}

impl Worlds {
    pub fn new(rs: &RenderState) -> Self {
        let d = &rs.device;
        let texture = |binding| BindGroupLayoutEntry {
            binding,
            visibility: ShaderStages::FRAGMENT,
            ty: BindingType::Texture {
                sample_type: TextureSampleType::Float { filterable: true },
                view_dimension: TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = d.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("Mundo"),
            entries: &[
                texture(0),
                texture(1),
                BindGroupLayoutEntry {
                    binding: 2,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Sampler(SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let sampler = d.create_sampler(&SamplerDescriptor {
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            mipmap_filter: FilterMode::Linear,
            ..Default::default()
        });
        let (send, incoming) = channel();
        // The way in comes first: it is what someone sees while the rest opens.
        let order = Arc::new(std::sync::Mutex::new(vec![5, 4, 3, 2, 1, 0, DAYBREAK]));
        for _ in 0..2 {
            let (send, order) = (send.clone(), order.clone());
            thread::spawn(move || {
                loop {
                    let Some(i) = order.lock().ok().and_then(|mut o| o.pop()) else {
                        return;
                    };
                    let [ground, cut, sky, live] = PLATES[i];
                    if let (Some(a), Some(b)) = (open(ground, cut), open(sky, live))
                        && send.send((i, a, b)).is_err()
                    {
                        return;
                    }
                }
            });
        }
        let mut worlds = Self {
            device: d.clone(),
            queue: rs.queue.clone(),
            layout,
            sampler,
            list: Vec::new(),
            incoming,
        };
        let empty = || Plate {
            size: [1, 1],
            levels: vec![vec![0; 4]],
        };
        for _ in 0..COUNT {
            let group = worlds.bind(&empty(), &empty());
            worlds.list.push(World { group, since: None });
        }
        worlds
    }

    fn upload(&self, plate: &Plate) -> TextureView {
        let size = |level: usize| Extent3d {
            width: (plate.size[0] >> level).max(1),
            height: (plate.size[1] >> level).max(1),
            depth_or_array_layers: 1,
        };
        let texture = self.device.create_texture(&TextureDescriptor {
            label: Some("Mundo"),
            size: size(0),
            mip_level_count: plate.levels.len() as u32,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba8Unorm,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
        });
        for (level, data) in plate.levels.iter().enumerate() {
            let size = size(level);
            self.queue.write_texture(
                TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: level as u32,
                    origin: Origin3d::ZERO,
                    aspect: TextureAspect::All,
                },
                data,
                TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(size.width * 4),
                    rows_per_image: None,
                },
                size,
            );
        }
        texture.create_view(&Default::default())
    }

    fn bind(&self, ground: &Plate, sky: &Plate) -> BindGroup {
        let (ground, sky) = (self.upload(ground), self.upload(sky));
        self.device.create_bind_group(&BindGroupDescriptor {
            label: Some("Mundo"),
            layout: &self.layout,
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: BindingResource::TextureView(&ground),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::TextureView(&sky),
                },
                BindGroupEntry {
                    binding: 2,
                    resource: BindingResource::Sampler(&self.sampler),
                },
            ],
        })
    }

    /// Takes what finished opening, one world per frame.
    pub fn frame(&mut self) {
        if let Ok((i, ground, sky)) = self.incoming.try_recv() {
            self.list[i] = World {
                group: self.bind(&ground, &sky),
                since: Some(Instant::now()),
            };
        }
    }
    pub fn layout(&self) -> &BindGroupLayout {
        &self.layout
    }
    pub fn group(&self, i: usize) -> BindGroup {
        self.list[i].group.clone()
    }
    /// From nothing to whole, so that a world never pops in.
    pub fn ready(&self, i: usize) -> f32 {
        self.list[i]
            .since
            .map_or(0., |at| (at.elapsed().as_secs_f32() / 0.35).min(1.))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_world_opens_whole() {
        for plates in PLATES {
            let [ground, cut, sky, live] = plates;
            let (a, b) = (open(ground, cut).unwrap(), open(sky, live).unwrap());
            assert_eq!(a.levels.last().unwrap().len(), 4);
            assert_eq!(b.levels[0].len(), (b.size[0] * b.size[1] * 4) as usize);
        }
    }
}
