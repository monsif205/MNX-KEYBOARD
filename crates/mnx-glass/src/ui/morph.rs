// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Morph menu: a round glass button that melts open into a menu panel and
//! back, like iOS 26 context menus. Shape, radius and content all ride one spring.

use crate::anim::Spring;
use crate::input::{Phase, Touch};
use crate::ui::icon::Icon;
use crate::ui::list::DrawList;
use crate::ui::rect::Rect;
use crate::ui::theme::Theme;

pub struct MorphItem {
    pub icon: Icon,
    pub label: &'static str,
}

pub struct Morph {
    pub icon: Icon,
    pub items: &'static [MorphItem],
    t: Spring,
    down: Option<(i32, Option<usize>)>,
    press: Spring,
}

const ITEM_H: f32 = 46.0;
const MENU_W: f32 = 200.0;

impl Morph {
    pub fn new(icon: Icon, items: &'static [MorphItem]) -> Self {
        Self { icon, items, t: Spring::new(0.0, 340.0, 22.0), down: None, press: Spring::snappy(1.0) }
    }

    pub fn is_open(&self) -> bool {
        self.t.target > 0.5
    }

    /// Current body rect; `button` is the closed button, the menu grows up and left from it.
    fn body(&self, button: Rect, u: f32) -> Rect {
        let k = self.t.value.max(0.0);
        let w = button.w + (MENU_W * u - button.w) * k;
        let h = button.h + (self.items.len() as f32 * ITEM_H * u + 12.0 * u - button.h) * k;
        let s = self.press.value;
        let (w, h) = (w * s, h * s);
        Rect::new(button.x + button.w - w + (button.w * (1.0 - s)) * 0.5, button.y + button.h - h + (button.h * (1.0 - s)) * 0.5, w, h)
    }

    fn item(&self, button: Rect, u: f32, i: usize) -> Rect {
        let b = self.body(button, u);
        Rect::new(b.x + 6.0 * u, b.y + 6.0 * u + i as f32 * ITEM_H * u, b.w - 12.0 * u, ITEM_H * u)
    }

    /// Returns the chosen item index on the frame it is picked.
    pub fn update(&mut self, touches: &[Touch], button: Rect, u: f32, dt: f32) -> Option<usize> {
        let mut picked = None;
        let open = self.is_open();
        for t in touches {
            let hit = (0..self.items.len()).find(|&i| open && self.item(button, u, i).contains(t.x, t.y));
            match (t.phase, self.down) {
                (Phase::Down, None) => {
                    if open || button.contains(t.x, t.y) {
                        self.down = Some((t.id, hit));
                    }
                }
                (Phase::Move, Some((id, _))) if id == t.id => self.down = Some((id, hit)),
                (Phase::Up, Some((id, _))) if id == t.id => {
                    self.down = None;
                    if open {
                        picked = hit;
                        self.t.set_target(0.0);
                    } else if button.contains(t.x, t.y) {
                        self.t.set_target(1.0);
                    }
                }
                _ => {}
            }
        }
        let pressing = self.down.is_some() && !open;
        self.press.set_target(if pressing { 0.88 } else { 1.0 });
        self.press.step(dt);
        self.t.step(dt);
        picked
    }

    /// True while open: content beneath should ignore touches.
    pub fn captures(&self) -> bool {
        self.t.value > 0.05
    }

    pub fn draw(&self, list: &mut DrawList, button: Rect, theme: &Theme) {
        let u = theme.u;
        let k = self.t.value.clamp(0.0, 1.2);
        let b = self.body(button, u);
        let radius = (b.h.min(b.w) * 0.5) * (1.0 - k.min(1.0)) + 26.0 * u * k.min(1.0);
        list.shadow(b.offset(0.0, 6.0 * u), radius, 16.0 * u, 14.0 * u, theme.shadow);
        let m = crate::glass::GlassMaterial {
            radius,
            band: radius.min(30.0 * u),
            blur: theme.glass.blur + (theme.chrome.blur - theme.glass.blur) * k.min(1.0),
            ..theme.chrome
        };
        list.glass(b, &m);

        let icon_a = (1.0 - k * 3.0).clamp(0.0, 1.0);
        if icon_a > 0.0 {
            let s = 24.0 * u;
            list.icon(Rect::new(b.x + (b.w - s) * 0.5, b.y + (b.h - s) * 0.5, s, s), self.icon, [1.0, 1.0, 1.0, icon_a * 0.95]);
        }
        let item_a = ((k - 0.45) / 0.55).clamp(0.0, 1.0);
        if item_a > 0.0 {
            let hover = self.down.and_then(|(_, h)| h);
            for (i, it) in self.items.iter().enumerate() {
                let r = self.item(button, u, i);
                if hover == Some(i) {
                    list.glass(r, &theme.lens(r.h));
                }
                let c = [theme.text[0], theme.text[1], theme.text[2], theme.text[3] * item_a];
                let is = 20.0 * u;
                list.icon(Rect::new(r.x + 12.0 * u, r.y + (r.h - is) * 0.5, is, is), it.icon, c);
                let ts = 1.5 * u;
                list.text(r.x + 44.0 * u, r.y + (r.h - 7.0 * ts) * 0.5, ts, c, it.label);
            }
        }
    }
}
