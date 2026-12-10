// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
use crate::glass::{GlassMaterial, SceneInput};
use crate::ui::Theme;
use crate::text::{Align, TextStyle};
use crate::ui::{Icon, Rect};

pub struct Row<'a> {
    pub icon: Icon,
    pub color: [f32; 4],
    pub title: &'a str,
    pub value: &'a str,
}

pub fn row_h(u: f32) -> f32 {
    52.0 * u
}

pub fn height(rows: usize, u: f32) -> f32 {
    rows as f32 * row_h(u)
}

/// Tap on a row: index of the row under the point.
pub fn hit(area: Rect, rows: usize, u: f32, x: f32, y: f32) -> Option<usize> {
    if !area.contains(x, y) {
        return None;
    }
    let i = ((y - area.y) / row_h(u)) as usize;
    (i < rows).then_some(i)
}

pub fn draw(scene: &mut SceneInput, area: Rect, rows: &[Row], th: &Theme, pressed: Option<usize>) {
    let (u, m, ink, dim) = (th.u, &th.glass, th.text, th.text_dim);
    let r = 24.0 * u;
    scene.list.glass_shadow(area, r, 22.0 * u, (0.0, 10.0 * u), 0.35, 0.5);
    scene.list.glass(area, &GlassMaterial { radius: r, ..*m });
    let rh = row_h(u);
    let hair = (0.6 * u).max(1.0);
    for (i, row) in rows.iter().enumerate() {
        let y = area.y + rh * i as f32;
        if pressed == Some(i) {
            let top = if i == 0 { r } else { 0.0 };
            scene.list.solid(Rect::new(area.x, y, area.w, rh), top, [ink[0], ink[1], ink[2], 0.10]);
        }
        let b = 30.0 * u;
        let badge = Rect::new(area.x + 16.0 * u, y + (rh - b) * 0.5, b, b);
        scene.list.solid(badge, 8.0 * u, row.color);
        scene.list.icon_filled(badge.inset(6.0 * u, 6.0 * u), row.icon, [1.0, 1.0, 1.0, 1.0]);
        let tx = badge.x + b + 14.0 * u;
        scene.label(Rect::new(tx, y + (rh - 22.0 * u) * 0.5, area.w * 0.5, 24.0 * u), TextStyle::new(17.0 * u, ink), row.title);
        let cx = area.x + area.w - 30.0 * u;
        if !row.value.is_empty() {
            scene.label(Rect::new(cx - 140.0 * u, y + (rh - 22.0 * u) * 0.5, 130.0 * u, 24.0 * u), TextStyle::new(16.0 * u, dim).align(Align::Right), row.value);
        }
        scene.list.icon(Rect::new(cx, y + (rh - 14.0 * u) * 0.5, 14.0 * u, 14.0 * u), Icon::Arrow, [dim[0], dim[1], dim[2], dim[3] * 0.7]);
        if i + 1 < rows.len() {
            scene.list.solid(Rect::new(tx, y + rh - hair, area.w - (tx - area.x), hair), 0.0, [ink[0], ink[1], ink[2], 0.16]);
        }
    }
}
