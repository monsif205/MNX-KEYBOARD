//! The app screen: setup status, appearance, cache, logs and updates, drawn
//! as liquid-glass cards on a scrolling page. A second page shows the log.

use crate::applog;
use crate::host::Host;
use crate::palette::Palette;
use crate::settings::{self, Theme};
use crate::update::{self, State};
use mnx_glass::anim::Spring;
use mnx_glass::app::{FrameInput, GlassApp};
use mnx_glass::glass::{Backdrop, GlassMaterial, SceneInput};
use mnx_glass::input::Phase;
use mnx_glass::text::{Align, TextStyle, TextSystem};
use mnx_glass::ui::{Rect, Scroll, Segmented, Toggle};
use std::sync::Arc;

const THEMES: &[&str] = &["Auto", "Dark", "Light"];
/// Bytes of log text shown on the log page.
const LOG_VIEW: u64 = 14 * 1024;

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Main,
    Log,
}

pub struct SettingsApp {
    host: Arc<dyn Host>,
    page: Page,
    scroll: Scroll,
    log_scroll: Scroll,
    mode: Spring,
    mode_ready: bool,
    theme: Segmented,
    haptics: Toggle,
    cache: Toggle,
    logs: Toggle,
    updates: update::Shared,
    shown: State,
    enabled: bool,
    selected: bool,
    refresh: bool,
    content_h: f32,
    log_h: f32,
    log_text: String,
    down: Option<(i32, f32, f32)>,
    settle: f32,
    view_h: f32,
    to_end: bool,
    has_crash: bool,
    log_size: u64,
    cache_size: u64,
    log_wrap: Option<(u32, Vec<std::ops::Range<usize>>)>,
}

impl SettingsApp {
    pub fn new(host: Arc<dyn Host>) -> Self {
        let s = settings::get();
        let mut app = Self {
            enabled: host.ime_enabled(),
            selected: host.ime_selected(),
            host,
            page: Page::Main,
            scroll: Scroll::default(),
            log_scroll: Scroll::default(),
            mode: Spring::new(0.0, 160.0, 20.0),
            mode_ready: false,
            theme: Segmented::new(THEMES, theme_index(s.theme)),
            haptics: Toggle::new(s.haptics),
            cache: Toggle::new(s.cache),
            logs: Toggle::new(s.logs),
            updates: update::shared(),
            shown: State::Idle,
            refresh: false,
            content_h: 1000.0,
            log_h: 400.0,
            log_text: String::new(),
            down: None,
            settle: 0.6,
            view_h: 800.0,
            to_end: false,
            has_crash: false,
            log_size: 0,
            cache_size: 0,
            log_wrap: None,
        };
        app.refresh_info();
        app
    }

    fn refresh_info(&mut self) {
        self.has_crash = applog::crash_report().is_some();
        self.log_size = applog::size();
        self.cache_size = mnx_glass::vk::cache::size();
    }

    /// The activity came back to the front: the user may have changed system settings.
    pub fn on_resume(&mut self) {
        self.refresh = true;
        self.settle = 0.6;
        self.refresh_info();
    }

    fn dark(&self, input: &FrameInput) -> bool {
        match settings::get().theme {
            Theme::Dark => true,
            Theme::Light => false,
            Theme::Auto => input.platform.system_dark().unwrap_or(true),
        }
    }

    /// Opens the log page (also used by the headless renderer).
    pub fn open_log(&mut self) {
        let mut text = String::new();
        if let Some(c) = applog::crash_report() {
            text.push_str("== LAST CRASH ==\n");
            text.push_str(&c);
            text.push_str("\n== LOG ==\n");
        }
        let log = applog::tail(LOG_VIEW);
        text.push_str(if log.is_empty() { "(log is empty)" } else { &log });
        self.log_text = text;
        self.log_scroll = Scroll::default();
        self.page = Page::Log;
        self.to_end = true;
    }
}

fn theme_index(t: Theme) -> usize {
    match t {
        Theme::Auto => 0,
        Theme::Dark => 1,
        Theme::Light => 2,
    }
}

fn size_text(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / 1048576.0)
    } else {
        format!("{} KB", bytes.div_ceil(1024))
    }
}

