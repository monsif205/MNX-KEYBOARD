// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Toggle switch. The knob turns into a glass lens while held, like iOS 26,
//! and slides on a spring; dragging across flips it too.

use crate::anim::Spring;
use crate::glass::material::GlassMaterial;
use crate::input::{Phase, Touch};
use crate::ui::list::DrawList;
use crate::ui::rect::Rect;

pub struct Toggle {
    pub on: bool,
    grab: Option<(i32, f32)>,
    pos: Spring,
    hold: Spring,
}

impl Toggle {
    pub fn new(on: bool) -> Self {
        let v = if on { 1.0 } else { 0.0 };
        Self { on, grab: None, pos: Spring::jelly(v), hold: Spring::snappy(0.0) }
    }

    /// Track rect of a toggle sitting at the right edge of `row`.
    pub fn track(row: Rect, u: f32) -> Rect {
        let (w, h) = (52.0 * u, 32.0 * u);
        Rect::new(row.x + row.w - w, row.y + (row.h - h) * 0.5, w, h)
    }

    /// Returns true when the value flips.
    pub fn update(&mut self, touches: &[Touch], row: Rect, u: f32, dt: f32) -> bool {
        let tr = Self::track(row, u);
        let before = self.on;
        for t in touches {
            match (t.phase, self.grab) {
                (Phase::Down, None) if tr.inset(-8.0 * u, -8.0 * u).contains(t.x, t.y) => self.grab = Some((t.id, t.x)),
                (Phase::Move, Some((id, x0))) if id == t.id && (t.x - x0).abs() > 10.0 * u => self.on = t.x > tr.x + tr.w * 0.5,
                (Phase::Up, Some((id, x0))) if id == t.id => {
                    if (t.x - x0).abs() <= 10.0 * u {
                        self.on = !self.on;
                    }
                    self.grab = None;
                }
                _ => {}
            }
        }
        self.pos.set_target(if self.on { 1.0 } else { 0.0 });
        self.pos.step(dt);
        self.hold.set_target(if self.grab.is_some() { 1.0 } else { 0.0 });
        self.hold.step(dt);
        self.on != before
    }

    pub fn draw(&self, list: &mut DrawList, row: Rect, u: f32, accent: [f32; 4], glass: &GlassMaterial) {
        let tr = Self::track(row, u);
        let p = self.pos.value.clamp(-0.1, 1.1);
        let off = [1.0, 1.0, 1.0, 0.18];
        let mix = |a: f32, b: f32| a + (b - a) * p.clamp(0.0, 1.0);
        let color = [mix(off[0], accent[0]), mix(off[1], accent[1]), mix(off[2], accent[2]), mix(off[3], 0.95)];
        list.solid(tr, tr.h * 0.5, color);

        let hold = self.hold.value;
        let kh = tr.h - 4.0 * u + hold * 12.0 * u;
        let kw = kh * (1.0 + 0.35 * hold) + 4.0 * u * hold;
        let travel = tr.w - 4.0 * u - (tr.h - 4.0 * u);
        let cx = tr.x + 2.0 * u + (tr.h - 4.0 * u) * 0.5 + travel * p;
        let k = Rect::new(cx - kw * 0.5, tr.y + tr.h * 0.5 - kh * 0.5, kw, kh);
        list.shadow(k.offset(0.0, 2.0 * u), kh * 0.5, 5.0 * u, kh * 0.3, [0.0, 0.0, 0.0, 0.30 * (1.0 - hold * 0.5)]);
        if hold > 0.02 {
            let m = GlassMaterial { radius: kh * 0.5, band: kh * 0.5, refraction: kh * 0.5, blur: 0.0, tint: [1.0, 1.0, 1.0, 0.08], ..*glass };
            list.glass(k, &m);
        }
        let a = 1.0 - hold.clamp(0.0, 1.0);
        if a > 0.01 {
            list.solid(k, kh * 0.5, [1.0, 1.0, 1.0, a]);
        }
    }
}
