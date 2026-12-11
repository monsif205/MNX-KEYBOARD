// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Segmented control: glass track with a liquid lens that slides to the
//! chosen segment and can be dragged.

use crate::glass::material::GlassMaterial;
use crate::input::{Phase, Touch};
use crate::ui::lens::Lens;
use crate::ui::list::DrawList;
use crate::ui::rect::Rect;

pub struct Segmented {
    pub labels: &'static [&'static str],
    pub selected: usize,
    grab: Option<(i32, f32)>,
    lens: Lens,
}

impl Segmented {
    pub fn new(labels: &'static [&'static str], selected: usize) -> Self {
        Self { labels, selected, grab: None, lens: Lens::new(selected) }
    }

    fn slot(area: Rect, n: usize, u: f32, i: usize) -> Rect {
        let pad = 3.0 * u;
        let w = (area.w - 2.0 * pad) / n as f32;
        Rect::new(area.x + pad + w * i as f32, area.y + pad, w, area.h - 2.0 * pad)
    }

    fn index_at(&self, area: Rect, x: f32) -> f32 {
        let n = self.labels.len();
        (((x - area.x) / area.w) * n as f32 - 0.5).clamp(0.0, (n - 1) as f32)
    }

    /// Returns true when the selection changes.
    pub fn update(&mut self, touches: &[Touch], area: Rect, dt: f32) -> bool {
        let before = self.selected;
        for t in touches {
            match (t.phase, self.grab) {
                (Phase::Down, None) if area.contains(t.x, t.y) => self.grab = Some((t.id, self.index_at(area, t.x))),
                (Phase::Move, Some((id, _))) if id == t.id => self.grab = Some((id, self.index_at(area, t.x))),
                (Phase::Up, Some((id, _))) if id == t.id => {
                    self.selected = self.index_at(area, t.x).round() as usize;
                    self.grab = None;
                }
                _ => {}
            }
        }
        let target = self.grab.map_or(self.selected as f32, |(_, f)| f);
        self.lens.update(target, self.grab.is_some(), dt);
        self.selected != before
    }

    pub fn draw(&self, list: &mut DrawList, area: Rect, u: f32, track: &GlassMaterial, text: [f32; 4]) {
        let n = self.labels.len();
        list.glass(area, &GlassMaterial { radius: area.h * 0.5, band: area.h * 0.4, ..*track });
        let lr = self.lens.rect(|i| Self::slot(area, n, u, i), n);
        let lens = GlassMaterial {
            radius: lr.h * 0.5,
            band: lr.h * 0.5,
            refraction: lr.h * 0.6,
            blur: 0.0,
            tint: [1.0, 1.0, 1.0, 0.10],
            adapt: 0.0,
            ..*track
        };
        list.glass(lr, &lens);
        let s = 1.3 * u;
        let pos = self.lens.position();
        for (i, label) in self.labels.iter().enumerate() {
            let r = Self::slot(area, n, u, i);
            let near = 1.0 - (pos - i as f32).abs().min(1.0);
            let c = [text[0], text[1], text[2], text[3] * (0.6 + 0.4 * near)];
            list.text(r.x + (r.w - DrawList::text_width(s, label)) * 0.5, r.y + (r.h - 7.0 * s) * 0.5, s, c, label);
        }
    }

    /// Same control with smooth system text instead of the bitmap font.
    pub fn draw_smooth(&self, scene: &mut crate::glass::SceneInput, area: Rect, u: f32, track: &GlassMaterial, ink: [f32; 4]) {
        let n = self.labels.len();
        scene.list.glass(area, &GlassMaterial { radius: area.h * 0.5, band: area.h * 0.4, ..*track });
        let lr = self.lens.rect(|i| Self::slot(area, n, u, i), n);
        let lens = GlassMaterial { radius: lr.h * 0.5, band: lr.h * 0.5, refraction: lr.h * 0.6, blur: 0.0, tint: [1.0, 1.0, 1.0, 0.12], adapt: 0.0, ..*track };
        scene.list.glass(lr, &lens);
        let pos = self.lens.position();
        for (i, label) in self.labels.iter().enumerate() {
            let r = Self::slot(area, n, u, i);
            let near = 1.0 - (pos - i as f32).abs().min(1.0);
            let c = [ink[0], ink[1], ink[2], ink[3] * (0.62 + 0.38 * near)];
            scene.label(Rect::new(r.x, r.y + (r.h - 20.0 * u) * 0.5, r.w, 22.0 * u), crate::text::TextStyle::new(15.0 * u, c).align(crate::text::Align::Center), label);
        }
    }
}

