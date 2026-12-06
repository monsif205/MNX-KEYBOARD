// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Jelly response for any glass rect: squash on press, stretch along the
//! direction of travel, wobble back on springs. Feed it the rect each frame.

use crate::anim::Spring;
use crate::ui::Rect;

pub struct Jelly {
    sx: Spring,
    sy: Spring,
    press: Spring,
    last: Option<(f32, f32)>,
    vel: (f32, f32),
    /// Stretch per px/s of speed; 0 disables.
    pub stretch: f32,
}

impl Default for Jelly {
    fn default() -> Self {
        Self { sx: Spring::jelly(1.0), sy: Spring::jelly(1.0), press: Spring::snappy(1.0), last: None, vel: (0.0, 0.0), stretch: 0.00012 }
    }
}

impl Jelly {
    /// Advances; `pressed` squashes the shape slightly.
    pub fn update(&mut self, rect: Rect, pressed: bool, dt: f32) {
        let c = (rect.x + rect.w * 0.5, rect.y + rect.h * 0.5);
        if let (Some(p), true) = (self.last, dt > 0.0) {
            let k = 1.0 - (-dt * 18.0).exp();
            self.vel.0 += ((c.0 - p.0) / dt - self.vel.0) * k;
            self.vel.1 += ((c.1 - p.1) / dt - self.vel.1) * k;
        }
        self.last = Some(c);
        let ex = (self.vel.0.abs() * self.stretch).min(0.25);
        let ey = (self.vel.1.abs() * self.stretch).min(0.25);
        self.sx.set_target(1.0 + ex - ey * 0.5);
        self.sy.set_target(1.0 + ey - ex * 0.5);
        self.press.set_target(if pressed { 0.93 } else { 1.0 });
        self.sx.step(dt);
        self.sy.step(dt);
        self.press.step(dt);
    }

    /// Kick a wobble (e.g. on release or selection).
    pub fn poke(&mut self, amount: f32) {
        self.sx.velocity += amount;
        self.sy.velocity -= amount;
    }

    /// The rect as it should be drawn, deformed around its center.
    pub fn apply(&self, rect: Rect) -> Rect {
        let w = rect.w * self.sx.value * self.press.value;
        let h = rect.h * self.sy.value * self.press.value;
        Rect::new(rect.x + (rect.w - w) * 0.5, rect.y + (rect.h - h) * 0.5, w, h)
    }

    pub fn animating(&self) -> bool {
        !(self.sx.is_settled() && self.sy.is_settled() && self.press.is_settled())
    }
}
