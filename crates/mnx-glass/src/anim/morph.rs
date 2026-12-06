// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Shape morph: one glass shape flows from any rect and radius to any other.
//! Each edge rides its own spring with slightly different stiffness, so the
//! leading edge pulls ahead and the shape bulges like a liquid in motion.

use crate::anim::Spring;
use crate::ui::Rect;

pub struct ShapeMorph {
    l: Spring,
    t: Spring,
    r: Spring,
    b: Spring,
    radius: Spring,
}

impl ShapeMorph {
    pub fn new(rect: Rect, radius: f32) -> Self {
        let mk = |v, k: f32| Spring::new(v, k, 2.0 * k.sqrt() * 0.62);
        Self {
            l: mk(rect.x, 420.0),
            t: mk(rect.y, 360.0),
            r: mk(rect.x + rect.w, 300.0),
            b: mk(rect.y + rect.h, 260.0),
            radius: Spring::snappy(radius),
        }
    }

    /// Edges moving toward the target lead with the stiffer springs.
    pub fn set_target(&mut self, rect: Rect, radius: f32) {
        self.l.set_target(rect.x);
        self.t.set_target(rect.y);
        self.r.set_target(rect.x + rect.w);
        self.b.set_target(rect.y + rect.h);
        self.radius.set_target(radius);
    }

    pub fn step(&mut self, dt: f32) {
        for s in [&mut self.l, &mut self.t, &mut self.r, &mut self.b, &mut self.radius] {
            s.step(dt);
        }
    }

    pub fn rect(&self) -> Rect {
        let (x0, x1) = (self.l.value.min(self.r.value), self.l.value.max(self.r.value));
        let (y0, y1) = (self.t.value.min(self.b.value), self.t.value.max(self.b.value));
        Rect::new(x0, y0, x1 - x0, y1 - y0)
    }

    pub fn radius(&self) -> f32 {
        let r = self.rect();
        self.radius.value.clamp(0.0, r.w.min(r.h) * 0.5)
    }

    pub fn animating(&self) -> bool {
        ![&self.l, &self.t, &self.r, &self.b, &self.radius].iter().all(|s| s.is_settled())
    }
}
