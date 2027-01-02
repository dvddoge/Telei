//! The way in. The three bars of the brand are windows where the day breaks.
//! They wait while the account opens, and the middle one becomes the app.
use super::*;
use eframe::egui_wgpu::{self, CallbackResources, RenderState};
use wgpu::{
    util::{BufferInitDescriptor, DeviceExt},
    *,
};

/// What someone sees before the app.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub enum Face {
    #[default]
    Login,
    /// A character and a name.
    Who,
    /// An address and a password.
    Account,
    Confirm,
    Private,
    /// The saved session is opening, or a lost connection is coming back.
    Wait,
    /// The saved session is intact, but could not open now.
    Stalled,
}

/// Outline of the three windows, in units of the mark.
const SPAN: Vec2 = vec2(45., 32.);
const PANE: Vec2 = vec2(6.3, 16.);
const SLANT: f32 = 0.357;
/// The form says goodbye, then the window opens.
const FAREWELL: f64 = 0.34;
const OPENING: f64 = 1.05;
/// A very fast answer still deserves a whole gesture.
const GREETING: f64 = 1.25;

pub struct Gate {
    pipeline: RenderPipeline,
    buffer: Buffer,
    group: BindGroup,
    queue: Queue,
    drew: bool,
    pub face: Face,
    /// When this face, and this character, arrived.
    since: f64,
    pub who: usize,
    who_since: f64,
    inside: bool,
    entered: Option<f64>,
    sun: f32,
    beat: f32,
    gaze: Vec2,
    mark: Rect,
}

#[derive(Clone, Copy)]
struct Look {
    grow: f32,
    open: f32,
    sides: f32,
}

