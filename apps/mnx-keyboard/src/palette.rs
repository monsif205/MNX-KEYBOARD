//! Keyboard colours for Dark and Light. Quiet backdrop (no streaks, no drift)
//! so the keys stay readable and an idle keyboard costs nothing.

use mnx_glass::glass::{Backdrop, GlassMaterial};

#[derive(Clone, Copy)]
pub struct Palette {
    pub backdrop: Backdrop,
    pub text: [f32; 4],
    pub letter: [f32; 4],
    pub function: [f32; 4],
    pub accent: [f32; 4],
    pub shadow: [f32; 4],
}

fn quiet(mut b: Backdrop) -> Backdrop {
    b.streaks = 0.0;
    b.motion = 0.0;
    b.dots = 0.0;
    b
}

impl Palette {
    pub fn dark() -> Self {
        let mut b = quiet(Backdrop::dark());
        b.top = [0.045, 0.050, 0.075];
        b.bottom = [0.075, 0.070, 0.110];
        Self {
            backdrop: b,
            text: [1.0, 1.0, 1.0, 0.96],
            letter: [0.01, 0.01, 0.02, 0.52],
            function: [0.10, 0.10, 0.14, 0.60],
            accent: [0.20, 0.52, 1.0, 1.0],
            shadow: [0.0, 0.0, 0.0, 0.40],
        }
    }

    pub fn light() -> Self {
        let mut b = quiet(Backdrop::light());
        b.top = [0.86, 0.89, 0.98];
        b.bottom = [0.95, 0.88, 0.94];
        b.blobs = [([1.0, 0.60, 0.50], 0.95), ([0.48, 0.66, 1.0], 0.95), ([0.50, 0.90, 0.72], 0.85), ([0.78, 0.58, 1.0], 0.85)];
        Self {
            backdrop: b,
            text: [0.0, 0.0, 0.03, 1.0],
            letter: [1.0, 1.0, 1.0, 0.64],
            function: [0.86, 0.88, 0.93, 0.62],
            accent: [0.0, 0.48, 1.0, 1.0],
            shadow: [0.10, 0.12, 0.30, 0.20],
        }
    }

    pub fn mix(&self, o: &Palette, t: f32) -> Palette {
        let m = |a: [f32; 4], b: [f32; 4]| [0, 1, 2, 3].map(|i| a[i] + (b[i] - a[i]) * t);
        Palette { backdrop: self.backdrop.mix(&o.backdrop, t), text: m(self.text, o.text), letter: m(self.letter, o.letter), function: m(self.function, o.function), accent: m(self.accent, o.accent), shadow: m(self.shadow, o.shadow) }
    }

    /// Glass of one key: light frost, short bent rim, soft highlight.
    pub fn key_glass(&self, h: f32, tint: [f32; 4]) -> GlassMaterial {
        GlassMaterial { radius: h * 0.24, band: h * 0.22, refraction: h * 0.22, blur: 0.5, specular: 0.9, saturation: 1.3, tint, adapt: 0.0, ..GlassMaterial::default() }
    }
}
