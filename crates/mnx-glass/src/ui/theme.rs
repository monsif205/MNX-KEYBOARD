// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Theme: one place for the look every widget shares, so an app restyles all
//! of them by changing a single value.

use crate::glass::material::GlassMaterial;

#[derive(Clone, Copy, Debug)]
pub struct Theme {
    /// Glass for content shapes: cards, drops, lenses.
    pub glass: GlassMaterial,
    /// Glass for surfaces that carry text: bars, panels, sheets, menus.
    pub chrome: GlassMaterial,
    pub accent: [f32; 4],
    pub text: [f32; 4],
    pub text_dim: [f32; 4],
    pub shadow: [f32; 4],
    /// Layout unit in pixels (screen width / 360).
    pub u: f32,
}

impl Theme {
    pub fn new(u: f32) -> Self {
        let glass = GlassMaterial::default();
        Self::from_glass(glass, u)
    }

    /// Derives the chrome material and colours from a content material.
    pub fn from_glass(glass: GlassMaterial, u: f32) -> Self {
        let chrome = GlassMaterial { zoom: 0.0, refraction: glass.refraction.min(60.0 * u), adapt: glass.adapt.max(0.6), ..glass.frosted() };
        Self {
            glass,
            chrome,
            accent: [0.35, 0.85, 0.55, 1.0],
            text: [1.0, 1.0, 1.0, 0.94],
            text_dim: [0.88, 0.90, 1.0, 0.66],
            shadow: [0.0, 0.0, 0.0, 0.42],
            u,
        }
    }

    /// Lens glass for a pill of height `h`: clear, strongly bent, tinted by the accent.
    pub fn lens(&self, h: f32) -> GlassMaterial {
        GlassMaterial {
            radius: h * 0.5,
            band: h * 0.5,
            refraction: h * 0.55,
            blur: 0.0,
            adapt: 0.0,
            tint: [self.accent[0], self.accent[1], self.accent[2], 0.14],
            ..self.glass
        }
    }
}
