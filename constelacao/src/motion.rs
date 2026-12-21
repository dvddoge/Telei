//! Retarget from the visible position, even if a user reverses direction mid-flight.
use eframe::egui::{Pos2, Rect};

#[derive(Default)]
pub struct Motion {
    tiles: [Option<Flight>; 6],
    page: Entrance,
    sheet: Entrance,
    friend: Entrance,
}
#[derive(Default)]
struct Entrance {
    start: f64,
    offset: f32,
}

#[derive(Clone, Copy)]
struct Flight {
    from: Rect,
    to: Rect,
    start: f64,
}

fn decay(now: f64, start: f64, seconds: f64) -> f32 {
    (1. - ((now - start) / seconds).clamp(0., 1.) as f32).powi(3)
}
impl Entrance {
    fn rest(&self, t: f64) -> f32 {
        self.offset * decay(t, self.start, 0.19)
    }
    fn begin(&mut self, t: f64) {
        self.offset = (self.rest(t) + 9.).min(12.);
        self.start = t
    }
}
impl Flight {
    fn current(&self, t: f64) -> Rect {
        let d = decay(t, self.start, 0.235);
        let point = |a: Pos2, b: Pos2| b + (a - b) * d;
        Rect::from_min_max(
            point(self.from.min, self.to.min),
            point(self.from.max, self.to.max),
        )
    }
}
impl Motion {
    pub fn page_in(&mut self, t: f64) {
        self.page.begin(t);
        self.tiles = [None; 6];
    }
    pub fn friend_in(&mut self, t: f64) {
        self.friend.begin(t)
    }
    pub fn friend_offset(&self, t: f64) -> f32 {
        self.friend.rest(t)
    }
    pub fn sheet_in(&mut self, t: f64) {
        self.sheet.begin(t)
    }
    pub fn page_offset(&self, t: f64) -> f32 {
        self.page.rest(t)
    }
    pub fn sheet_offset(&self, t: f64) -> f32 {
        self.sheet.rest(t)
    }
    pub fn tile(&mut self, i: usize, target: Rect, t: f64, enabled: bool) -> Rect {
        let v = self.tiles[i].get_or_insert(Flight {
            from: target,
            to: target,
            start: t,
        });
        if !enabled {
            *v = Flight {
                from: target,
                to: target,
                start: t,
            }
        } else if v.to != target {
            *v = Flight {
                from: v.current(t),
                to: target,
                start: t,
            }
        }
        v.current(t)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::vec2;
    #[test]
    fn reverse_before_landing() {
        let mut m = Motion::default();
        let a = Rect::from_min_size(Pos2::ZERO, vec2(360., 175.));
        let b = a.translate(vec2(140., 35.));
        assert_eq!(m.tile(0, a, 0., true), a);
        m.tile(0, b, 0.1, true);
        let pos = m.tile(0, b, 0.15, true);
        assert!(pos.left() > 0. && pos.left() < 140.);
        assert_eq!(m.tile(0, a, 0.15, true), pos);
        assert_eq!(m.tile(0, a, 0.4, true), a);
        assert_eq!(m.tile(0, b, 0.41, false), b);
    }
}
