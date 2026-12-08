// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! iOS 26 bottom bar: one wide floating glass pill with equal icon tabs.
//! The selected tab sits in a lighter (or darker, on light glass) capsule
//! that slides and stretches like liquid; its icon turns solid.

use crate::glass::material::GlassMaterial;
use crate::input::{Phase, Touch};
use crate::ui::icon::Icon;
use crate::ui::lens::Lens;
use crate::ui::list::DrawList;
use crate::ui::rect::Rect;

pub struct Tab {
    pub icon: Icon,
    pub label: &'static str,
}

pub struct TabBar {
    pub tabs: &'static [Tab],
    pub selected: usize,
    /// Small caption under each icon (iOS bars normally show none here).
    pub labels: bool,
    grab: Option<(i32, f32)>,
    lens: Lens,
}

pub enum TabEvent {
    None,
    Selected(usize),
}

impl TabBar {
    pub fn new(tabs: &'static [Tab]) -> Self {
        Self { tabs, selected: 0, labels: false, grab: None, lens: Lens::new(0) }
    }

    pub fn height(u: f32) -> f32 {
        58.0 * u
    }

    /// The bar rect for a screen: wide pill, 20 units from the sides and bottom.
    pub fn place(width: f32, height: f32, u: f32) -> Rect {
        Rect::new(20.0 * u, height - 20.0 * u - Self::height(u), width - 40.0 * u, Self::height(u))
    }

    fn pad(pill: Rect) -> f32 {
        pill.h * 0.07
    }

    fn slot(pill: Rect, n: usize, i: usize) -> Rect {
        let pad = Self::pad(pill);
        let w = (pill.w - 2.0 * pad) / n as f32;
        Rect::new(pill.x + pad + w * i as f32, pill.y + pad, w, pill.h - 2.0 * pad)
    }

    fn index_at(&self, pill: Rect, x: f32) -> f32 {
        let n = self.tabs.len();
        let pad = Self::pad(pill);
        (((x - pill.x - pad) / (pill.w - 2.0 * pad)) * n as f32 - 0.5).clamp(0.0, (n - 1) as f32)
    }

    pub fn update(&mut self, touches: &[Touch], pill: Rect, dt: f32) -> TabEvent {
        let mut ev = TabEvent::None;
        for t in touches {
            match (t.phase, self.grab) {
                (Phase::Down, None) if pill.contains(t.x, t.y) => self.grab = Some((t.id, self.index_at(pill, t.x))),
                (Phase::Move, Some((id, _))) if id == t.id => self.grab = Some((id, self.index_at(pill, t.x))),
                (Phase::Up, Some((id, _))) if id == t.id => {
                    let i = self.index_at(pill, t.x).round() as usize;
                    if i != self.selected {
                        ev = TabEvent::Selected(i);
                    }
                    self.selected = i;
                    self.grab = None;
                }
                _ => {}
            }
        }
        let target = self.grab.map_or(self.selected as f32, |(_, f)| f);
        self.lens.update(target, self.grab.is_some(), dt);
        ev
    }

    pub fn draw(&self, list: &mut DrawList, pill: Rect, u: f32, bar: &GlassMaterial) {
        let n = self.tabs.len();
        let light = bar.is_light();
        let ink = if light { [0.0, 0.0, 0.0] } else { [1.0, 1.0, 1.0] };

        list.shadow(pill.offset(0.0, 5.0 * u), pill.h * 0.5, 14.0 * u, 12.0 * u, [0.0, 0.0, 0.0, if light { 0.16 } else { 0.38 }]);
        list.glass(pill, &GlassMaterial { radius: pill.h * 0.5, band: pill.h * 0.5, ..*bar });

        let lr = self.lens.rect(|i| Self::slot(pill, n, i), n);
        let sel = if light { [0.0, 0.0, 0.0, 0.09] } else { [1.0, 1.0, 1.0, 0.24] };
        let capsule = GlassMaterial {
            radius: lr.h * 0.5,
            band: lr.h * 0.5,
            refraction: lr.h * 0.3,
            blur: 0.0,
            tint: sel,
            adapt: 0.0,
            sheen: 0.0,
            border: 0.0,
            specular: bar.specular * 0.5,
            ..*bar
        };
        list.glass(lr, &capsule);

        let pos = self.lens.position();
        let is = pill.h * 0.42;
        for (i, tab) in self.tabs.iter().enumerate() {
            let r = Self::slot(pill, n, i);
            let near = 1.0 - (pos - i as f32).abs().min(1.0);
            let c = [ink[0], ink[1], ink[2], 1.0];
            let cx = r.x + r.w * 0.5;
            let cy = r.y + r.h * 0.5 - if self.labels { 5.0 * u } else { 0.0 };
            let rect = Rect::new(cx - is * 0.5, cy - is * 0.5, is, is);
            if near > 0.5 {
                list.icon_filled(rect, tab.icon, c);
            } else {
                list.icon(rect, tab.icon, c);
            }
            if self.labels {
                let ts = 1.0 * u;
                list.text(cx - DrawList::text_width(ts, tab.label) * 0.5, r.y + r.h - 13.0 * u, ts, c, tab.label);
            }
        }
    }
}
