// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Magnifier lens: a clear glass disc you drag over content. It magnifies,
//! bends the text at its rim, wobbles like jelly with its speed and swells
//! while held.

use crate::anim::{Jelly, Spring};
use crate::glass::{GlassMaterial, Profile};
use crate::input::{Phase, Touch};
use crate::ui::list::DrawList;
use crate::ui::rect::Rect;

pub struct Magnifier {
    pos: Option<(f32, f32)>,
    grab: Option<(i32, f32, f32)>,
    jelly: Jelly,
    swell: Spring,
    /// Magnification at the centre, 0..0.9.
    pub zoom: f32,
}

impl Default for Magnifier {
    fn default() -> Self {
        Self { pos: None, grab: None, jelly: Jelly::default(), swell: Spring::snappy(1.0), zoom: 0.38 }
    }
}

impl Magnifier {
    fn size(u: f32) -> f32 {
        120.0 * u
    }

    pub fn rect(&self, u: f32, home: (f32, f32)) -> Rect {
        let (x, y) = self.pos.unwrap_or(home);
        let d = Self::size(u);
        Rect::new(x - d * 0.5, y - d * 0.5, d, d)
    }

    pub fn is_grabbed(&self) -> bool {
        self.grab.is_some()
    }

    pub fn animating(&self) -> bool {
        self.grab.is_some() || self.jelly.animating() || !self.swell.is_settled()
    }

    /// `home` is the centre when never moved; `bounds` clamps the centre.
    pub fn update(&mut self, touches: &[Touch], u: f32, home: (f32, f32), bounds: Rect, dt: f32) {
        let r = self.rect(u, home);
        let c = (r.x + r.w * 0.5, r.y + r.h * 0.5);
        for t in touches {
            match (t.phase, self.grab) {
                (Phase::Down, None) if (t.x - c.0).hypot(t.y - c.1) <= r.w * 0.5 => self.grab = Some((t.id, t.x - c.0, t.y - c.1)),
                (Phase::Move, Some((id, ox, oy))) if id == t.id => {
                    self.pos = Some(((t.x - ox).clamp(bounds.x, bounds.x + bounds.w), (t.y - oy).clamp(bounds.y, bounds.y + bounds.h)));
                }
                (Phase::Up, Some((id, _, _))) if id == t.id => {
                    self.grab = None;
                    self.jelly.poke(5.0);
                }
                _ => {}
            }
        }
        self.jelly.update(self.rect(u, home), self.grab.is_some(), dt);
        self.swell.set_target(if self.grab.is_some() { 1.12 } else { 1.0 });
        self.swell.step(dt);
    }

    pub fn draw(&self, list: &mut DrawList, u: f32, home: (f32, f32)) {
        let base = self.rect(u, home);
        let k = self.swell.value;
        let sw = Rect::new(base.x - base.w * (k - 1.0) * 0.5, base.y - base.h * (k - 1.0) * 0.5, base.w * k, base.h * k);
        let r = self.jelly.apply(sw);
        draw_lens(list, u, r, self.zoom);
    }
}

/// The clear magnifying lens look, in `r` (a circle or squashed circle).
pub fn draw_lens(list: &mut DrawList, u: f32, r: Rect, zoom: f32) {
    {
        let rad = r.w.min(r.h) * 0.5;
        list.glass_shadow(r, rad, 26.0 * u, (0.0, 16.0 * u), 0.55, 1.0);
        let m = GlassMaterial {
            radius: rad,
            band: rad * 0.55,
            refraction: rad * 0.95,
            zoom,
            blur: 0.0,
            dispersion: 0.55,
            specular: 1.7,
            saturation: 1.1,
            tint: [1.0, 1.0, 1.0, 0.02],
            border: 0.35,
            edge_shade: 0.25,
            adapt: 0.0,
            sheen: 0.0,
            ior: 1.55,
            profile: Profile::Circle,
            ..GlassMaterial::default()
        };
        list.glass(r, &m);
    }
}
