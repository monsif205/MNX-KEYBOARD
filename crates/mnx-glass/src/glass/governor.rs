// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Keeps the frame rate at 60: watches GPU time and, when frames run over
//! budget, sheds the costliest glass terms step by step; when there is room
//! again it brings them back. Quality never drops while the load is light.

use crate::glass::GlassFx;

pub struct QualityGovernor {
    level: u8,
    slow: f32,
    fast: f32,
    /// Frame budget in ms (16.6 for 60 Hz, minus a little headroom).
    pub budget_ms: f32,
}

impl Default for QualityGovernor {
    fn default() -> Self {
        Self { level: 0, slow: 0.0, fast: 0.0, budget_ms: 15.2 }
    }
}

impl QualityGovernor {
    pub const MAX_LEVEL: u8 = 3;

    pub fn level(&self) -> u8 {
        self.level
    }

    /// Feed the latest GPU time (or frame time when there is no GPU timer).
    pub fn update(&mut self, ms: f32, dt: f32) {
        if dt <= 0.0 || dt > 0.1 {
            return;
        }
        if ms > self.budget_ms {
            self.slow += dt;
            self.fast = 0.0;
        } else if ms < self.budget_ms * 0.7 {
            self.fast += dt;
            self.slow = (self.slow - dt).max(0.0);
        } else {
            self.slow = (self.slow - dt).max(0.0);
        }
        if self.slow > 0.4 && self.level < Self::MAX_LEVEL {
            self.level += 1;
            self.slow = 0.0;
        } else if self.fast > 5.0 && self.level > 0 {
            self.level -= 1;
            self.fast = 0.0;
        }
    }

    /// Level 1 drops colour fringing (two backdrop reads per pixel), level 2
    /// also softens reflections and bend.
    pub fn limit_fx(&self, fx: &mut GlassFx) {
        if self.level >= 1 {
            fx.dispersion = 0.0;
        }
        if self.level >= 2 {
            fx.reflection *= 0.6;
            fx.refraction = fx.refraction.min(1.2);
        }
    }

    /// Level 2 uses one blur level fewer, level 3 two fewer.
    pub fn limit_levels(&self, levels: u32) -> u32 {
        levels.saturating_sub(u32::from(self.level.saturating_sub(1))).max(1)
    }
}