/// Drawing and hit-testing for one frame, in content coordinates (y grows
/// down from the top of the scrolled page; `off` is the scroll offset).
struct Ctx<'a> {
    scene: &'a mut SceneInput,
    pal: Palette,
    u: f32,
    off: f32,
    view: Rect,
    tap: Option<(f32, f32)>,
    held: Option<(f32, f32)>,
    raw_tap: Option<(f32, f32)>,
    raw_held: Option<(f32, f32)>,
}

impl Ctx<'_> {
    fn screen(&self, r: Rect) -> Rect {
        r.offset(0.0, -self.off)
    }

    fn tapped(&self, r: Rect) -> bool {
        self.tap.is_some_and(|(x, y)| r.contains(x, y))
    }

    fn dim(&self) -> [f32; 4] {
        [self.pal.text[0], self.pal.text[1], self.pal.text[2], self.pal.text[3] * 0.62]
    }

    fn card_glass(&self, h: f32) -> GlassMaterial {
        let mut tint = self.pal.letter;
        tint[3] = (tint[3] * 0.8).min(1.0);
        let mut m = self.pal.key_glass(h, tint);
        m.radius = 20.0 * self.u;
        m.band = 12.0 * self.u;
        m.refraction = 12.0 * self.u;
        m.blur = 0.8;
        m
    }

    fn card(&mut self, r: Rect) {
        let s = self.screen(r);
        let m = self.card_glass(r.h);
        self.scene.list.shadow(s.offset(0.0, 3.0 * self.u), 20.0 * self.u, 10.0 * self.u, 8.0 * self.u, self.pal.shadow);
        self.scene.list.glass(s, &m);
    }

    fn text(&mut self, r: Rect, px: f32, color: [f32; 4], align: Align, s: &str) {
        let r = self.screen(r);
        self.scene.label(r, TextStyle::new(px * self.u, color).align(align), s);
    }

    /// Small glass pill with a label; true when tapped.
    fn pill(&mut self, r: Rect, label: &str, primary: bool) -> bool {
        let held = self.held.is_some_and(|(x, y)| r.contains(x, y));
        let s = self.screen(r);
        let mut tint = if primary { [self.pal.accent[0], self.pal.accent[1], self.pal.accent[2], 0.85] } else { self.pal.function };
        if held {
            tint[3] = (tint[3] + 0.2).min(1.0);
        }
        let mut m = self.pal.key_glass(r.h, tint);
        m.radius = r.h * 0.5;
        m.band = r.h * 0.4;
        m.refraction = r.h * 0.3;
        self.scene.list.glass(s, &m);
        let ink = if primary { [1.0, 1.0, 1.0, 1.0] } else { self.pal.text };
        self.scene.label(s, TextStyle::new(13.0 * self.u, ink).align(Align::Center), label);
        self.tapped(r)
    }

    fn dot(&mut self, cx: f32, cy: f32, on: bool) {
        let d = 10.0 * self.u;
        let c = if on { [0.20, 0.78, 0.42, 1.0] } else { [0.95, 0.62, 0.15, 1.0] };
        let r = self.screen(Rect::new(cx - d * 0.5, cy - d * 0.5, d, d));
        self.scene.list.solid(r, d * 0.5, c);
    }

    fn bar(&mut self, r: Rect, frac: f32) {
        let s = self.screen(r);
        self.scene.list.solid(s, r.h * 0.5, [self.pal.text[0], self.pal.text[1], self.pal.text[2], 0.14]);
        let w = (s.w * frac.clamp(0.0, 1.0)).max(r.h);
        self.scene.list.solid(Rect::new(s.x, s.y, w, s.h), r.h * 0.5, self.pal.accent);
    }
}

