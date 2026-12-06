// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Tilt-driven light: turns the gravity vector into a smoothed tilt relative
//! to how the phone is being held, and moves the glass lights with it so the
//! highlights slide across the rims as the phone turns.

use crate::glass::FrameUniforms;

pub struct Tilt {
    now: [f32; 2],
    rest: Option<[f32; 2]>,
    /// How far the lights travel at full tilt (0..1.5).
    pub strength: f32,
}

impl Default for Tilt {
    fn default() -> Self {
        Self { now: [0.0; 2], rest: None, strength: 1.0 }
    }
}

impl Tilt {
    /// `gravity` from Platform::gravity; None keeps the lights still.
    pub fn update(&mut self, gravity: Option<[f32; 3]>, dt: f32) {
        let Some(g) = gravity else {
            let k = 1.0 - (-dt * 4.0).exp();
            self.now[0] -= self.now[0] * k;
            self.now[1] -= self.now[1] * k;
            return;
        };
        let len = (g[0] * g[0] + g[1] * g[1] + g[2] * g[2]).sqrt().max(1e-3);
        let raw = [g[0] / len, g[1] / len];
        let rest = self.rest.get_or_insert(raw);
        let kr = 1.0 - (-dt * 0.35).exp();
        rest[0] += (raw[0] - rest[0]) * kr;
        rest[1] += (raw[1] - rest[1]) * kr;
        let target = [((raw[0] - rest[0]) * 3.0).clamp(-1.0, 1.0), ((raw[1] - rest[1]) * 3.0).clamp(-1.0, 1.0)];
        let k = 1.0 - (-dt * 10.0).exp();
        self.now[0] += (target[0] - self.now[0]) * k;
        self.now[1] += (target[1] - self.now[1]) * k;
    }

    /// Current tilt, x right / y down, each -1..1.
    pub fn value(&self) -> [f32; 2] {
        [-self.now[0], self.now[1]]
    }

    pub fn moving(&self) -> bool {
        self.now[0].abs() + self.now[1].abs() > 0.002
    }

    /// Shifts the main light and sets a counter light on the opposite side.
    pub fn apply(&self, uni: &mut FrameUniforms) {
        let [tx, ty] = self.value();
        let s = self.strength;
        uni.light[0] += tx * 0.9 * s;
        uni.light[1] += ty * 0.9 * s;
        if uni.light[3] <= 0.0 {
            uni.light[3] = 0.9;
        }
        uni.light2 = [-uni.light[0] * 0.8, -uni.light[1] * 0.8, 0.45 + 0.35 * (tx.abs() + ty.abs()).min(1.0) * s, 0.7];
    }
}
