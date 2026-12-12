// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Keyboard colours for Dark and Light. Quiet backdrop (no streaks, no drift)
//! so the keys stay readable and an idle keyboard costs nothing.

use mnx_glass::glass::{Backdrop, GlassMaterial, Profile};

#[derive(Clone, Copy)]
pub struct Palette {
    pub backdrop: Backdrop,
    pub text: [f32; 4],
    pub letter: [f32; 4],
    pub function: [f32; 4],
    pub accent: [f32; 4],
    /// Text and icons on top of `accent`.
    pub accent_ink: [f32; 4],
    pub shadow: [f32; 4],
}

fn quiet(mut b: Backdrop) -> Backdrop {
    b.streaks = 0.0;
    b.motion = 0.0;
    b.dots = 0.0;
    b
}

impl Palette {
    /// AMOLED: true black with mint and a little yellow in the colour fields.
    /// Backdrop colours are linear light (the swapchain encodes them), so the strengths are tiny.
    pub fn dark() -> Self {
        let mut b = quiet(Backdrop::dark());
        b.top = [0.0, 0.0, 0.0];
        b.bottom = [0.0, 0.003, 0.002];
        b.blobs = [([0.05, 0.90, 0.58], 0.045), ([0.95, 0.80, 0.06], 0.03), ([0.0, 0.45, 0.40], 0.045), ([0.30, 0.65, 0.06], 0.015)];
        Self {
            backdrop: b,
            text: [1.0, 1.0, 1.0, 0.97],
            letter: [1.0, 1.0, 1.0, 0.040],
            function: [1.0, 1.0, 1.0, 0.085],
            accent: [0.22, 0.95, 0.66, 1.0],
            accent_ink: [0.0, 0.07, 0.04, 1.0],
            shadow: [0.0, 0.0, 0.0, 0.35],
        }
    }

    /// Pale mint and cream: the same two hues, light.
    pub fn light() -> Self {
        let mut b = quiet(Backdrop::light());
        b.top = [0.95, 0.99, 0.96];
        b.bottom = [0.99, 0.98, 0.90];
        b.blobs = [([0.50, 0.94, 0.76], 0.95), ([1.0, 0.91, 0.50], 0.90), ([0.66, 0.93, 0.90], 0.80), ([0.84, 0.96, 0.60], 0.70)];
        Self {
            backdrop: b,
            text: [0.0, 0.03, 0.02, 1.0],
            letter: [1.0, 1.0, 1.0, 0.66],
            function: [0.84, 0.90, 0.87, 0.62],
            accent: [0.0, 0.70, 0.44, 1.0],
            accent_ink: [1.0, 1.0, 1.0, 1.0],
            shadow: [0.05, 0.20, 0.15, 0.20],
        }
    }

    /// The same palette with the colour fields drifting (the app screen; the keyboard stays still).
    /// For see-through mode: no backdrop of our own, the system shows the app (blurred) instead.
    /// Pure AMOLED black: no backdrop at all, so the screen pixels can switch off.
    pub fn dark_black() -> Self {
        Self::dark().without_backdrop()
    }

    /// Colour theme (see `Settings::accent`): button colour and the colours of the aurora.
    pub fn themed(mut self, t: u8) -> Self {
        // (accent, ink on accent, two aurora colours in linear light)
        let (a, ink, c1, c2): ([f32; 3], [f32; 3], [f32; 3], [f32; 3]) = match t {
            1 => ([0.0, 0.48, 1.0], [1.0; 3], [0.0, 0.20, 1.0], [0.55, 0.62, 0.75]),
            2 => ([0.13, 0.83, 0.93], [0.0, 0.08, 0.10], [0.20, 0.04, 0.85], [0.02, 0.65, 0.85]),
            3 => ([0.36, 0.69, 0.98], [0.0, 0.06, 0.14], [0.0, 0.18, 0.90], [0.10, 0.45, 0.95]),
            4 => ([0.20, 0.86, 0.78], [0.0, 0.09, 0.08], [0.0, 0.40, 0.38], [0.03, 0.70, 0.60]),
            _ => return self,
        };
        let light = self.text[0] < 0.5;
        self.accent = if light { [a[0] * 0.82, a[1] * 0.82, a[2] * 0.82, 1.0] } else { [a[0], a[1], a[2], 1.0] };
        self.accent_ink = if light { [1.0, 1.0, 1.0, 1.0] } else { [ink[0], ink[1], ink[2], 1.0] };
        let b = &mut self.backdrop.blobs;
        b[0].0 = c1;
        b[1].0 = c2;
        b[2].0 = c1;
        b[3].0 = c2;
        self
    }

    pub fn without_backdrop(mut self) -> Self {
        self.backdrop = Backdrop { top: [0.0; 3], bottom: [0.0; 3], blobs: [([0.0; 3], 0.0); 4], dots: 0.0, streaks: 0.0, motion: 0.0 };
        self
    }

    pub fn drifting(mut self, speed: f32) -> Self {
        self.backdrop.motion = speed;
        self
    }

    pub fn mix(&self, o: &Palette, t: f32) -> Palette {
        let m = |a: [f32; 4], b: [f32; 4]| [0, 1, 2, 3].map(|i| a[i] + (b[i] - a[i]) * t);
        Palette { backdrop: self.backdrop.mix(&o.backdrop, t), text: m(self.text, o.text), letter: m(self.letter, o.letter), function: m(self.function, o.function), accent: m(self.accent, o.accent), accent_ink: m(self.accent_ink, o.accent_ink), shadow: m(self.shadow, o.shadow) }
    }

    /// Frosted glass: a flat, strongly blurred slab with a thin bright rim. The
    /// refraction is small so the backdrop is softened, never bent or warped.
    pub fn key_glass(&self, h: f32, tint: [f32; 4]) -> GlassMaterial {
        let s = crate::settings::get();
        let (frost, bend, shine) = (s.frost as f32 / 100.0, s.bend as f32 / 100.0, s.shine as f32 / 100.0);
        let radius = h * (0.10 + 0.40 * s.round as f32 / 100.0);
        if s.style == 1 {
            // frosted: heavy blur, almost no bending, thin rim
            return GlassMaterial { radius, band: h * 0.06, refraction: h * 0.03 * bend, dispersion: 0.0, blur: 0.55 + 0.45 * frost, specular: 0.5 * shine, saturation: 1.15, tint, border: 0.35, edge_shade: 0.0, adapt: 0.0, profile: Profile::Squircle, sheen: s.tone as f32 / 100.0, ..GlassMaterial::default() };
        }
        GlassMaterial { radius, band: h * (0.05 + 0.10 * bend), refraction: h * 0.10 * bend, dispersion: 0.025, blur: 0.04 + 0.30 * frost, specular: 0.9 * shine, saturation: 1.35, tint, border: 0.9, edge_shade: 0.0, adapt: 0.0, profile: Profile::Squircle, sheen: s.tone as f32 / 100.0, ..GlassMaterial::default() }
    }
}