impl GlassApp for SettingsApp {
    fn frame(&mut self, input: &FrameInput, scene: &mut SceneInput) {
        let (w, h) = (input.width as f32, input.height as f32);
        let u = w / 360.0;
        let dt = input.dt;
        scene.text.set_arabic(true);

        if !self.mode_ready {
            self.mode_ready = true;
            self.mode = Spring::new(if self.dark(input) { 0.0 } else { 1.0 }, 160.0, 20.0);
        }
        self.mode.set_target(if self.dark(input) { 0.0 } else { 1.0 });
        self.mode.step(dt);
        let k = self.mode.value.clamp(0.0, 1.0);
        let pal = lively(Palette::dark(), true).mix(&lively(Palette::light(), false), k);

        // keep state that other threads or the system change
        let now = self.updates.lock().map(|g| g.clone()).unwrap_or(State::Idle);
        if now != self.shown {
            self.shown = now.clone();
            self.settle = 0.6;
        }
        if self.refresh {
            self.refresh = false;
            self.enabled = self.host.ime_enabled();
            self.selected = self.host.ime_selected();
        }
        self.settle = if input.touches.is_empty() { (self.settle - dt).max(0.0) } else { 0.6 };

        // finger feedback (highlight of the pressed button)
        for t in input.touches {
            match t.phase {
                Phase::Down => self.down = Some((t.id, t.x, t.y)),
                Phase::Up => {
                    if self.down.is_some_and(|(id, ..)| id == t.id) {
                        self.down = None;
                    }
                }
                _ => {}
            }
        }

        self.view_h = h;
        let top = 44.0 * u;
        let view = Rect::new(0.0, 0.0, w, h);
        let (scroll, content_h) = match self.page {
            Page::Main => (&mut self.scroll, self.content_h),
            Page::Log => (&mut self.log_scroll, self.log_h),
        };
        let tap = scroll.update(input.touches, view, content_h, dt, 10.0 * u);
        let off = scroll.offset;

        scene.blur_levels = 3;
        scene.uniforms.time = [input.time, dt, 1.0, 0.0];
        scene.uniforms.light = [-0.5, -0.85, 1.0, 0.0];
        pal.backdrop.apply(&mut scene.uniforms);
        scene.uniforms.begin_group(0.0);

        let tap_c = tap.map(|(x, y)| (x, y + off));
        let held_c = self.down.map(|(_, x, y)| (x, y + off));
        let held_raw = self.down.map(|(_, x, y)| (x, y));
        let mut cx = Ctx { scene, pal, u, off, view, tap: tap_c, held: held_c, raw_tap: tap, raw_held: held_raw };
        let pad = 16.0 * u;
        let cw = w - 2.0 * pad;

        match self.page {
            Page::Main => {
                let y = self.main_page(&mut cx, top, pad, cw);
                self.content_h = y + 48.0 * u;
            }
            Page::Log => {
                let back = self.log_page(&mut cx, top, pad, cw);
                if back {
                    self.page = Page::Main;
                }
            }
        }
        let _ = cx.view;
    }

    fn animating(&self) -> bool {
        // the backdrop drifts all the time; the render thread sleeps when the activity is hidden
        true
    }

    fn back(&mut self) -> bool {
        if self.page == Page::Log {
            self.page = Page::Main;
            self.settle = 0.6;
            return true;
        }
        false
    }
}

const ROW: f32 = 52.0;

fn rule(cx: &mut Ctx, x: f32, y: f32, w: f32) {
    let r = cx.screen(Rect::new(x, y, w, 1.0));
    cx.scene.list.solid(r, 0.0, [cx.pal.text[0], cx.pal.text[1], cx.pal.text[2], 0.10]);
}

fn section(cx: &mut Ctx, pad: f32, y: f32, title: &str) -> f32 {
    let u = cx.u;
    let c = cx.dim();
    cx.text(Rect::new(pad + 8.0 * u, y, 260.0 * u, 20.0 * u), 12.0, c, Align::Left, &title.to_uppercase());
    y + 22.0 * u
}

impl SettingsApp {
    /// One row with a label on the left; returns the row rect.
    fn row(cx: &mut Ctx, pad: f32, cw: f32, y: f32, i: usize, label: &str) -> Rect {
        let u = cx.u;
        let r = Rect::new(pad, y + i as f32 * ROW * u, cw, ROW * u);
        if i > 0 {
            rule(cx, pad + 14.0 * u, r.y, cw - 28.0 * u);
        }
        let ink = cx.pal.text;
        cx.text(Rect::new(pad + 16.0 * u, r.y, cw * 0.55, r.h), 15.0, ink, Align::Left, label);
        r
    }

    fn pill_at(cx: &mut Ctx, row: Rect, from_right: f32, w: f32, label: &str, primary: bool) -> bool {
        let u = cx.u;
        let r = Rect::new(row.x + row.w - (from_right + w) * u, row.y + (row.h - 32.0 * u) * 0.5, w * u, 32.0 * u);
        cx.pill(r, label, primary)
    }

