// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Live glass tuning. Multipliers applied to every glass surface this frame,
//! on top of each material, so an app can animate bend, frost, reflection and
//! colour fringing in real time (hold, scroll speed, tilt, a slider).

use crate::glass::FrameUniforms;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassFx {
    pub refraction: f32,
    pub blur: f32,
    pub reflection: f32,
    pub dispersion: f32,
}

impl Default for GlassFx {
    fn default() -> Self {
        Self { refraction: 1.0, blur: 1.0, reflection: 1.0, dispersion: 1.0 }
    }
}

impl GlassFx {
    pub fn apply(&self, uni: &mut FrameUniforms) {
        uni.fx = [self.refraction.max(0.0), self.blur.max(0.0), self.reflection.max(0.0), self.dispersion.max(0.0)];
    }

    /// Moves toward `to` with an exponential ease (rate per second).
    pub fn ease_to(&mut self, to: GlassFx, rate: f32, dt: f32) {
        let k = 1.0 - (-rate * dt).exp();
        self.refraction += (to.refraction - self.refraction) * k;
        self.blur += (to.blur - self.blur) * k;
        self.reflection += (to.reflection - self.reflection) * k;
        self.dispersion += (to.dispersion - self.dispersion) * k;
    }

    pub fn settled(&self, to: GlassFx) -> bool {
        (self.refraction - to.refraction).abs() + (self.blur - to.blur).abs() + (self.reflection - to.reflection).abs() + (self.dispersion - to.dispersion).abs() < 0.002
    }
}
