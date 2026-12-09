// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Long press lens: hold a finger still for a moment and a clear magnifying
//! lens pops out above it, follows the finger, and shrinks away on release.

use crate::anim::{Jelly, Spring};
use crate::input::{Phase, Touch};
use crate::ui::list::DrawList;
use crate::ui::magnifier::draw_lens;
use crate::ui::rect::Rect;

pub struct PressLens {
    id: Option<i32>,
    origin: (f32, f32),
    cur: (f32, f32),
    age: f32,
    active: bool,
    grow: Spring,
    jelly: Jelly,
    /// Seconds a finger must stay still before the lens opens.
    pub delay: f32,
    pub zoom: f32,
}

impl Default for PressLens {
    fn default() -> Self {
        Self { id: None, origin: (0.0, 0.0), cur: (0.0, 0.0), age: 0.0, active: false, grow: Spring::jelly(0.0), jelly: Jelly::default(), delay: 0.38, zoom: 0.42 }
    }
}

impl PressLens {
    fn size(u: f32) -> f32 {
        112.0 * u
    }

    fn center(&self, u: f32) -> (f32, f32) {
        (self.cur.0, self.cur.1 - Self::size(u) * 0.85)
    }

    pub fn is_open(&self) -> bool {
        self.active
    }

    pub fn animating(&self) -> bool {
        self.id.is_some() || self.active || !self.grow.is_settled() || self.jelly.animating()
    }

    /// 0..1 how open the lens is (drive live glass effects with it).
    pub fn amount(&self) -> f32 {
        self.grow.value.clamp(0.0, 1.0)
    }

    pub fn update(&mut self, touches: &[Touch], u: f32, dt: f32) {
        for t in touches {
            match (t.phase, self.id) {
                (Phase::Down, None) => {
                    self.id = Some(t.id);
                    self.origin = (t.x, t.y);
                    self.cur = (t.x, t.y);
                    self.age = 0.0;
                }
                (Phase::Move, Some(id)) if id == t.id => {
                    self.cur = (t.x, t.y);
                    if !self.active && (t.x - self.origin.0).hypot(t.y - self.origin.1) > 12.0 * u {
                        self.id = None;
                    }
                }
                (Phase::Up, Some(id)) if id == t.id => {
                    self.id = None;
                    self.active = false;
                }
                _ => {}
            }
        }
        if self.id.is_some() && !self.active {
            self.age += dt;
            if self.age >= self.delay {
                self.active = true;
                self.jelly.poke(7.0);
            }
        }
        let c = self.center(u);
        let d = Self::size(u);
        self.jelly.update(Rect::new(c.0 - d * 0.5, c.1 - d * 0.5, d, d), false, dt);
        self.grow.set_target(if self.active { 1.0 } else { 0.0 });
        self.grow.step(dt);
    }

    pub fn draw(&self, list: &mut DrawList, u: f32) {
        let k = self.grow.value;
        if k < 0.03 {
            return;
        }
        let c = self.center(u);
        let d = Self::size(u) * k;
        let r = self.jelly.apply(Rect::new(c.0 - d * 0.5, c.1 - d * 0.5, d, d));
        draw_lens(list, u, r, self.zoom);
    }
}