    fn main_page(&mut self, cx: &mut Ctx, top: f32, pad: f32, cw: f32) -> f32 {
        let u = cx.u;
        let dt = 1.0 / 60.0;
        let text = cx.pal.text;
        let dim = cx.dim();
        let mut y = top;
        cx.text(Rect::new(pad + 6.0 * u, y, cw, 36.0 * u), 28.0, text, Align::Left, "MNX Keyboard");
        y += 38.0 * u;
        let ver = if crate::BUILD == 0 { format!("v{} dev", crate::VERSION) } else { format!("v{}.{}", crate::VERSION, crate::BUILD) };
        cx.text(Rect::new(pad + 6.0 * u, y, cw, 20.0 * u), 13.0, dim, Align::Left, &format!("Liquid glass keyboard  {ver}"));
        y += 34.0 * u;

        // setup
        y = section(cx, pad, y, "Setup");
        let card = Rect::new(pad, y, cw, 2.0 * ROW * u);
        cx.card(card);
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

        // appearance
        y = section(cx, pad, y, "Appearance");
        cx.card(Rect::new(pad, y, cw, 2.0 * ROW * u));
        let r = Self::row(cx, pad, cw, y, 0, "Theme");
        let seg = Rect::new(r.x + r.w - 14.0 * u - 176.0 * u, r.y + (r.h - 32.0 * u) * 0.5, 176.0 * u, 32.0 * u);
        if cx.tapped(seg) {
            let i = (((cx.tap.map_or(0.0, |t| t.0) - seg.x) / seg.w) * 3.0).floor().clamp(0.0, 2.0) as usize;
            self.theme.selected = i;
            let t = [Theme::Auto, Theme::Dark, Theme::Light][i];
            settings::update(|s| s.theme = t);
        }
        let seg_s = cx.screen(seg);
        self.theme.update(&[], seg_s, dt);
        let mut track = cx.pal.key_glass(seg.h, [cx.pal.function[0], cx.pal.function[1], cx.pal.function[2], 0.45]);
        track.blur = 0.5;
        self.theme.draw(&mut cx.scene.list, seg_s, u, &track, text);
        let r = Self::row(cx, pad, cw, y, 1, "Haptic feedback");
        if self.toggle_row(cx, r, 0) {
            let on = self.haptics.on;
            settings::update(|s| s.haptics = on);
        }
        y += 2.0 * ROW * u + 20.0 * u;

        // performance
        y = section(cx, pad, y, "Performance");
        cx.card(Rect::new(pad, y, cw, 2.0 * ROW * u));
        let r = Self::row(cx, pad, cw, y, 0, "Keep compiled shaders");
        if self.toggle_row(cx, r, 1) {
            let on = self.cache.on;
            settings::update(|s| s.cache = on);
            mnx_glass::vk::cache::set_dir(on.then(|| self.host.data_dir()));
            log::info!("pipeline cache {}", if on { "on" } else { "off" });
        }
        let r = Self::row(cx, pad, cw, y, 1, "Shader cache");
        cx.text(Rect::new(r.x, r.y, r.w - 110.0 * u, r.h), 14.0, dim, Align::Right, &size_text(self.cache_size));
        if Self::pill_at(cx, r, 14.0, 80.0, "Clear", false) {
            mnx_glass::vk::cache::clear();
            self.refresh_info();
        }
        y += 2.0 * ROW * u + 20.0 * u;

        // logs
        y = section(cx, pad, y, "Logs");
        let rows = if self.has_crash { 3 } else { 2 };
        cx.card(Rect::new(pad, y, cw, rows as f32 * ROW * u));
        let r = Self::row(cx, pad, cw, y, 0, "Save log file");
        if self.toggle_row(cx, r, 2) {
            let on = self.logs.on;
            settings::update(|s| s.logs = on);
            applog::set_enabled(on);
        }
        let r = Self::row(cx, pad, cw, y, 1, "Log size");
        cx.text(Rect::new(r.x, r.y, r.w - 174.0 * u, r.h), 14.0, dim, Align::Right, &size_text(self.log_size));
        let clear = Self::pill_at(cx, r, 14.0, 70.0, "Clear", false);
        let view = Self::pill_at(cx, r, 92.0, 70.0, "View", true);
        if clear {
            applog::clear();
            self.refresh_info();
        }
        if view {
            self.open_log();
        }
        if self.has_crash {
            let r = Self::row(cx, pad, cw, y, 2, "Last crash recorded");
            cx.dot(pad + cw - 20.0 * u, r.y + r.h * 0.5, false);
            if Self::pill_at(cx, r, 40.0, 70.0, "View", false) {
                self.open_log();
            }
        }
        y += rows as f32 * ROW * u + 20.0 * u;

        // update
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
        cx.text(Rect::new(pad, y, cw, 20.0 * u), 12.0, dim, Align::Center, "Made with Rust and mnx-glass");
        y + 24.0 * u
    }

