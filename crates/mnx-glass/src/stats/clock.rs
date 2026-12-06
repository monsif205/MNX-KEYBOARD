// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! FrameClock: frame delta and smoothed frame time.

use std::time::Instant;

pub struct FrameClock {
    last: Instant,
    start: Instant,
    smoothed_ms: f32,
}

impl Default for FrameClock {
    fn default() -> Self {
        let now = Instant::now();
        Self { last: now, start: now, smoothed_ms: 16.7 }
    }
}

impl FrameClock {
    /// Advances one frame; returns delta seconds, clamped to avoid jumps after a pause.
    pub fn tick(&mut self) -> f32 {
        let now = Instant::now();
        let dt = now.duration_since(self.last).as_secs_f32();
        self.last = now;
        let ms = dt * 1000.0;
        self.smoothed_ms += (ms - self.smoothed_ms) * 0.08;
        dt.min(0.1)
    }

    pub fn smoothed_ms(&self) -> f32 {
        self.smoothed_ms
    }

    pub fn elapsed(&self) -> f32 {
        self.start.elapsed().as_secs_f32()
    }

    /// Restarts delta measurement (after the app was paused).
    pub fn resume(&mut self) {
        self.last = Instant::now();
    }
}
