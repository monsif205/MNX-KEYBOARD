// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Damped spring, integrated with fixed sub-steps so it stays stable at any frame rate.

#[derive(Clone, Copy, Debug)]
pub struct Spring {
    pub value: f32,
    pub velocity: f32,
    pub target: f32,
    pub stiffness: f32,
    pub damping: f32,
}

const STEP: f32 = 1.0 / 240.0;

impl Spring {
    /// iOS style: `response` seconds for one oscillation, `damping` 1.0 = no overshoot.
    pub fn ios(value: f32, response: f32, damping: f32) -> Self {
        let w = std::f32::consts::TAU / response.max(0.05);
        Self::new(value, w * w, 2.0 * damping * w)
    }

    pub fn smooth(value: f32) -> Self {
        Self::ios(value, 0.5, 1.0)
    }

    pub fn bouncy(value: f32) -> Self {
        Self::ios(value, 0.5, 0.7)
    }

    pub fn new(value: f32, stiffness: f32, damping: f32) -> Self {
        Self { value, velocity: 0.0, target: value, stiffness, damping }
    }

    /// Lively, slightly bouncy: presses, knobs.
    pub fn snappy(value: f32) -> Self {
        Self::new(value, 520.0, 22.0)
    }

    /// Softer with visible overshoot: jelly stretch.
    pub fn jelly(value: f32) -> Self {
        Self::new(value, 260.0, 12.0)
    }

    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    pub fn step(&mut self, dt: f32) -> f32 {
        let mut left = dt.clamp(0.0, 0.1);
        while left > 0.0 {
            let h = left.min(STEP);
            let accel = self.stiffness * (self.target - self.value) - self.damping * self.velocity;
            self.velocity += accel * h;
            self.value += self.velocity * h;
            left -= h;
        }
        self.value
    }

    pub fn is_settled(&self) -> bool {
        (self.target - self.value).abs() < 1e-3 && self.velocity.abs() < 1e-3
    }
}
