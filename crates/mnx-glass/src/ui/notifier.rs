// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
use crate::anim::Spring;
use crate::glass::{GlassMaterial, SceneInput};
use crate::input::{Phase, Touch};
use crate::text::TextStyle;
use crate::ui::{Icon, Rect};
use std::collections::VecDeque;

pub struct Note {
    pub icon: Icon,
    pub color: [f32; 4],
    pub title: String,
    pub body: String,
}

const SHOW: f32 = 3.6;

pub struct Notifier {
    queue: VecDeque<Note>,
    cur: Option<Note>,
    y: Spring,
    life: f32,
    drag: Option<(i32, f32, f32)>,
    out: bool,
}

impl Default for Notifier {
    fn default() -> Self {
        Self { queue: VecDeque::new(), cur: None, y: Spring::ios(-1.0, 0.45, 0.78), life: 0.0, drag: None, out: false }
    }
}

impl Notifier {
    pub fn push(&mut self, n: Note) {
        if self.queue.len() < 6 {
            self.queue.push_back(n);
        }
    }

    pub fn animating(&self) -> bool {
        self.cur.is_some() || !self.queue.is_empty()
    }

    pub fn rect(&self, w: f32, u: f32) -> Rect {
        Rect::new(10.0 * u, self.y.value * 112.0 * u + 36.0 * u, w - 20.0 * u, 70.0 * u)
    }

    pub fn update(&mut self, touches: &[Touch], w: f32, u: f32, dt: f32) {
        if self.cur.is_none() {
            let Some(n) = self.queue.pop_front() else { return };
            self.cur = Some(n);
            self.y = Spring::ios(-1.0, 0.45, 0.78);
            self.y.set_target(0.0);
            self.life = 0.0;
            self.out = false;
        }
        let r = self.rect(w, u);
        for t in touches {
            match (t.phase, self.drag) {
                (Phase::Down, None) if r.contains(t.x, t.y) => self.drag = Some((t.id, t.y, 0.0)),
                (Phase::Move, Some((id, last, d))) if id == t.id => {
                    let nd = (d + t.y - last).min(8.0 * u);
                    self.y.value = nd / (112.0 * u);
                    self.y.velocity = 0.0;
                    self.drag = Some((id, t.y, nd));
                }
                (Phase::Up, Some((id, _, d))) if id == t.id => {
                    self.drag = None;
                    if d < -14.0 * u {
                        self.dismiss();
                    }
                }
                _ => {}
            }
        }
        if self.drag.is_none() {
            self.y.step(dt);
            self.life += dt;
            if self.life > SHOW && !self.out {
                self.dismiss();
            }
        }
        if self.out && self.y.value < -0.97 {
            self.cur = None;
        }
    }

    fn dismiss(&mut self) {
        self.out = true;
        self.y.set_target(-1.1);
    }

    pub fn draw(&self, scene: &mut SceneInput, w: f32, u: f32, m: &GlassMaterial, ink: [f32; 4], dim: [f32; 4]) {
        let Some(n) = &self.cur else { return };
        let r = self.rect(w, u);
        scene.list.glass_shadow(r, 26.0 * u, 22.0 * u, (0.0, 10.0 * u), 0.45, 0.7);
        scene.list.glass(r, &GlassMaterial { radius: 26.0 * u, band: 26.0 * u, blur: m.blur.max(0.55), ..*m });
        let b = 40.0 * u;
        let badge = Rect::new(r.x + 14.0 * u, r.y + (r.h - b) * 0.5, b, b);
        scene.list.solid(badge, 10.0 * u, n.color);
        scene.list.icon_filled(badge.inset(8.0 * u, 8.0 * u), n.icon, [1.0, 1.0, 1.0, 1.0]);
        let tx = badge.x + b + 12.0 * u;
        let tw = r.w - (tx - r.x) - 14.0 * u;
        scene.label(Rect::new(tx, r.y + 12.0 * u, tw, 22.0 * u), TextStyle::new(16.0 * u, ink), &n.title);
        scene.label(Rect::new(tx, r.y + 36.0 * u, tw, 22.0 * u), TextStyle::new(14.0 * u, dim), &n.body);
    }
}
