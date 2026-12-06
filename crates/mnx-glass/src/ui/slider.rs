// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Slider: labeled value with glass knob, dragged by one touch.

use crate::anim::Spring;
use crate::glass::material::GlassMaterial;
use crate::input::{Phase, Touch};
use crate::ui::list::DrawList;
use crate::ui::rect::Rect;
use crate::ui::textbuf::TextBuf;
use std::fmt::Write;

pub struct Slider {
    pub label: &'static str,
    pub min: f32,
    pub max: f32,
    pub value: f32,
    pub decimals: usize,
    grab: Option<i32>,
    knob: Spring,
}

impl Slider {
    pub fn new(label: &'static str, min: f32, max: f32, value: f32, decimals: usize) -> Self {
        Self { label, min, max, value: value.clamp(min, max), decimals, grab: None, knob: Spring::snappy(1.0) }
    }

    pub fn fraction(&self) -> f32 {
        ((self.value - self.min) / (self.max - self.min)).clamp(0.0, 1.0)
    }

    pub fn is_dragging(&self) -> bool {
        self.grab.is_some()
    }

    /// Track geometry inside a row `area`; `u` is the layout unit.
    pub fn track(area: Rect, u: f32) -> Rect {
        Rect::new(area.x + 2.0 * u, area.y + area.h - 10.0 * u, area.w - 4.0 * u, 4.0 * u)
    }

    /// Returns true if the value changed. `dt` drives the knob spring.
    pub fn update(&mut self, touches: &[Touch], area: Rect, u: f32, dt: f32) -> bool {
        let track = Self::track(area, u);
        let before = self.value;
        for t in touches {
            match t.phase {
                Phase::Down if self.grab.is_none() && area.contains(t.x, t.y) => {
                    self.grab = Some(t.id);
                    self.set_from_x(t.x, track);
                }
                Phase::Move if self.grab == Some(t.id) => self.set_from_x(t.x, track),
                Phase::Up if self.grab == Some(t.id) => self.grab = None,
                _ => {}
            }
        }
        self.knob.set_target(if self.grab.is_some() { 1.45 } else { 1.0 });
        self.knob.step(dt);
        self.value != before
    }

    fn set_from_x(&mut self, x: f32, track: Rect) {
        let f = ((x - track.x) / track.w).clamp(0.0, 1.0);
        self.value = self.min + f * (self.max - self.min);
    }

    pub fn draw(&self, list: &mut DrawList, area: Rect, u: f32, accent: [f32; 4], knob: &GlassMaterial) {
        let s = 1.3 * u;
        let label_color = [0.92, 0.94, 1.0, 0.92];
        list.text(area.x + 2.0 * u, area.y + 2.0 * u, s, label_color, self.label);
        let mut value = TextBuf::default();
        let _ = write!(value, "{:.*}", self.decimals, self.value);
        let vw = DrawList::text_width(s, value.as_str());
        list.text(area.x + area.w - 2.0 * u - vw, area.y + 2.0 * u, s, accent, value.as_str());

        let track = Self::track(area, u);
        list.solid(track, track.h * 0.5, [1.0, 1.0, 1.0, 0.16]);
        let fill = Rect::new(track.x, track.y, track.w * self.fraction(), track.h);
        list.solid(fill, track.h * 0.5, accent);

        let d = 16.0 * u * self.knob.value;
        let cx = track.x + track.w * self.fraction();
        let cy = track.y + track.h * 0.5;
        let k = Rect::new(cx - d * 0.5, cy - d * 0.5, d, d);
        list.shadow(k.offset(0.0, 1.5 * u), d * 0.5, 4.0 * u, d * 0.3, [0.0, 0.0, 0.0, 0.35]);
        let m = GlassMaterial { radius: d * 0.5, band: d * 0.5, refraction: d * 0.45, ..*knob };
        list.glass(k, &m);
    }
}
