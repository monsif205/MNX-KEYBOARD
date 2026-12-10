// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
use crate::anim::Spring;
use crate::glass::{GlassMaterial, SceneInput};
use crate::input::{Phase, Touch};
use crate::media::video::FrameSource;
use crate::text::{Align, TextStyle};
use crate::ui::{Icon, Rect};

pub struct Player {
    pub playing: bool,
    pub time: f32,
    scrub: Option<i32>,
    chrome: Spring,
    idle: f32,
    buf: Vec<u8>,
    last: f32,
}

impl Default for Player {
    fn default() -> Self {
        Self { playing: true, time: 0.0, scrub: None, chrome: Spring::ios(1.0, 0.35, 1.0), idle: 0.0, buf: Vec::new(), last: -1.0 }
    }
}

impl Player {
    pub fn animating(&self) -> bool {
        self.playing || !self.chrome.is_settled() || self.scrub.is_some()
    }

    fn track(r: Rect, u: f32) -> Rect {
        Rect::new(r.x + 58.0 * u, r.y + r.h - 24.0 * u, r.w - 116.0 * u, 6.0 * u)
    }

    pub fn update(&mut self, touches: &[Touch], r: Rect, u: f32, dur: f32, dt: f32) {
        let tr = Self::track(r, u);
        let btn = Rect::new(r.x + 12.0 * u, r.y + r.h - 40.0 * u, 36.0 * u, 36.0 * u);
        self.idle += dt;
        for t in touches {
            if t.phase == Phase::Down && r.contains(t.x, t.y) {
                self.idle = 0.0;
                if btn.contains(t.x, t.y) {
                    self.playing = !self.playing;
                } else if tr.inset(-6.0 * u, -16.0 * u).contains(t.x, t.y) {
                    self.scrub = Some(t.id);
                }
            }
            if self.scrub == Some(t.id) {
                self.time = ((t.x - tr.x) / tr.w).clamp(0.0, 1.0) * dur;
                if t.phase == Phase::Up {
                    self.scrub = None;
                }
            }
        }
        if self.playing && self.scrub.is_none() {
            self.time = (self.time + dt) % dur;
        }
        self.chrome.set_target(if self.idle > 2.5 && self.playing { 0.0 } else { 1.0 });
        self.chrome.step(dt);
    }

    pub fn draw(&mut self, scene: &mut SceneInput, src: &mut dyn FrameSource, r: Rect, u: f32, m: &GlassMaterial) {
        if (self.time - self.last).abs() > 0.03 || self.last < 0.0 {
            src.frame_at(self.time, &mut self.buf);
            let (w, h) = src.size();
            scene.photo.set(w, h, std::mem::take(&mut self.buf));
            self.last = self.time;
        }
        let uv = scene.photo.uv();
        scene.list.image(r, 22.0 * u, crate::glass::Uv::from(uv), true, [1.0; 4]);
        let c = self.chrome.value.clamp(0.0, 1.0);
        if c < 0.02 {
            return;
        }
        let bar = Rect::new(r.x + 8.0 * u, r.y + r.h - 46.0 * u + (1.0 - c) * 40.0 * u, r.w - 16.0 * u, 40.0 * u);
        scene.list.glass(bar, &GlassMaterial { radius: 20.0 * u, band: 20.0 * u, ..*m });
        let btn = Rect::new(bar.x + 10.0 * u, bar.y + 6.0 * u, 28.0 * u, 28.0 * u);
        scene.list.icon_filled(btn.inset(5.0 * u, 5.0 * u), if self.playing { Icon::Pause } else { Icon::Play }, [1.0, 1.0, 1.0, 0.95]);
        let dur = src.duration();
        let tr = Rect::new(bar.x + 50.0 * u, bar.y + 17.0 * u, bar.w - 108.0 * u, 6.0 * u);
        scene.list.solid(tr, 3.0 * u, [1.0, 1.0, 1.0, 0.28]);
        let p = (self.time / dur).clamp(0.0, 1.0);
        scene.list.solid(Rect::new(tr.x, tr.y, tr.w * p, tr.h), 3.0 * u, [1.0, 1.0, 1.0, 0.95]);
        scene.list.solid(Rect::new(tr.x + tr.w * p - 6.0 * u, tr.y - 3.0 * u, 12.0 * u, 12.0 * u), 6.0 * u, [1.0; 4]);
        let s = self.time as u32;
        let txt = format!("{}:{:02}", s / 60, s % 60);
        scene.label(Rect::new(bar.x + bar.w - 54.0 * u, bar.y + 10.0 * u, 46.0 * u, 20.0 * u), TextStyle::new(13.0 * u, [1.0, 1.0, 1.0, 0.9]).align(Align::Right), &txt);
    }
}
