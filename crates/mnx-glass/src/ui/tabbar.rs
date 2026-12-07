// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! iOS 26 style bottom bar: a floating glass pill of tabs with a liquid
//! selection lens, plus a separate round glass action button.

use crate::anim::Spring;
use crate::glass::material::GlassMaterial;
use crate::input::{Phase, Touch};
use crate::ui::button::Button;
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
    pub action: Icon,
    pub selected: usize,
    grab: Option<(i32, f32)>,
    lens: Lens,
    action_btn: Button,
    action_scale: Spring,
    /// Colour of icons and labels that are not selected (white by default; dark on light glass).
    pub ink: [f32; 3],
}

pub enum TabEvent {
    None,
    Selected(usize),
    Action,
}

impl TabBar {
    pub fn new(tabs: &'static [Tab], action: Icon) -> Self {
        Self { tabs, action, selected: 0, grab: None, lens: Lens::new(0), action_btn: Button::default(), action_scale: Spring::snappy(1.0), ink: [1.0; 3] }
    }

    pub fn height(u: f32) -> f32 {
        62.0 * u
    }

    /// (pill, round button) inside the bar `area`.
    pub fn layout(area: Rect, u: f32) -> (Rect, Rect) {
        let d = area.h;
        let gap = 10.0 * u;
        (Rect::new(area.x, area.y, area.w - d - gap, d), Rect::new(area.x + area.w - d, area.y, d, d))
    }

    fn slot(pill: Rect, n: usize, u: f32, i: usize) -> Rect {
        let pad = 4.0 * u;
        let w = (pill.w - 2.0 * pad) / n as f32;
        Rect::new(pill.x + pad + w * i as f32, pill.y + pad, w, pill.h - 2.0 * pad)
    }

    fn index_at(&self, pill: Rect, x: f32) -> f32 {
        let n = self.tabs.len();
        let pad = pill.h * 4.0 / 62.0;
        (((x - pill.x - pad) / (pill.w - 2.0 * pad)) * n as f32 - 0.5).clamp(0.0, (n - 1) as f32)
    }

    pub fn update(&mut self, touches: &[Touch], area: Rect, u: f32, dt: f32) -> TabEvent {
        let (pill, round) = Self::layout(area, u);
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
        if self.action_btn.update(touches, round) {
            ev = TabEvent::Action;
            self.action_scale.velocity += 5.0;
        }
        self.action_scale.set_target(if self.action_btn.is_pressed() { 0.86 } else { 1.0 });
        self.action_scale.step(dt);
        let target = self.grab.map_or(self.selected as f32, |(_, f)| f);
        self.lens.update(target, self.grab.is_some(), dt);
        ev
    }

    pub fn draw(&self, list: &mut DrawList, area: Rect, u: f32, bar: &GlassMaterial, accent: [f32; 4]) {
        let (pill, round) = Self::layout(area, u);
        let n = self.tabs.len();
        let white = [self.ink[0], self.ink[1], self.ink[2], 0.92];

        list.shadow(pill.offset(0.0, 6.0 * u), pill.h * 0.5, 16.0 * u, 14.0 * u, [0.0, 0.0, 0.0, 0.40]);
        list.glass(pill, &GlassMaterial { radius: pill.h * 0.5, band: pill.h * 0.30, ..*bar });

        let lr = self.lens.rect(|i| Self::slot(pill, n, u, i), n);
        let lens = GlassMaterial {
            radius: lr.h * 0.5,
            band: lr.h * 0.5,
            refraction: lr.h * 0.22,
            blur: 0.0,
            tint: [self.ink[0], self.ink[1], self.ink[2], 0.09],
            adapt: 0.0,
            ..*bar
        };
        list.glass(lr, &lens);

        let pos = self.lens.position();
        let is = 20.0 * u;
        let ts = 1.0 * u;
        for (i, tab) in self.tabs.iter().enumerate() {
            let r = Self::slot(pill, n, u, i);
            let near = 1.0 - (pos - i as f32).abs().min(1.0);
            let c = [white[0] + (accent[0] - white[0]) * near, white[1] + (accent[1] - white[1]) * near, white[2] + (accent[2] - white[2]) * near, 0.75 + 0.25 * near];
            let cx = r.x + r.w * 0.5;
            list.icon(Rect::new(cx - is * 0.5, r.y + 7.0 * u, is, is), tab.icon, c);
            list.text(cx - DrawList::text_width(ts, tab.label) * 0.5, r.y + r.h - 13.0 * u, ts, c, tab.label);
        }

        let d = round.w * self.action_scale.value;
        let rr = Rect::new(round.x + (round.w - d) * 0.5, round.y + (round.h - d) * 0.5, d, d);
        list.shadow(rr.offset(0.0, 6.0 * u), d * 0.5, 16.0 * u, 14.0 * u, [0.0, 0.0, 0.0, 0.40]);
        list.glass(rr, &GlassMaterial { radius: d * 0.5, band: d * 0.5, refraction: d * 0.4, ..*bar });
        let ai = 24.0 * u * self.action_scale.value;
        list.icon(Rect::new(rr.x + (d - ai) * 0.5, rr.y + (d - ai) * 0.5, ai, ai), self.action, white);
    }
}