struct Draw(RenderPipeline, BindGroup);
impl egui_wgpu::CallbackTrait for Draw {
    fn paint(&self, _: PaintCallbackInfo, pass: &mut RenderPass<'static>, _: &CallbackResources) {
        pass.set_pipeline(&self.0);
        pass.set_bind_group(0, &self.1, &[]);
        pass.draw(0..3, 0..1);
    }
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
/// A long, soft landing.
fn land(t: f32) -> f32 {
    1. - (1. - t.clamp(0., 1.)).powi(4)
}
/// How much the middle window grows to leave the whole surface behind it.
fn reach(b: Rect, at: Pos2, unit: f32) -> f32 {
    let x = (at.x - b.left()).abs().max((b.right() - at.x).abs());
    let y = (at.y - b.top()).abs().max((b.bottom() - at.y).abs());
    let wide = (x + SLANT * y) / (PANE.x * unit);
    wide.max(y / (PANE.y * unit)).max(1.) * 1.6
}

impl Gate {
    pub fn new(rs: &RenderState, inside: bool) -> Self {
        let d = &rs.device;
        let module = d.create_shader_module(ShaderModuleDescriptor {
            label: Some("Entrada do Telei"),
            source: ShaderSource::Wgsl(include_str!("gate.wgsl").into()),
        });
        let pipeline = d.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("Entrada"),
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
        let buffer = d.create_buffer_init(&BufferInitDescriptor {
            label: None,
            contents: &[0; 80],
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
        });
        let group = d.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        });
        Self {
            pipeline,
            buffer,
            group,
            queue: rs.queue.clone(),
            drew: false,
            face: Face::default(),
            since: 0.,
            who: 0,
            who_since: -9.,
            inside,
            entered: None,
            sun: 0.,
            beat: 0.,
            gaze: Vec2::ZERO,
            mark: Rect::NOTHING,
        }
    }

    /// Starts from a known moment, for the pictures of the review.
    pub fn pose(&mut self, face: Face, inside: bool, now: f64) {
        self.face = face;
        self.inside = inside;
        self.since = now;
        self.entered = None;
        self.mark = Rect::NOTHING;
        self.sun = 0.;
    }

    /// Stops the opening at one instant, for the pictures of the review.
    pub fn freeze(&mut self, mark: Rect, now: f64, at: f64) {
        self.mark = mark;
        self.inside = true;
        self.sun = 1.;
        self.entered = Some(now - at);
    }

    /// Follows the account. Returns whether the app can already be drawn.
    pub fn follow(&mut self, face: Face, inside: bool, now: f64, still: bool) -> bool {
        if inside != self.inside {
            self.inside = inside;
            self.entered = (inside && !still).then(|| {
                if matches!(self.face, Face::Wait) {
                    now.max(self.since + GREETING - FAREWELL)
                } else {
                    now
                }
            });
            if !inside {
                self.mark = Rect::NOTHING;
                self.sun = 0.;
                self.since = now;
            }
        }
        // While it says goodbye, the last face stays as it was.
        if !inside && face != self.face {
            self.face = face;
            self.since = now;
        }
        if still {
            self.entered = None;
        }
        if self
            .entered
            .is_some_and(|at| now >= at + FAREWELL + OPENING)
        {
            self.entered = None;
        }
        inside && self.entered.is_none_or(|at| now >= at + FAREWELL)
    }

    /// Whether something here is moving.
    pub fn drew(&mut self) -> bool {
        std::mem::take(&mut self.drew)
    }
    pub fn elapsed(&self, now: f64) -> f64 {
        now - self.since
    }
    /// Entrance of each block of a form, one after the other.
    pub fn arrive(&self, now: f64, order: usize, still: bool) -> f32 {
        if still {
            return 1.;
        }
        land(((now - self.since) as f32 - 0.05 * order as f32) / 0.6)
    }
    /// What is left of the form after the account opens.
    pub fn farewell(&self, now: f64) -> f32 {
        self.entered
            .map_or(1., |at| 1. - smooth(((now - at) / 0.24) as f32))
    }

    /// Eases the light towards where the day should be.
    pub fn breathe(&mut self, sun: f32, beat: f32, gaze: Vec2, dt: f32, still: bool) {
        let sun = if self.inside { 1. } else { sun };
        if still {
            (self.sun, self.beat, self.gaze) = (sun, 0., Vec2::ZERO);
            return;
        }
        let pull = |speed: f32| 1. - (-dt * speed).exp();
        self.sun += (sun - self.sun) * pull(if self.inside { 5. } else { 1.5 });
        self.beat += (beat - self.beat) * pull(4.);
        self.gaze += (gaze - self.gaze) * pull(3.);
    }

    fn draw(&mut self, p: &Painter, b: Rect, clock: f32, tint: Color32, amount: f32, look: Look) {
        self.drew = true;
        let k = p.ctx().pixels_per_point();
        let unit = self.mark.height() / SPAN.y;
        let at = self.mark.center() - b.min;
        let c = tint.to_normalized_gamma_f32();
        let data = [
            [b.width() * k, b.height() * k, clock, look.open],
            [b.left() * k, b.top() * k, at.x * k, at.y * k],
            [unit * k, look.grow, look.sides, self.sun],
            [self.beat, 1., self.gaze.x, self.gaze.y],
            [c[0], c[1], c[2], amount],
        ];
        self.queue
            .write_buffer(&self.buffer, 0, bytemuck::bytes_of(&data));
        p.add(egui_wgpu::Callback::new_paint_callback(
            b,
            Draw(self.pipeline.clone(), self.group.clone()),
        ));
    }

    /// The room and the three windows, at rest.
    pub fn scene(&mut self, p: &Painter, b: Rect, mark: Rect, clock: f32, tint: (Color32, f32)) {
        self.mark = mark;
        let look = Look {
            grow: 1.,
            open: 0.,
            sides: 1.,
        };
        self.draw(p, b, clock, tint.0, tint.1, look);
    }

    /// The middle window grows over the app until only the app is left.
    pub fn curtain(&mut self, p: &Painter, b: Rect, clock: f32, now: f64) {
        let Some(at) = self.entered else { return };
        if !self.mark.is_positive() {
            self.entered = None;
            return;
        }
        let t = ((now - at - FAREWELL) / OPENING).clamp(0., 1.) as f32;
        let unit = self.mark.height() / SPAN.y;
        let end = reach(b, self.mark.center(), unit);
        // Equal steps in scale feel like a steady walk through the window.
        let walk = if t < 0.5 {
            4. * t * t * t
        } else {
            1. - (2. - 2. * t).powi(3) / 2.
        };
        let look = Look {
            grow: end.powf(walk),
            open: smooth((t - 0.16) / 0.46),
            sides: 1. - smooth(t / 0.38),
        };
        self.draw(p, b, clock, FG, 0., look);
    }

    /// Friends at the windows. The one in the middle is the person.
    pub fn crew(&mut self, p: &Painter, art: &Art, who: usize, clock: f32, now: f64, still: bool) {
        if who != self.who {
            self.who = who;
            self.who_since = now;
        }
        let u = self.mark.height() / SPAN.y;
        let c = self.mark.center();
        let arrive = |order: usize| self.arrive(now, order, still);
        let left = (who + 1) % 6;
        let right = (who + 2) % 6;
        for (i, x, y, size, speed, order) in [
            (left, -15.6, 3.4, 11.4, 0.9, 3),
            (right, 15.9, -2.2, 10.8, 1.1, 4),
        ] {
            let bob = 0.28 * (clock * speed + x).sin();
            let at = c + vec2(x, y + bob) * u + self.gaze * u * 0.35;
            let t = arrive(order);
            art.guest(p, at + vec2(0., 2.5 * u * (1. - t)), size * u, i, t);
        }
        // A new character hops to the window.
        let hop = ((now - self.who_since) / 0.5).clamp(0., 1.) as f32;
        let hop = if still { 1. } else { hop };
        let spring = 1. - (1. - hop).powi(3) * (1. - 2.2 * hop) * 0.26;
        let t = arrive(1);
        let bob = 0.34 * (clock * 1.15).sin();
        let at = c + vec2(-1.3, 6.2 + bob + 3. * (1. - t)) * u + self.gaze * u * 0.6;
        art.guest(p, at, 18. * u * spring, who, t);
    }
}

