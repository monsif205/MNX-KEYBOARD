// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Bottom sheet: a frosted glass panel that rises on a spring, follows the
//! finger on its grabber and settles at the nearest detent or closes on a flick.

use crate::anim::Spring;
use crate::input::{Phase, Touch};
use crate::ui::list::DrawList;
use crate::ui::rect::Rect;
use crate::ui::theme::Theme;

pub struct Sheet {
    /// 0 closed .. 1 fully open.
    open: Spring,
    drag: Option<(i32, f32, f32)>,
    last_y: f32,
    vel: f32,
    pub detents: [f32; 2],
}

impl Default for Sheet {
    fn default() -> Self {
        Self { open: Spring::new(0.0, 300.0, 26.0), drag: None, last_y: 0.0, vel: 0.0, detents: [0.5, 1.0] }
    }
}

impl Sheet {
    pub fn is_open(&self) -> bool {
        self.open.target > 0.0 || self.open.value > 0.01
    }

    pub fn present(&mut self) {
        self.open.set_target(self.detents[0]);
    }

    /// Dismisses if open; true when it was.
    pub fn close(&mut self) -> bool {
        let open = self.is_open();
        self.dismiss();
        open
    }

    pub fn dismiss(&mut self) {
        self.open.set_target(0.0);
    }

    /// Sheet rect inside `screen`, `max_h` tall when fully open.
    pub fn rect(&self, screen: Rect, max_h: f32) -> Rect {
        let h = max_h * self.open.value.max(0.0);
        Rect::new(screen.x, screen.y + screen.h - h, screen.w, max_h + 40.0)
    }

    /// Returns true while it consumes touches (so content below ignores them).
    pub fn update(&mut self, touches: &[Touch], screen: Rect, max_h: f32, dt: f32) -> bool {
        let r = self.rect(screen, max_h);
        let grab = Rect::new(r.x, r.y, r.w, 48.0 * (max_h / 400.0).max(1.0));
        let mut consumed = false;
        for t in touches {
            match (t.phase, self.drag) {
                (Phase::Down, None) if self.is_open() && grab.contains(t.x, t.y) => {
                    self.drag = Some((t.id, t.y, self.open.value));
                    self.last_y = t.y;
                    self.vel = 0.0;
                }
                (Phase::Move, Some((id, y0, v0))) if id == t.id => {
                    let v = v0 + (y0 - t.y) / max_h;
                    let over = (v - 1.0).max(0.0);
                    self.open.value = v.min(1.0) + over / (1.0 + over * 6.0);
                    self.open.velocity = 0.0;
                    if dt > 0.0 {
                        self.vel = (self.last_y - t.y) / max_h / dt;
                    }
                    self.last_y = t.y;
                }
                (Phase::Up, Some((id, _, _))) if id == t.id => {
                    self.drag = None;
                    self.open.velocity = self.vel;
                    let projected = self.open.value + self.vel * 0.18;
                    let target = if projected < self.detents[0] * 0.5 {
                        0.0
                    } else if (projected - self.detents[0]).abs() < (projected - self.detents[1]).abs() {
                        self.detents[0]
                    } else {
                        self.detents[1]
                    };
                    self.open.set_target(target);
                }
                _ => {}
            }
            consumed |= self.is_open() && r.contains(t.x, t.y);
        }
        if self.drag.is_none() {
            self.open.step(dt);
        }
        consumed || self.drag.is_some()
    }

    /// Draws the sheet body and returns the content rect below the grabber.
    pub fn draw(&self, list: &mut DrawList, screen: Rect, max_h: f32, theme: &Theme) -> Rect {
        let u = theme.u;
        let r = self.rect(screen, max_h);
        let dim = (self.open.value / self.detents[1]).clamp(0.0, 1.0) * 0.35;
        list.solid(screen, 0.0, [0.0, 0.0, 0.0, dim]);
        let rad = 34.0 * u;
        list.shadow(r.offset(0.0, -4.0 * u), rad, 22.0 * u, 20.0 * u, theme.shadow);
        list.glass(r, &crate::glass::GlassMaterial { radius: rad, band: 28.0 * u, ..theme.chrome });
        let g = Rect::new(r.x + r.w * 0.5 - 20.0 * u, r.y + 8.0 * u, 40.0 * u, 5.0 * u);
        list.solid(g, g.h * 0.5, [1.0, 1.0, 1.0, 0.45]);
        Rect::new(r.x + 20.0 * u, r.y + 26.0 * u, r.w - 40.0 * u, max_h - 46.0 * u)
    }
}
