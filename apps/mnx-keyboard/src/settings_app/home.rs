// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! The Home page: a status card with floating keys, live numbers, a frame-time graph,
//! shortcuts, then setup and update. Every block rises in one after the other.

use super::*;

/// A quiet square with a filled icon in the accent colour (one hue for the whole app).
fn badge(cx: &mut Ctx, r: Rect, icon: Icon) {
    let s = cx.screen(r);
    let t = cx.pal.text;
    cx.scene.list.solid(s, r.h * 0.3, [t[0], t[1], t[2], 0.09]);
    cx.scene.list.icon_filled(s.inset(r.h * 0.2, r.h * 0.2), icon, cx.pal.accent);
}

impl SettingsApp {
    pub(super) fn home_page(&mut self, cx: &mut Ctx, top: f32, pad: f32, cw: f32) -> f32 {
        let u = cx.u;
        let text = cx.pal.text;
        let dim = cx.dim();
        let ver = version_text();
        let nm = if settings::get().greet { settings::name() } else { String::new() };
        let sub = if nm.is_empty() { format!("Liquid glass keyboard  {ver}  -  by Monsif biy") } else { format!("Welcome, {nm}  -  {ver}") };
        let mut y = title(cx, pad, cw, top, "MNX Keyboard", &sub);

        // ---- status card with floating keys (flat surface, accent only on the button and ring)
        cx.shift = rise(self.enter, 0, u);
        let hero = Rect::new(pad, y, cw, 150.0 * u);
        let acc = cx.pal.accent;
        cx.card_r(hero, 30.0);
        let (head, sub, action) = if !self.enabled {
            ("Turn on MNX", "Switch it on in settings", "Enable")
        } else if !self.selected {
            ("Almost there", "Pick MNX to type", "Choose")
        } else {
            ("Ready to type", "MNX is on and in use", "Customize")
        };
        cx.text_b(Rect::new(hero.x + 22.0 * u, hero.y + 20.0 * u, cw * 0.58, 34.0 * u), 26.0, text, Align::Left, head);
        cx.text_i(Rect::new(hero.x + 22.0 * u, hero.y + 58.0 * u, cw * 0.44, 36.0 * u), 13.0, dim, Align::Left, sub);
        let btn = Rect::new(hero.x + 22.0 * u, hero.y + hero.h - 54.0 * u, 108.0 * u, 36.0 * u);
        if cx.pill(btn, action, true) {
            if !self.enabled {
                self.host.open_ime_settings();
            } else if !self.selected {
                self.host.show_ime_picker();
            } else {
                self.select_tab(LOOK);
            }
        }
        // a soft ring that breathes, three glass keys that float (they float, so they may cast a shadow)
        let c = (hero.x + hero.w - 84.0 * u, hero.y + hero.h * 0.5);
        let ph = (cx.t * 0.7).fract();
        let rr = (30.0 + 40.0 * ph) * u;
        let ring = cx.screen(Rect::new(c.0 - rr, c.1 - rr, rr * 2.0, rr * 2.0));
        cx.scene.list.solid(ring, rr, [acc[0], acc[1], acc[2], 0.16 * (1.0 - ph)]);
        for (i, label) in ["M", "N", "X"].iter().enumerate() {
            let a = cx.t * 1.3 + i as f32 * 2.1;
            let size = 44.0 * u;
            let (ox, oy) = ([-26.0, 18.0, -2.0][i] * u, [-30.0, -14.0, 22.0][i] * u + a.sin() * 5.0 * u);
            let k = Rect::new(c.0 + ox - size * 0.5, c.1 + oy - size * 0.5, size, size);
            let mut m = cx.pal.key_glass(size, cx.pal.function);
            m.radius = size * 0.3;
            let ks = cx.screen(k);
            cx.scene.list.glass_shadow(ks, size * 0.3, 10.0 * u, (0.0, 4.0 * u), 0.25, 0.5);
            cx.scene.list.glass(ks, &m);
            cx.scene.label(ks, TextStyle::new(20.0 * u, cx.pal.text).bold().align(Align::Center), label);
        }
        y += hero.h + 14.0 * u;

        // ---- live numbers: one tall tile and two small ones, not three equal boxes
        let sec = (cx.t as u32) % 100000;
        if self.ram_sec != sec {
            self.ram_sec = sec;
            self.ram = resident_bytes();
        }
        cx.shift = rise(self.enter, 1, u);
        let gap = 10.0 * u;
        let lw = (cw - gap) * 0.54;
        let rw = cw - gap - lw;
        let small_h = 76.0 * u;
        let tall = Rect::new(pad, y, lw, small_h * 2.0 + gap);
        cx.card_r(tall, 26.0);
        badge(cx, Rect::new(tall.x + 16.0 * u, tall.y + 16.0 * u, 30.0 * u, 30.0 * u), Icon::Bars);
        cx.text_b(Rect::new(tall.x + 16.0 * u, tall.y + 58.0 * u, lw - 24.0 * u, 36.0 * u), 28.0, text, Align::Left, &size_text(self.ram));
        cx.text(Rect::new(tall.x + 16.0 * u, tall.y + 94.0 * u, lw - 24.0 * u, 18.0 * u), 12.0, dim, Align::Left, "Memory, goal 55 MB");
        let track = Rect::new(tall.x + 16.0 * u, tall.y + tall.h - 26.0 * u, lw - 32.0 * u, 8.0 * u);
        let frac = (self.ram as f32 / (55.0 * 1024.0 * 1024.0)).clamp(0.02, 1.0);
        let (ts, fs) = (cx.screen(track), cx.screen(Rect::new(track.x, track.y, track.w * frac, track.h)));
        cx.scene.list.solid(ts, 4.0 * u, [text[0], text[1], text[2], 0.10]);
        cx.scene.list.solid(fs, 4.0 * u, acc);
        let x2 = pad + lw + gap;
        let build = if crate::BUILD == 0 { "dev".to_string() } else { format!("#{}", crate::BUILD) };
        for (i, (icon, val, label)) in [(Icon::Person, format!("{}", self.words), "Words learned"), (Icon::Dot, build, "Build")].iter().enumerate() {
            let r = Rect::new(x2, y + i as f32 * (small_h + gap), rw, small_h);
            cx.card_r(r, 16.0);
            badge(cx, Rect::new(r.x + 12.0 * u, r.y + 14.0 * u, 28.0 * u, 28.0 * u), *icon);
            cx.text_b(Rect::new(r.x + 50.0 * u, r.y + 10.0 * u, rw - 58.0 * u, 30.0 * u), 20.0, text, Align::Left, val);
            cx.text(Rect::new(r.x + 50.0 * u, r.y + 40.0 * u, rw - 58.0 * u, 18.0 * u), 11.0, dim, Align::Left, label);
        }
        y += tall.h + 14.0 * u;

        // ---- frame-time graph
        cx.shift = rise(self.enter, 2, u);
        let g = Rect::new(pad, y, cw, 104.0 * u);
        cx.card_r(g, 12.0);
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
        y += g.h + 14.0 * u;

        // ---- shortcuts
        cx.blk = 3;
        y = section(cx, pad, y, "Customize");
        cx.card(Rect::new(pad, y, cw, 3.0 * ROW * u));
        let items: [(&str, Icon, usize); 3] = [("Look and glass", Icon::Drop, LOOK), ("System and memory", Icon::Sliders, SYSTEM), ("Logs and reports", Icon::Bars, LOGS)];
        for (i, (label, icon, to)) in items.iter().enumerate() {
            let r = Self::row(cx, pad, cw, y, i, "");
            badge(cx, Rect::new(r.x + 14.0 * u, r.y + 11.0 * u, 30.0 * u, 30.0 * u), *icon);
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
        cx.text_i(Rect::new(pad, y, cw, 20.0 * u), 12.0, dim, Align::Center, "Made with Rust and mnx-glass");
        y + 24.0 * u
    }
}