    /// Toggle at the right of `row`; `which` picks the switch. True when it flipped.
    fn toggle_row(&mut self, cx: &mut Ctx, row: Rect, which: usize) -> bool {
        let u = cx.u;
        let flip = cx.tapped(row);
        let t = match which {
            0 => &mut self.haptics,
            1 => &mut self.cache,
            _ => &mut self.logs,
        };
        if flip {
            t.on = !t.on;
        }
        let area = cx.screen(Rect::new(row.x, row.y, row.w - 14.0 * u, row.h));
        t.update(&[], area, u, 1.0 / 60.0);
        let glass = cx.pal.key_glass(32.0 * u, [1.0, 1.0, 1.0, 0.3]);
        t.draw(&mut cx.scene.list, area, u, cx.pal.accent, &glass);
        flip
    }

    /// The log page. True when "Back" was tapped.
    fn log_page(&mut self, cx: &mut Ctx, top: f32, pad: f32, cw: f32) -> bool {
        let u = cx.u;
        let text = cx.pal.text;
        let bar = top;
        // the header stays in place while the log scrolls under it
        let saved = (cx.off, cx.tap, cx.held);
        cx.off = 0.0;
        cx.tap = cx.raw_tap;
        cx.held = cx.raw_held;
        let back = cx.pill(Rect::new(pad, bar, 70.0 * u, 34.0 * u), "Back", false);
        if cx.pill(Rect::new(pad + cw - 70.0 * u, bar, 70.0 * u, 34.0 * u), "Clear", false) {
            applog::clear();
            applog::clear_crash();
            self.log_text = "(log is empty)".into();
            self.log_wrap = None;
            self.refresh_info();
        }
        cx.text(Rect::new(pad, bar, cw, 34.0 * u), 17.0, text, Align::Center, "Log");
        (cx.off, cx.tap, cx.held) = saved;
        let y0 = bar + 48.0 * u;
        let px = 10.0 * u;
        let lh = TextSystem::line_height(px);
        let inner = cw - 24.0 * u;
        let key = inner as u32;
        if self.log_wrap.as_ref().map(|w| w.0) != Some(key) {
            let lines = cx.scene.text.wrap(&self.log_text, px, inner);
            self.log_wrap = Some((key, lines));
        }
        let lines = self.log_wrap.as_ref().map(|w| w.1.clone()).unwrap_or_default();
        let body_h = lines.len() as f32 * lh + 24.0 * u;
        cx.card(Rect::new(pad, y0, cw, body_h));
        let dim = [text[0], text[1], text[2], 0.9];
        for (i, range) in lines.iter().enumerate() {
            let ly = y0 + 12.0 * u + i as f32 * lh;
            let sy = ly - cx.off;
            if sy + lh < 0.0 || sy > cx.view.h {
                continue;
            }
            let line = self.log_text.get(range.clone()).unwrap_or("");
            cx.text(Rect::new(pad + 12.0 * u, ly, inner, lh), 10.0, dim, Align::Left, line);
        }
        self.log_h = y0 + body_h + 48.0 * u;
        if self.to_end {
            // newest lines are at the bottom: start there
            self.to_end = false;
            self.log_scroll.offset = (self.log_h - self.view_h).max(0.0);
        }
        back
    }
}

/// The app's backdrop keeps its colour fields drifting (and, in Dark, the light streaks
/// and dot lattice of the library backdrop) so the glass always has something moving to refract.
fn lively(mut p: Palette, dark: bool) -> Palette {
    if dark {
        p.backdrop = Backdrop::dark();
        p.backdrop.motion = 1.8;
    } else {
        p.backdrop.motion = 1.8;
        p.backdrop.dots = -0.018;
    }
    p
}
