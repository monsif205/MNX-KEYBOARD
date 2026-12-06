// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Press ripple: a ring of bent light that runs out from the touch point
//! through every glass surface and fades.

use crate::glass::FrameUniforms;
use crate::input::{Phase, Touch};

#[derive(Default)]
pub struct Ripple {
    at: (f32, f32),
    age: f32,
    live: bool,
    /// Ring speed in px/s (0 = default 900 * scale).
    pub speed: f32,
}

const LIFE: f32 = 0.7;

impl Ripple {
    pub fn update(&mut self, touches: &[Touch], dt: f32) {
        if let Some(t) = touches.iter().find(|t| t.phase == Phase::Down) {
            self.at = (t.x, t.y);
            self.age = 0.0;
            self.live = true;
        } else if self.live {
            self.age += dt;
            self.live = self.age < LIFE;
        }
    }

    pub fn trigger(&mut self, x: f32, y: f32) {
        self.at = (x, y);
        self.age = 0.0;
        self.live = true;
    }

    /// `scale` is the layout unit (screen width / 360).
    pub fn apply(&self, uni: &mut FrameUniforms, scale: f32) {
        if !self.live {
            uni.ripple = [0.0; 4];
            return;
        }
        let speed = if self.speed > 0.0 { self.speed } else { 900.0 * scale };
        let k = self.age / LIFE;
        uni.ripple = [self.at.0, self.at.1, self.age * speed, (1.0 - k) * (1.0 - k)];
    }

    pub fn animating(&self) -> bool {
        self.live
    }
}
