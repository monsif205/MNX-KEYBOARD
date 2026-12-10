// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Navigation stack with the iOS push/pop slide: the new page comes in from
//! the right while the one below slides a third of the way left and dims.
//! A swipe from the left edge drags the top page back; release past half
//! or with speed pops it. `pop` is what GlassApp::back should call.

use crate::anim::Spring;
use crate::input::{Phase, Touch};

const EDGE: f32 = 0.06;
const PARALLAX: f32 = 0.3;

pub struct Navigator {
    depth: usize,
    pos: Spring,
    drag: Option<(i32, f32, f32, f32)>,
}

impl Default for Navigator {
    fn default() -> Self {
        Self { depth: 0, pos: Spring::ios(0.0, 0.42, 0.92), drag: None }
    }
}

impl Navigator {
    pub fn depth(&self) -> usize {
        self.depth
    }

    pub fn push(&mut self) {
        self.depth += 1;
        self.pos.set_target(self.depth as f32);
    }

    pub fn pop(&mut self) -> bool {
        if self.depth == 0 {
            return false;
        }
        self.depth -= 1;
        self.pos.set_target(self.depth as f32);
        true
    }

    pub fn animating(&self) -> bool {
        self.drag.is_some() || (self.pos.value - self.depth as f32).abs() > 0.001 || self.pos.velocity.abs() > 0.01
    }

    /// Returns true while an edge swipe owns the touches.
    pub fn update(&mut self, touches: &[Touch], width: f32, dt: f32) -> bool {
        for t in touches {
            match (t.phase, self.drag) {
                (Phase::Down, None) if self.depth > 0 && t.x < width * EDGE => self.drag = Some((t.id, t.x, t.x, 0.0)),
                (Phase::Move, Some((id, x0, last, v))) if id == t.id => {
                    let vel = if dt > 0.0 { (t.x - last) / dt } else { v };
                    self.drag = Some((id, x0, t.x, v + (vel - v) * 0.4));
                    let p = ((t.x - x0) / width).clamp(0.0, 1.0);
                    self.pos.value = self.depth as f32 - p;
                    self.pos.velocity = 0.0;
                }
                (Phase::Up, Some((id, x0, _, v))) if id == t.id => {
                    self.drag = None;
                    let p = (t.x - x0) / width;
                    self.pos.velocity = -v / width;
                    if p > 0.5 || v > width * 0.8 {
                        self.pop();
                    } else {
                        self.pos.set_target(self.depth as f32);
                    }
                }
                _ => {}
            }
        }
        if self.drag.is_none() {
            self.pos.step(dt);
        }
        self.drag.is_some()
    }

    /// Horizontal offset of page `level` (0 = root) or None when off screen.
    pub fn offset(&self, level: usize, width: f32) -> Option<f32> {
        let d = level as f32 - self.pos.value;
        if d >= 1.0 || d <= -1.0 - PARALLAX {
            return None;
        }
        Some(if d >= 0.0 { d * width } else { d.max(-1.0) * width * PARALLAX })
    }

    /// Shadow darkening over page `level` while a page above covers it.
    pub fn dim(&self, level: usize) -> f32 {
        let d = (self.pos.value - level as f32).clamp(0.0, 1.0);
        d * 0.35
    }
}
