// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Selection lens: a glass pill that slides between slots, stretches with its
//! speed and swells while pressed. Shared by tab bars and segmented controls.

use crate::anim::Spring;
use crate::ui::rect::Rect;

pub struct Lens {
    pos: Spring,
    stretch: Spring,
    press: Spring,
    last: f32,
}

impl Lens {
    pub fn new(index: usize) -> Self {
        Self { pos: Spring::jelly(index as f32), stretch: Spring::snappy(0.0), press: Spring::snappy(1.0), last: index as f32 }
    }

    /// `target` is a slot index, fractional while a finger drags the lens.
    pub fn update(&mut self, target: f32, pressed: bool, dt: f32) {
        self.pos.set_target(target);
        self.pos.step(dt);
        let speed = if dt > 0.0 { (self.pos.value - self.last) / dt } else { 0.0 };
        self.last = self.pos.value;
        self.stretch.set_target((speed.abs() * 0.06).min(0.45));
        self.stretch.step(dt);
        self.press.set_target(if pressed { 1.12 } else { 1.0 });
        self.press.step(dt);
    }

    pub fn position(&self) -> f32 {
        self.pos.value
    }

    pub fn pressed_scale(&self) -> f32 {
        self.press.value
    }

    /// Lens rect over slot `slot(i)` at the current fractional position.
    pub fn rect(&self, slot: impl Fn(usize) -> Rect, count: usize) -> Rect {
        let p = self.pos.value.clamp(0.0, (count.max(1) - 1) as f32);
        let i = (p.floor() as usize).min(count - 1);
        let j = (i + 1).min(count - 1);
        let (a, b) = (slot(i), slot(j));
        let f = p - i as f32;
        let x = a.x + (b.x - a.x) * f;
        let y = a.y + (b.y - a.y) * f;
        let w = (a.w + (b.w - a.w) * f) * (1.0 + self.stretch.value) * self.press.value;
        let h = a.h * (1.0 - self.stretch.value * 0.25) * self.press.value;
        let cx = x + a.w * 0.5;
        let cy = y + a.h * 0.5;
        Rect::new(cx - w * 0.5, cy - h * 0.5, w, h)
    }
}
