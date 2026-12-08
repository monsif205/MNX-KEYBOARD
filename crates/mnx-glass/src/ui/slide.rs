// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Slide to act: a dark track with a glass thumb carrying an arrow. Drag the
//! thumb to the end to trigger; let go early and it springs back.

use crate::anim::{Jelly, Spring};
use crate::glass::{GlassMaterial, Profile};
use crate::input::{Phase, Touch};
use crate::ui::icon::Icon;
use crate::ui::list::DrawList;
use crate::ui::rect::Rect;

pub struct SlideToAct {
    pos: Spring,
    grab: Option<(i32, f32)>,
    jelly: Jelly,
}

impl Default for SlideToAct {
    fn default() -> Self {
        Self { pos: Spring::snappy(0.0), grab: None, jelly: Jelly::default() }
    }
}

impl SlideToAct {
    fn thumb(track: Rect, p: f32) -> Rect {
        let pad = track.h * 0.09;
        let w = track.h * 1.55;
        let h = track.h - pad * 2.0;
        Rect::new(track.x + pad + (track.w - w - pad * 2.0) * p, track.y + pad, w, h)
    }

    pub fn animating(&self) -> bool {
        self.grab.is_some() || !self.pos.is_settled() || self.jelly.animating()
    }

    /// True on the frame the thumb is released at the end.
    pub fn update(&mut self, touches: &[Touch], track: Rect, dt: f32) -> bool {
        let mut done = false;
        let span = (track.w - track.h * 1.55 - track.h * 0.18).max(1.0);
        for t in touches {
            match (t.phase, self.grab) {
                (Phase::Down, None) if Self::thumb(track, self.pos.value).contains(t.x, t.y) => {
                    self.grab = Some((t.id, t.x - self.pos.value * span));
                }
                (Phase::Move, Some((id, off))) if id == t.id => {
                    self.pos.value = ((t.x - off) / span).clamp(0.0, 1.0);
                    self.pos.velocity = 0.0;
                }
                (Phase::Up, Some((id, _))) if id == t.id => {
                    self.grab = None;
                    done = self.pos.value > 0.88;
                    self.jelly.poke(6.0);
                }
                _ => {}
            }
        }
        if self.grab.is_none() {
            self.pos.set_target(0.0);
            self.pos.step(dt);
        }
        self.jelly.update(Self::thumb(track, self.pos.value), self.grab.is_some(), dt);
        done
    }

    pub fn draw(&self, list: &mut DrawList, track: Rect, u: f32) {
        let tm = GlassMaterial {
            radius: track.h * 0.5,
            band: track.h * 0.5,
            refraction: 8.0 * u,
            blur: 0.0,
            tint: [0.0, 0.0, 0.0, 0.92],
            saturation: 1.0,
            specular: 0.5,
            border: 0.0,
            edge_shade: 0.0,
            adapt: 0.0,
            sheen: 0.0,
            profile: Profile::Convex,
            ..GlassMaterial::default()
        };
        list.shadow(track.offset(0.0, 8.0 * u), track.h * 0.5, 16.0 * u, 16.0 * u, [0.0, 0.0, 0.0, 0.5]);
        list.glass(track, &tm);
        let th = self.jelly.apply(Self::thumb(track, self.pos.value));
        let rad = th.h * 0.5;
        let m = GlassMaterial {
            radius: rad,
            band: rad * 0.5,
            refraction: rad * 0.5,
            blur: 0.0,
            dispersion: 0.8,
            specular: 2.0,
            tint: [0.10, 0.10, 0.11, 0.78],
            saturation: 1.0,
            border: 0.5,
            edge_shade: 0.0,
            adapt: 0.0,
            sheen: 0.0,
            profile: Profile::Squircle,
            ..GlassMaterial::default()
        };
        list.glass(th, &m);
        let a = th.h * 0.5;
        list.icon(Rect::new(th.x + (th.w - a) * 0.5, th.y + (th.h - a) * 0.5, a, a), Icon::Arrow, [0.62, 0.62, 0.66, 1.0]);
    }
}
