// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! The Home page: a status card with floating keys, live numbers, a frame-time graph,
//! shortcuts, then setup and update. Every block rises in one after the other.

use super::*;

/// A coloured square with a filled icon (the iOS settings badge).
fn badge(cx: &mut Ctx, r: Rect, icon: Icon, color: [f32; 4]) {
    let s = cx.screen(r);
    cx.scene.list.solid(s, r.h * 0.27, color);
    cx.scene.list.icon_filled(s.inset(r.h * 0.2, r.h * 0.2), icon, [1.0, 1.0, 1.0, 1.0]);
}

impl SettingsApp {
    pub(super) fn home_page(&mut self, cx: &mut Ctx, top: f32, pad: f32, cw: f32) -> f32 {
        let u = cx.u;
        let text = cx.pal.text;
        let dim = cx.dim();
        let ver = version_text();
        let mut y = title(cx, pad, cw, top, "MNX Keyboard", &format!("Liquid glass keyboard  {ver}  -  by Monsif biy"));

        // ---- status card with floating keys
        cx.shift = rise(self.enter, 0, u);
        let hero = Rect::new(pad, y, cw, 150.0 * u);
        let acc = cx.pal.accent;
        let ink = cx.pal.accent_ink;
        let hs = cx.screen(hero);
        cx.scene.list.solid(hs, 26.0 * u, [acc[0] * 0.92, acc[1] * 0.92, acc[2] * 0.92, 1.0]);
        let (head, sub, action) = if !self.enabled {
            ("Turn on MNX", "Switch it on in settings", "Enable")
        } else if !self.selected {
            ("Almost there", "Pick MNX as your keyboard", "Choose")
        } else {
            ("Ready to type", "MNX is on and in use", "Customize")
        };
        cx.text(Rect::new(hero.x + 20.0 * u, hero.y + 22.0 * u, cw * 0.6, 34.0 * u), 26.0, ink, Align::Left, head);
        let soft = [ink[0], ink[1], ink[2], 0.72];
        cx.text(Rect::new(hero.x + 20.0 * u, hero.y + 58.0 * u, cw * 0.5, 36.0 * u), 13.0, soft, Align::Left, sub);
        let btn = Rect::new(hero.x + 20.0 * u, hero.y + hero.h - 52.0 * u, 104.0 * u, 34.0 * u);
        if cx.pill(btn, action, false) {
            if !self.enabled {
                self.host.open_ime_settings();
            } else if !self.selected {
                self.host.show_ime_picker();
            } else {
                self.select_tab(LOOK);
            }
        }
        // a soft ring that breathes, three glass keys that float
        let c = (hero.x + hero.w - 78.0 * u, hero.y + hero.h * 0.5);
        let ph = (cx.t * 0.7).fract();
        let rr = (30.0 + 40.0 * ph) * u;
        let ring = cx.screen(Rect::new(c.0 - rr, c.1 - rr, rr * 2.0, rr * 2.0));
        cx.scene.list.solid(ring, rr, [1.0, 1.0, 1.0, 0.16 * (1.0 - ph)]);
        for (i, label) in ["M", "N", "X"].iter().enumerate() {
            let a = cx.t * 1.3 + i as f32 * 2.1;
            let size = 44.0 * u;
            let (ox, oy) = ([-26.0, 18.0, -2.0][i] * u, [-30.0, -14.0, 22.0][i] * u + a.sin() * 5.0 * u);
            let k = Rect::new(c.0 + ox - size * 0.5, c.1 + oy - size * 0.5, size, size);
            let mut m = cx.pal.key_glass(size, [1.0, 1.0, 1.0, 0.30]);
            m.radius = size * 0.3;
            let ks = cx.screen(k);
            cx.scene.list.glass_shadow(ks, size * 0.3, 10.0 * u, (0.0, 4.0 * u), 0.25, 0.5);
            cx.scene.list.glass(ks, &m);
            cx.scene.label(ks, TextStyle::new(20.0 * u, [1.0, 1.0, 1.0, 0.95]).align(Align::Center), label);
        }
        y += hero.h + 18.0 * u;

        // ---- live numbers
        let sec = (cx.t as u32) % 100000;
        if self.ram_sec != sec {
            self.ram_sec = sec;
            self.ram = resident_bytes();
        }
        cx.shift = rise(self.enter, 1, u);
        let gap = 10.0 * u;
        let tw = (cw - 2.0 * gap) / 3.0;
        let tiles: [(Icon, [f32; 4], String, &str); 3] = [
            (Icon::Bars, [0.20, 0.62, 1.0, 1.0], size_text(self.ram), "Memory"),
            (Icon::Person, [1.0, 0.55, 0.12, 1.0], format!("{}", self.words), "Words learned"),
            (Icon::Dot, [0.55, 0.40, 0.95, 1.0], if crate::BUILD == 0 { "dev".to_string() } else { format!("#{}", crate::BUILD) }, "Build"),
        ];
        for (i, (icon, col, val, label)) in tiles.iter().enumerate() {
            let r = Rect::new(pad + i as f32 * (tw + gap), y, tw, 92.0 * u);
            cx.card(r);
            badge(cx, Rect::new(r.x + 12.0 * u, r.y + 12.0 * u, 26.0 * u, 26.0 * u), *icon, *col);
            cx.text(Rect::new(r.x + 12.0 * u, r.y + 42.0 * u, tw - 16.0 * u, 26.0 * u), 17.0, text, Align::Left, val);
            cx.text(Rect::new(r.x + 12.0 * u, r.y + 68.0 * u, tw - 16.0 * u, 18.0 * u), 11.0, dim, Align::Left, label);
        }
        y += 92.0 * u + 18.0 * u;

        // ---- frame-time graph
        cx.shift = rise(self.enter, 2, u);
        let g = Rect::new(pad, y, cw, 112.0 * u);
        cx.card(g);
        cx.text(Rect::new(g.x + 16.0 * u, g.y + 10.0 * u, cw * 0.5, 22.0 * u), 14.0, text, Align::Left, "Frame time");
        let last = self.frames.iter().rev().take(10).sum::<f32>() / 10.0;
        cx.text(Rect::new(g.x, g.y + 10.0 * u, cw - 16.0 * u, 22.0 * u), 13.0, dim, Align::Right, &format!("{last:.1} ms"));
        let n = self.frames.len();
        let area = Rect::new(g.x + 16.0 * u, g.y + 40.0 * u, cw - 32.0 * u, 56.0 * u);
        let bw = area.w / n as f32;
        for (i, ms) in self.frames.iter().enumerate() {
            let hgt = (ms / 33.0).clamp(0.04, 1.0) * area.h;
            let new = i as f32 / n as f32;
            let col = [acc[0], acc[1], acc[2], 0.35 + 0.65 * new];
            let r = Rect::new(area.x + i as f32 * bw + bw * 0.18, area.y + area.h - hgt, bw * 0.64, hgt);
            let s = cx.screen(r);
            cx.scene.list.solid(s, bw * 0.3, col);
        }
        y += g.h + 18.0 * u;

        // ---- shortcuts
        cx.blk = 3;
        y = section(cx, pad, y, "Customize");
        cx.card(Rect::new(pad, y, cw, 3.0 * ROW * u));
        let items: [(&str, Icon, [f32; 4], usize); 3] = [("Look and glass", Icon::Drop, [0.20, 0.62, 1.0, 1.0], LOOK), ("System and memory", Icon::Sliders, [0.55, 0.55, 0.60, 1.0], SYSTEM), ("Logs and reports", Icon::Bars, [1.0, 0.55, 0.12, 1.0], LOGS)];
        for (i, (label, icon, col, to)) in items.iter().enumerate() {
            let r = Self::row(cx, pad, cw, y, i, "");
            badge(cx, Rect::new(r.x + 14.0 * u, r.y + 11.0 * u, 30.0 * u, 30.0 * u), *icon, *col);
            cx.text(Rect::new(r.x + 58.0 * u, r.y, cw * 0.6, r.h), 15.0, text, Align::Left, label);
            let ch = cx.screen(Rect::new(r.x + r.w - 28.0 * u, r.y + (r.h - 14.0 * u) * 0.5, 14.0 * u, 14.0 * u));
            cx.scene.list.icon(ch, Icon::Arrow, [dim[0], dim[1], dim[2], 0.7]);
            if cx.tapped(r) {
                self.select_tab(*to);
            }
        }
        y += 3.0 * ROW * u + 20.0 * u;

        y = section(cx, pad, y, "Setup");
        cx.card(Rect::new(pad, y, cw, 2.0 * ROW * u));
        let r = Self::row(cx, pad, cw, y, 0, if self.enabled { "Keyboard is enabled" } else { "Keyboard is off" });
        cx.dot(pad + cw - 20.0 * u, r.y + r.h * 0.5, self.enabled);
        if !self.enabled && Self::pill_at(cx, r, 40.0, 78.0, "Enable", true) {
            self.host.open_ime_settings();
        }
        let r = Self::row(cx, pad, cw, y, 1, if self.selected { "In use" } else { "Not selected" });
        cx.dot(pad + cw - 20.0 * u, r.y + r.h * 0.5, self.selected);
        if !self.selected && Self::pill_at(cx, r, 40.0, 78.0, "Choose", self.enabled) {
            self.host.show_ime_picker();
        }
        y += 2.0 * ROW * u + 20.0 * u;

        y = section(cx, pad, y, "Update");
        let state = self.shown.clone();
        let tall = matches!(state, State::Downloading { .. });
        let card_h = ROW * u + if tall { 74.0 } else { 60.0 } * u;
        cx.card(Rect::new(pad, y, cw, card_h));
        let r = Self::row(cx, pad, cw, y, 0, "Installed version");
        cx.text(Rect::new(r.x, r.y, r.w - 16.0 * u, r.h), 14.0, dim, Align::Right, &ver);
        let row = Rect::new(pad, y + ROW * u, cw, card_h - ROW * u);
        rule(cx, pad + 14.0 * u, row.y, cw - 28.0 * u);
        let line = |cx: &mut Ctx, s: &str| cx.text(Rect::new(row.x + 16.0 * u, row.y + 2.0 * u, cw - 130.0 * u, 36.0 * u), 13.5, text, Align::Left, s);
        let slot = Rect::new(row.x + row.w - 100.0 * u, row.y + 2.0 * u, 88.0 * u, 32.0 * u);
        match state {
            State::Idle | State::UpToDate | State::Failed(_) => {
                let msg = match &state {
                    State::UpToDate => "You have the latest version",
                    State::Failed(_) => "Could not check. Try again",
                    _ => "Look for a newer version",
                };
                line(cx, msg);
                if cx.pill(slot, "Check", true) {
                    update::check(self.updates.clone(), crate::BUILD);
                }
            }
            State::Checking => line(cx, "Checking..."),
            State::Available(rel) => {
                line(cx, &format!("Build {} is ready  {}", rel.build, size_text(rel.size)));
                if cx.pill(slot, "Download", true) {
                    update::download(self.updates.clone(), rel, self.host.data_dir());
                }
            }
            State::Downloading { done, total } => {
                let pct = if total > 0 { done as f32 / total as f32 } else { 0.0 };
                line(cx, &format!("Downloading  {}%", (pct * 100.0) as u32));
                cx.bar(Rect::new(row.x + 16.0 * u, row.y + 46.0 * u, cw - 32.0 * u, 6.0 * u), pct);
            }
            State::Ready(path) => {
                if self.host.can_install() {
                    line(cx, "Downloaded and verified");
                    if cx.pill(slot, "Install", true) {
                        self.host.install(&path);
                    }
                } else {
                    line(cx, "Allow installs from this app first");
                    if cx.pill(slot, "Allow", true) {
                        self.host.open_install_permission();
                    }
                }
            }
        }
        y += card_h + 24.0 * u;
        cx.shift = 0.0;
        cx.text(Rect::new(pad, y, cw, 20.0 * u), 12.0, dim, Align::Center, "Made with Rust and mnx-glass");
        y + 24.0 * u
    }
}
