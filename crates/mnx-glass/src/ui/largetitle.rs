// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
use crate::glass::{GlassMaterial, SceneInput};
use crate::text::{Align, TextStyle};
use crate::ui::Rect;

pub const TOP: f32 = 64.0;
pub const RANGE: f32 = 46.0;

pub fn collapse(offset: f32, u: f32) -> f32 {
    (offset / (RANGE * u)).clamp(0.0, 1.0)
}

pub fn content_top(u: f32) -> f32 {
    TOP * u + 56.0 * u
}

pub fn draw_large(scene: &mut SceneInput, w: f32, u: f32, offset: f32, title: &str, ink: [f32; 4]) {
    let c = collapse(offset, u);
    let a = (1.0 - c * 1.6).clamp(0.0, 1.0);
    if a <= 0.0 {
        return;
    }
    let y = TOP * u - offset.max(0.0) * 0.55 + (-offset).max(0.0);
    let scale = 1.0 + (-offset).max(0.0) / (400.0 * u);
    let color = [ink[0], ink[1], ink[2], ink[3] * a];
    scene.label(Rect::new(20.0 * u, y, w - 40.0 * u, 48.0 * u * scale), TextStyle::new(36.0 * u * scale, color), title);
}

pub fn draw_bar(scene: &mut SceneInput, w: f32, u: f32, offset: f32, title: &str, m: &GlassMaterial, ink: [f32; 4]) {
    let c = ((collapse(offset, u) - 0.55) / 0.45).clamp(0.0, 1.0);
    if c <= 0.0 {
        return;
    }
    let e = 1.0 - (1.0 - c) * (1.0 - c);
    let tw = scene.measure(title, 17.0 * u) + 44.0 * u;
    let h = 40.0 * u;
    let y = -h + (44.0 * u + h) * e;
    let r = Rect::new((w - tw) * 0.5, y, tw, h);
    scene.list.glass_shadow(r, h * 0.5, 16.0 * u, (0.0, 6.0 * u), 0.4, 0.6);
    scene.list.glass(r, &GlassMaterial { radius: h * 0.5, band: h * 0.5, ..*m });
    scene.label(Rect::new(r.x, r.y + 9.0 * u, r.w, 24.0 * u), TextStyle::new(17.0 * u, ink).align(Align::Center), title);
}
