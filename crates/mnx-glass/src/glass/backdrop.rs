// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Backdrop: the colour field behind the glass (what the glass bends and
//! frosts). Two ready palettes, dark and light; apps may build their own.
//! A frame that never calls `apply` keeps the original demo scene.

use crate::glass::FrameUniforms;

#[derive(Clone, Copy, Debug)]
pub struct Backdrop {
    /// Colour at the top and at the bottom of the screen.
    pub top: [f32; 3],
    pub bottom: [f32; 3],
    /// Four drifting colour fields: rgb and how strongly each covers the base.
    pub blobs: [([f32; 3], f32); 4],
    /// Dot lattice: positive lightens, negative darkens, 0 off.
    pub dots: f32,
    /// Diagonal light streaks, 0 off.
    pub streaks: f32,
    /// How far the colour fields travel as time runs, 0 = still.
    pub motion: f32,
}

impl Backdrop {
    /// Deep night with four soft colour glows.
    pub fn dark() -> Self {
        Self {
            top: [0.014, 0.016, 0.045],
            bottom: [0.030, 0.012, 0.060],
            blobs: [([0.60, 0.10, 0.42], 0.60), ([0.06, 0.28, 0.80], 0.55), ([0.03, 0.52, 0.48], 0.48), ([0.86, 0.38, 0.07], 0.42)],
            dots: 0.028,
            streaks: 0.10,
            motion: 1.0,
        }
    }

    /// Bright paper with pastel colour fields.
    pub fn light() -> Self {
        Self {
            top: [0.925, 0.935, 0.985],
            bottom: [0.970, 0.925, 0.950],
            blobs: [([1.0, 0.76, 0.68], 0.80), ([0.66, 0.79, 1.0], 0.80), ([0.70, 0.95, 0.83], 0.70), ([0.86, 0.73, 1.0], 0.70)],
            dots: -0.018,
            streaks: 0.0,
            motion: 1.0,
        }
    }

    /// Linear blend of two palettes (t = 0 `self`, 1 `other`), for animated theme changes.
    pub fn mix(&self, other: &Backdrop, t: f32) -> Backdrop {
        let t = t.clamp(0.0, 1.0);
        let m3 = |a: [f32; 3], b: [f32; 3]| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
        let m = |a: f32, b: f32| a + (b - a) * t;
        let mut blobs = self.blobs;
        for (i, b) in blobs.iter_mut().enumerate() {
            *b = (m3(self.blobs[i].0, other.blobs[i].0), m(self.blobs[i].1, other.blobs[i].1));
        }
        Backdrop { top: m3(self.top, other.top), bottom: m3(self.bottom, other.bottom), blobs, dots: m(self.dots, other.dots), streaks: m(self.streaks, other.streaks), motion: m(self.motion, other.motion) }
    }

    /// Writes the palette into this frame's uniforms.
    pub fn apply(&self, u: &mut FrameUniforms) {
        u.back[0] = [self.top[0], self.top[1], self.top[2], 1.0];
        u.back[1] = [self.bottom[0], self.bottom[1], self.bottom[2], self.dots];
        for (i, (c, k)) in self.blobs.iter().enumerate() {
            u.back[2 + i] = [c[0], c[1], c[2], *k];
        }
        u.back[6] = [self.streaks, self.motion, 0.0, 0.0];
    }
}
