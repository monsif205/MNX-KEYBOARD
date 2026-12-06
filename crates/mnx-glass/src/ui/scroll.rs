// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Scroll: vertical scrolling with iOS feel. Follows the finger, keeps
//! momentum after release, rubber-bands past the ends and springs back.
//! A touch that barely moves is reported as a tap on the content.

use crate::input::{Phase, Touch};
use crate::ui::rect::Rect;

pub struct Scroll {
    /// Content offset in pixels (0 = top).
    pub offset: f32,
    vel: f32,
    drag: Option<(i32, f32, f32)>,
    moved: f32,
    clock: f32,
}

impl Default for Scroll {
    fn default() -> Self {
        Self { offset: 0.0, vel: 0.0, drag: None, moved: 0.0, clock: 0.0 }
    }
}

/// Velocity decay per second while coasting (iOS normal rate ~0.998 per ms).
const DECAY: f32 = 2.0;
const BAND: f32 = 0.55;

/// How much of a finger move applies when already `over` past an end: the
/// derivative of iOS's rubber band curve, so pulling gets steadily harder.
fn resistance(over: f32, dim: f32) -> f32 {
    let x = over * BAND / dim.max(1.0) + 1.0;
    BAND / (x * x)
}

impl Scroll {
    pub fn max_offset(content_h: f32, view: Rect) -> f32 {
        (content_h - view.h).max(0.0)
    }

    pub fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// Moving fast enough that a touch should stop it rather than tap.
    pub fn is_coasting(&self) -> bool {
        self.vel.abs() > 30.0
    }

    /// Returns a tap position (screen space) when a touch ends without scrolling.
    pub fn update(&mut self, touches: &[Touch], view: Rect, content_h: f32, dt: f32, slop: f32) -> Option<(f32, f32)> {
        self.clock += dt;
        let max = Self::max_offset(content_h, view);
        let mut tap = None;
        for t in touches {
            match (t.phase, self.drag) {
                (Phase::Down, None) if view.contains(t.x, t.y) => {
                    self.moved = if self.is_coasting() { slop } else { 0.0 };
                    self.vel = 0.0;
                    self.drag = Some((t.id, t.y, self.clock));
                }
                (Phase::Move, Some((id, last, at))) if id == t.id => {
                    let dy = last - t.y;
                    self.moved += dy.abs();
                    let over = if self.offset < 0.0 { -self.offset } else { (self.offset - max).max(0.0) };
                    self.offset += dy * resistance(over, view.h);
                    let step = (self.clock - at).max(1e-3);
                    let v = dy / step;
                    self.vel = self.vel * 0.3 + v * 0.7;
                    self.drag = Some((id, t.y, self.clock));
                }
                (Phase::Up, Some((id, _, at))) if id == t.id => {
                    if self.moved < slop {
                        tap = Some((t.x, t.y));
                    }
                    if self.clock - at > 0.08 {
                        self.vel = 0.0;
                    }
                    self.drag = None;
                }
                _ => {}
            }
        }
        if self.drag.is_none() {
            self.coast(max, dt);
        }
        tap
    }

    fn coast(&mut self, max: f32, dt: f32) {
        let mut left = dt.min(0.05);
        while left > 0.0 {
            let h = left.min(1.0 / 240.0);
            left -= h;
            let over = if self.offset < 0.0 { self.offset } else if self.offset > max { self.offset - max } else { 0.0 };
            if over != 0.0 {
                let (k, c) = (180.0, 2.0 * 180.0f32.sqrt());
                self.vel += (-k * over - c * self.vel) * h;
            } else {
                self.vel *= (-DECAY * h).exp();
            }
            self.offset += self.vel * h;
        }
        if self.vel.abs() < 2.0 && self.offset >= 0.0 && self.offset <= max {
            self.vel = 0.0;
        }
    }

    pub fn is_settled(&self, content_h: f32, view: Rect) -> bool {
        self.drag.is_none() && self.vel == 0.0 && self.offset >= 0.0 && self.offset <= Self::max_offset(content_h, view)
    }
}