/// Where the windows stand on each face, and the column of the form.
pub fn places(b: Rect, face: Face) -> (Rect, Rect, bool) {
    let wide = b.width() >= 940.;
    let alone = matches!(face, Face::Wait | Face::Stalled);
    let w = (b.width() - 56.).min(if alone { 420. } else { 384. });
    if alone {
        let h = (b.height() * 0.15).clamp(76., 128.);
        let y = b.center().y - if face == Face::Stalled { 132. } else { 44. };
        let mark = center(b.center().x, y, h * SPAN.x / SPAN.y, h);
        let top = mark.bottom() + 40.;
        let column = r(b.center().x - w / 2., top, w, b.bottom() - 20. - top);
        return (mark, column, wide);
    }
    let x = if wide {
        b.right() - w - (b.width() * 0.085).clamp(56., 148.)
    } else {
        b.center().x - w / 2.
    };
    let column = r(x, b.top() + 64., w, b.height() - 78.);
    let mark = if wide {
        let room = x - b.left();
        let u = (room * 0.80 / SPAN.x).min(b.height() * 0.60 / SPAN.y);
        center(b.left() + room * 0.52, b.center().y, SPAN.x * u, SPAN.y * u)
    } else {
        center(b.left() + 50., b.top() + 36., 36., 25.6)
    };
    (mark, column, wide)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nothing_covers_the_app_after_the_window_opens() {
        for (w, h) in [(560., 520.), (1040., 720.), (1440., 900.), (2560., 1080.)] {
            let b = r(0., 0., w, h);
            for face in [Face::Login, Face::Who, Face::Wait] {
                let (mark, ..) = places(b, face);
                let u = mark.height() / SPAN.y;
                let g = reach(b, mark.center(), u);
                for corner in [
                    b.left_top(),
                    b.right_top(),
                    b.left_bottom(),
                    b.right_bottom(),
                ] {
                    let q = (corner - mark.center()) / (u * g);
                    let x = (q.x + SLANT * q.y).abs();
                    // Far enough from the rounded corners of the pane.
                    assert!(
                        x < PANE.x - 2.1 && q.y.abs() < PANE.y - 2.1,
                        "{w}x{h} {face:?}"
                    );
                }
            }
        }
    }
    #[test]
    fn windows_and_form_never_overlap() {
        for (w, h) in [(940., 520.), (1040., 720.), (1440., 900.), (2560., 1080.)] {
            let b = r(0., 0., w, h);
            let (mark, column, wide) = places(b, Face::Login);
            assert!(wide && mark.right() < column.left() && mark.left() > b.left());
            assert!(column.right() < b.right() && column.bottom() < b.bottom());
        }
    }
}
