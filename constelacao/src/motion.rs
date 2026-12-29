//! Retarget from the visible position, even if someone reverses mid-flight.
use eframe::egui::{Id, Pos2, Rect};
use std::collections::HashMap;

/// Long enough to follow with the eyes, short enough to never wait for it.
pub const GLIDE: f64 = 0.56;

#[derive(Clone, Copy)]
struct Flight {
    from: Rect,
    to: Rect,
    start: f64,
    seen: f64,
}

/// Fast departure and a long, soft landing.
fn rest(now: f64, start: f64, seconds: f64) -> f32 {
    (1. - ((now - start) / seconds).clamp(0., 1.) as f32).powi(4)
}

impl Flight {
    fn current(&self, t: f64) -> Rect {
        let d = rest(t, self.start, GLIDE);
        let point = |a: Pos2, b: Pos2| b + (a - b) * d;
        Rect::from_min_max(
            point(self.from.min, self.to.min),
            point(self.from.max, self.to.max),
        )
    }
}

#[derive(Default)]
pub struct Motion {
    flights: HashMap<Id, Flight>,
    page: Option<f64>,
    sheet: Option<f64>,
    /// Someone asked for reduced motion.
    pub still: bool,
    latest: f64,
}

impl Motion {
    /// Drops what left the screen, so nothing flies in from an old place.
    pub fn frame(&mut self, now: f64) {
        self.flights.retain(|_, f| now - f.seen < 0.3);
    }
    pub fn moving(&self, now: f64) -> bool {
        !self.still && now - self.latest < GLIDE
    }
    fn begin(&mut self, now: f64) -> Option<f64> {
        self.latest = now;
        Some(now)
    }
    pub fn page_in(&mut self, now: f64) {
        self.page = self.begin(now);
    }
    pub fn sheet_in(&mut self, now: f64) {
        self.sheet = self.begin(now);
    }
    fn offset(&self, start: Option<f64>, now: f64) -> f32 {
        match start {
            Some(start) if !self.still => rest(now, start, 0.42),
            _ => 0.,
        }
    }
    /// From one, when a page opens, to zero.
    pub fn page(&self, now: f64) -> f32 {
        self.offset(self.page, now)
    }
    pub fn sheet(&self, now: f64) -> f32 {
        self.offset(self.sheet, now)
    }
    pub fn rect(&mut self, id: Id, target: Rect, now: f64) -> Rect {
        let still = self.still;
        let v = self.flights.entry(id).or_insert(Flight {
            from: target,
            to: target,
            start: now - GLIDE,
            seen: now,
        });
        v.seen = now;
        if still {
            v.from = target;
            v.to = target;
        } else if v.to != target {
            v.from = v.current(now);
            v.to = target;
            v.start = now;
            self.latest = now;
        }
        self.flights[&id].current(now)
    }
    /// Follows a layout that changes every frame, such as a window resize.
    pub fn snap(&mut self, id: Id, target: Rect, now: f64) {
        self.flights.insert(
            id,
            Flight {
                from: target,
                to: target,
                start: now - GLIDE,
                seen: now,
            },
        );
    }
    pub fn value(&mut self, id: Id, target: f32, now: f64) -> f32 {
        self.rect(
            id,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(target, 0.)),
            now,
        )
        .right()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::vec2;
    #[test]
    fn reverse_before_landing() {
        let mut m = Motion::default();
        let id = Id::new("tela");
        let a = Rect::from_min_size(Pos2::ZERO, vec2(360., 175.));
        let b = a.translate(vec2(140., 35.));
        assert_eq!(m.rect(id, a, 0.), a);
        m.rect(id, b, 0.1);
        let pos = m.rect(id, b, 0.15);
        assert!(pos.left() > 0. && pos.left() < 140.);
        assert_eq!(m.rect(id, a, 0.15), pos);
        assert_eq!(m.rect(id, a, 0.8), a);
        m.still = true;
        assert_eq!(m.rect(id, b, 0.81), b);
        assert!(!m.moving(0.82));
    }
    #[test]
    fn what_left_the_screen_does_not_fly_back() {
        let mut m = Motion::default();
        let id = Id::new("tela");
        let a = Rect::from_min_size(Pos2::ZERO, vec2(90., 50.));
        let b = a.translate(vec2(500., 0.));
        m.rect(id, a, 0.);
        m.frame(5.);
        assert_eq!(m.rect(id, b, 5.), b);
    }
}
