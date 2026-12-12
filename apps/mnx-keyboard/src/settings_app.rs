// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! The app: four pages behind an iOS-style floating tab bar (the library's TabBar with its
//! liquid selection lens). Each page does one job:
//!   Home    keyboard status, enable/choose, updates
//!   Look    theme, glass editor with live preview, see-through blur
//!   System  motion, haptics, shader cache, memory
//!   Logs    log switch, size, send to GitHub, the log itself
//! Cards are liquid glass on a scrolling page; the bar floats above the content.

use crate::applog;
use crate::host::Host;
use crate::palette::Palette;
use crate::settings::{self, Theme};
use crate::update::{self, State};
use mnx_glass::anim::Spring;
use mnx_glass::ui::largetitle;
use mnx_glass::app::{FrameInput, GlassApp};
use mnx_glass::glass::{Appearance, GlassMaterial, SceneInput};
use mnx_glass::input::{Phase, Touch};
use mnx_glass::text::{Align, TextStyle, TextSystem};
use mnx_glass::ui::{Icon, Rect, Scroll, Segmented, Slider, Tab, TabBar, TabEvent, Toggle};
use std::sync::Arc;

const THEMES: &[&str] = &["Auto", "Dark", "Light"];
/// Dots that pick the demo scene (also the dominant colour of each scene).
const DEMO_DOTS: [[f32; 4]; 4] = [[0.95, 0.40, 0.45, 1.0], [0.10, 0.55, 0.75, 1.0], [0.25, 0.85, 0.55, 1.0], [0.95, 0.90, 0.80, 1.0]];
const STYLES: &[&str] = &["Liquid", "Frosted"];
const BGS: &[&str] = &["Black", "Aurora", "Photo"];
const TABS: &[Tab] = &[Tab { icon: Icon::Home, label: "Home" }, Tab { icon: Icon::Drop, label: "Look" }, Tab { icon: Icon::Sliders, label: "System" }, Tab { icon: Icon::Grid, label: "Logs" }];
/// Bytes of log text shown on the Logs page and sent in a report.
const LOG_VIEW: u64 = 14 * 1024;
const REPO: &str = "monsif205/MNX-KEYBOARD";

const PAGE_TITLES: [&str; 4] = ["MNX Keyboard", "Look", "System", "Logs"];
/// Status bar height kept clear of content, in dp-like units.
const SAFE: f32 = 34.0;
const HOME: usize = 0;
const LOOK: usize = 1;
const SYSTEM: usize = 2;
const LOGS: usize = 3;

/// Indexes of the switches.
const T_HAPTICS: usize = 0;
const T_CACHE: usize = 1;
const T_LOGS: usize = 2;
const T_BLUR: usize = 3;
const T_MOTION: usize = 4;
const T_GREET: usize = 5;

pub struct SettingsApp {
    host: Arc<dyn Host>,
    tabs: TabBar,
    scrolls: [Scroll; 4],
    heights: [f32; 4],
    mode: Spring,
    mode_ready: bool,
    theme: Segmented,
    toggles: [Toggle; 6],
    sliders: [Slider; 5],
    bgseg: Segmented,
    styleseg: Segmented,
    wall_dim: Slider,
    /// Waiting for the picture chooser: the photo file stamp before it opened.
    picking: Option<u64>,
    /// The first-run name question was already considered.
    name_checked: bool,
    updates: update::Shared,
    shown: State,
    enabled: bool,
    selected: bool,
    refresh: bool,
    log_text: String,
    down: Option<(i32, f32, f32)>,
    settle: f32,
    view_h: f32,
    to_end: bool,
    bars_light: Option<bool>,
    has_crash: bool,
    log_size: u64,
    cache_size: u64,
    log_entries: Vec<logview::Entry>,
    log_key: u32,
    log_counts: (usize, usize, usize),
    /// A short message above the tab bar and how long it stays.
    toast: Option<(String, f32)>,
    /// Page change: slide spring (1 = a full push to the side) and the page shown last frame.
    slide: Spring,
    shown_page: usize,
    /// Seconds since the page appeared (drives the staggered entrance).
    enter: f32,
    /// Recent frame times in ms for the live graph, newest last.
    frames: [f32; 36],
    /// Words the keyboard has learned (from its file).
    words: usize,
    /// Memory in use, read once a second.
    ram: u64,
    ram_sec: u32,
}

impl SettingsApp {
    pub fn new(host: Arc<dyn Host>) -> Self {
        let s = settings::get();
        let mut app = Self {
            enabled: host.ime_enabled(),
            selected: host.ime_selected(),
            host,
            tabs: TabBar::new(TABS),
            scrolls: Default::default(),
            heights: [1000.0; 4],
            mode: Spring::new(0.0, 160.0, 20.0),
            mode_ready: false,
            theme: Segmented::new(THEMES, theme_index(s.theme)),
            toggles: [Toggle::new(s.haptics), Toggle::new(s.cache), Toggle::new(s.logs), Toggle::new(s.blur), Toggle::new(s.motion), Toggle::new(s.greet)],
            sliders: [Slider::new("Frost", 0.0, 100.0, s.frost as f32, 0), Slider::new("Bend", 0.0, 100.0, s.bend as f32, 0), Slider::new("Shine", 0.0, 100.0, s.shine as f32, 0), Slider::new("Corners", 0.0, 100.0, s.round as f32, 0), Slider::new("Tone", 0.0, 100.0, s.tone as f32, 0)],
            bgseg: Segmented::new(BGS, s.bg as usize),
            styleseg: Segmented::new(STYLES, s.style as usize),
            wall_dim: Slider::new("Dim", 0.0, 100.0, s.wall_dim as f32, 0),
            picking: None,
            name_checked: false,
            updates: update::shared(),
            shown: State::Idle,
            refresh: false,
            log_text: String::new(),
            down: None,
            settle: 0.6,
            view_h: 800.0,
            to_end: false,
            bars_light: None,
            has_crash: false,
            log_size: 0,
            cache_size: 0,
            log_entries: Vec::new(),
            log_key: 0,
            log_counts: (0, 0, 0),
            toast: None,
            slide: Spring::ios(0.0, 0.5, 0.86),
            shown_page: 0,
            enter: 0.0,
            frames: [0.0; 36],
            words: 0,
            ram: 0,
            ram_sec: u32::MAX,
        };
        app.refresh_info();
        app
    }

    fn refresh_info(&mut self) {
        self.has_crash = applog::crash_report().is_some();
        self.log_size = applog::size();
        self.cache_size = mnx_glass::vk::cache::size();
        self.words = std::fs::read_to_string(self.host.data_dir().join("learned.txt")).map_or(0, |t| t.lines().filter(|l| l.starts_with("w\t")).count());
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

    /// Shows page `i` (also used by the headless renderer).
    pub fn select_tab(&mut self, i: usize) {
        let i = i.min(TABS.len() - 1);
        self.tabs.selected = i;
        if i == LOGS {
            self.load_log();
        }
        self.settle = 0.6;
    }

    /// Opens the Logs page scrolled to the newest lines.
    /// Scroll the current page to `px` (headless renders of the collapsed title).
    pub fn scroll_to(&mut self, px: f32) {
        self.scrolls[self.tabs.selected].offset = px;
    }

    pub fn open_log(&mut self) {
        self.select_tab(LOGS);
    }

    fn load_log(&mut self) {
        let mut text = String::new();
        if let Some(c) = applog::crash_report() {
            text.push_str("== LAST CRASH ==\n");
            text.push_str(&c);
            text.push_str("\n== LOG ==\n");
        }
        let log = applog::tail(LOG_VIEW);
        text.push_str(if log.is_empty() { "(log is empty)" } else { &log });
        self.log_text = text;
        self.log_entries = logview::parse(&self.log_text);
        self.log_key = 0;
        let count = |l: u8| self.log_entries.iter().filter(|e| e.level == l).count();
        self.log_counts = (count(3), count(2), self.log_entries.len());
        self.scrolls[LOGS] = Scroll::default();
        self.refresh_info();
    }

    fn say(&mut self, msg: &str) {
        self.toast = Some((msg.to_string(), 2.4));
    }

    /// Copies the log and opens a prefilled GitHub issue; the person pastes the log into it.
    fn send_report(&mut self) {
        let ver = version_text();
        let mut text = format!("MNX Keyboard {ver}\n\n");
        if let Some(c) = applog::crash_report() {
            text.push_str("== LAST CRASH ==\n");
            text.push_str(&c);
            text.push('\n');
        }
        text.push_str("== LOG ==\n");
        text.push_str(&applog::tail(LOG_VIEW));
        self.host.copy_text(&text);
        let body = format!("Version: {ver}\n\nWhat happened:\n\n\nLog (copied to the clipboard, paste it here):\n```\n\n```\n");
        let url = format!("https://github.com/{REPO}/issues/new?title={}&body={}", encode("Log report"), encode(&body));
        self.host.open_url(&url);
        self.say("Log copied. Paste it in the issue.");
    }
}

/// Material of the floating bars and the pill: same style and tone as the keyboard keys.
fn bar_mat(look: Appearance) -> GlassMaterial {
    let set = settings::get();
    let mut m = GlassMaterial::bar(look, set.style);
    m.sheen = set.tone as f32 / 100.0;
    m
}

fn version_text() -> String {
    if crate::BUILD == 0 {
        format!("v{} dev", crate::VERSION)
    } else {
        format!("v{}.{}", crate::VERSION, crate::BUILD)
    }
}

/// Percent-encoding for a URL query value.
fn encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Memory the process holds right now, in bytes (from /proc/self/status).
fn resident_bytes() -> u64 {
    let Ok(t) = std::fs::read_to_string("/proc/self/status") else { return 0 };
    t.lines().find_map(|l| l.strip_prefix("VmRSS:")).and_then(|v| v.split_whitespace().next()).and_then(|n| n.parse::<u64>().ok()).map_or(0, |kb| kb * 1024)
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
    dt: f32,
    touches: &'a [Touch],
    tap: Option<(f32, f32)>,
    held: Option<(f32, f32)>,
    /// Seconds since start (for things that breathe).
    t: f32,
    /// Sideways slide while pages change, in pixels.
    dx: f32,
    /// Extra downward shift for the block being drawn (entrance rise).
    shift: f32,
    /// Left edge of the page column (landscape centres it).
    col_x: f32,
    /// Seconds since the page appeared, and the next block number (entrance order).
    enter: f32,
    blk: usize,
}

impl Ctx<'_> {
    fn screen(&self, r: Rect) -> Rect {
        r.offset(self.dx, self.shift - self.off)
    }

    fn tapped(&self, r: Rect) -> bool {
        self.tap.is_some_and(|(x, y)| r.contains(x, y))
    }

    fn dim(&self) -> [f32; 4] {
        [self.pal.text[0], self.pal.text[1], self.pal.text[2], self.pal.text[3] * 0.62]
    }


    /// Grouped-list cell as in iOS: a solid rounded block (secondarySystemGroupedBackground),
    /// #1C1C1E on dark and white on light. Glass is kept for the bar and the controls.
    fn card(&mut self, r: Rect) {
        self.card_r(r, 20.0);
    }

    /// Flat grouped surface with its own corner radius (no shadow: only floating things cast one).
    fn card_r(&mut self, r: Rect, radius: f32) {
        let s = self.screen(r);
        let k = if self.pal.text[0] > 0.5 { 0.0 } else { 1.0 };
        let c = 0.0116 + (1.0 - 0.0116) * k;
        // content layer: the floating glass (bar, pill) refracts the cards under it while they scroll
        self.scene.content.solid(s, radius * self.u, [c, c, c * 1.02, 1.0]);
    }

    /// Bold text (numbers, headings).
    fn text_b(&mut self, r: Rect, px: f32, color: [f32; 4], align: Align, s: &str) {
        let r = self.screen(r);
        self.scene.label(r, TextStyle::new(px * self.u, color).bold().align(align), s);
    }

    /// Leaning text (quiet hints and sub titles).
    fn text_i(&mut self, r: Rect, px: f32, color: [f32; 4], align: Align, s: &str) {
        let r = self.screen(r);
        self.scene.label(r, TextStyle::new(px * self.u, color).italic().align(align), s);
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
        m.band = r.h * 0.3;
        m.refraction = r.h * 0.12;
        self.scene.list.glass(s, &m);
        let ink = if primary { self.pal.accent_ink } else { self.pal.text };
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

    /// A labelled slider in `area` (content coordinates). True when the value changed.
    fn slider(&mut self, area: Rect, sl: &mut Slider) -> bool {
        let u = self.u;
        let screen = self.screen(area);
        let changed = sl.update(self.touches, screen, u, self.dt);
        let text = self.pal.text;
        let dim = self.dim();
        self.scene.label(Rect::new(screen.x, screen.y, screen.w * 0.6, 22.0 * u), TextStyle::new(14.0 * u, text).align(Align::Left), sl.label);
        self.scene.label(Rect::new(screen.x, screen.y, screen.w, 22.0 * u), TextStyle::new(13.0 * u, dim).align(Align::Right), &format!("{}", sl.value.round() as i32));
        let track = Slider::track(screen, u);
        self.scene.list.solid(track, track.h * 0.5, [text[0], text[1], text[2], 0.16]);
        self.scene.list.solid(Rect::new(track.x, track.y, track.w * sl.fraction(), track.h), track.h * 0.5, self.pal.accent);
        let d = if sl.is_dragging() { 24.0 } else { 20.0 } * u;
        let cx = track.x + track.w * sl.fraction();
        let k = Rect::new(cx - d * 0.5, track.y + track.h * 0.5 - d * 0.5, d, d);
        self.scene.list.shadow(k.offset(0.0, 1.5 * u), d * 0.5, 4.0 * u, d * 0.3, [0.0, 0.0, 0.0, 0.35]);
        let mut m = self.pal.key_glass(d, [1.0, 1.0, 1.0, 0.55]);
        m.radius = d * 0.5;
        m.band = d * 0.5;
        m.refraction = d * 0.3;
        self.scene.list.glass(k, &m);
        changed
    }
}

impl GlassApp for SettingsApp {
    fn frame(&mut self, input: &FrameInput, scene: &mut SceneInput) {
        let (w, h) = (input.width as f32, input.height as f32);
        // units follow the short side, so landscape is not a giant portrait; the page is a centred column
        let u = w.min(h) / 360.0;
        let colw = w.min(560.0 * u);
        let x0 = (w - colw) * 0.5;
        let dt = input.dt;
        scene.text.set_arabic(true);
        if let Some(before) = self.picking {
            let now = crate::wallpaper::stamp(&self.host.data_dir());
            if now != 0 && now != before {
                self.picking = None;
                settings::update(|s| s.bg = 2);
                self.bgseg.selected = 2;
                self.say("Keyboard photo is ready");
            }
        }
        // first run: the name is asked one time only (system dialog, can be skipped)
        if !self.name_checked && input.time > 0.8 {
            self.name_checked = true;
            let dir = self.host.data_dir();
            if !settings::name_asked(&dir) && settings::name().is_empty() {
                settings::mark_name_asked(&dir);
                self.host.ask_name();
            }
        }
        let set = settings::get();

        if !self.mode_ready {
            self.mode_ready = true;
            self.mode = Spring::new(if self.dark(input) { 0.0 } else { 1.0 }, 160.0, 20.0);
        }
        self.mode.set_target(if self.dark(input) { 0.0 } else { 1.0 });
        self.mode.step(dt);
        let light = self.mode.value > 0.5;
        if self.bars_light != Some(light) {
            self.bars_light = Some(light);
            self.host.bars(light);
        }
        let k = self.mode.value.clamp(0.0, 1.0);
        let mut pal = Palette::dark_black().themed(set.accent).mix(&Palette::light().themed(set.accent), k);
        // Apple grouped style: flat page colour (black / systemGroupedBackground), no aurora
        let page_col = [0.0 + 0.887 * k, 0.0 + 0.887 * k, 0.0 + 0.93 * k];
        pal.backdrop.top = page_col;
        pal.backdrop.bottom = page_col;
        pal.backdrop.blobs = [([0.0; 3], 0.0); 4];
        pal.backdrop.dots = 0.0;
        pal.backdrop.streaks = 0.0;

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
        if let Some((_, t)) = &mut self.toast {
            *t -= dt;
        }
        if self.toast.as_ref().is_some_and(|t| t.1 <= 0.0) {
            self.toast = None;
        }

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
        let pad = x0 + 16.0 * u;
        let cw = colw - 32.0 * u;
        // the floating bar: its position, and the part of the screen the page may use
        let bar_h = TabBar::height(u);
        let mut bar_area = TabBar::place(colw, h, u);
        bar_area.x += x0;
        let before = self.tabs.selected;
        match self.tabs.update(input.touches, bar_area, dt) {
            TabEvent::Selected(i) => {
                if i == LOGS && before != LOGS {
                    self.load_log();
                }
            }
            TabEvent::None => {}
        }
        let page = self.tabs.selected;
        if page != self.shown_page {
            // iOS push: the new page arrives from the side on a spring
            let dir = if page > self.shown_page { 1.0 } else { -1.0 };
            self.slide.value = dir * 0.30;
            self.slide.velocity = 0.0;
            self.shown_page = page;
            self.enter = 0.0;
        }
        self.slide.set_target(0.0);
        self.slide.step(dt);
        self.enter += dt;
        self.frames.rotate_left(1);
        self.frames[35] = (dt * 1000.0).clamp(0.0, 60.0);
        let view = Rect::new(0.0, 0.0, w, bar_area.y - 6.0 * u);
        let slider_busy = self.sliders.iter().any(|s| s.is_dragging());
        let content_h = self.heights[page];
        let touches_for_scroll: &[Touch] = if slider_busy { &[] } else { input.touches };
        let tap = self.scrolls[page].update(touches_for_scroll, view, content_h, dt, 10.0 * u);
        let tap = tap.filter(|(_, y)| *y < view.h);
        let off = self.scrolls[page].offset;

        scene.blur_levels = 3;
        scene.uniforms.time = [input.time, dt, 1.0, 0.0];
        scene.uniforms.light = [-0.5, -0.85, 1.0, 0.0];
        pal.backdrop.apply(&mut scene.uniforms);
        scene.uniforms.backdrop[0] = if pal.text[0] < 0.5 { 1.0 } else { 0.0 };
        scene.uniforms.begin_group(0.0);

        let moving = self.slide.value.abs() > 0.02;
        let tap = tap.filter(|_| !moving);
        let tap_c = tap.map(|(x, y)| (x, y + off));
        let held_c = self.down.map(|(_, x, y)| (x, y + off));
        let mut cx = Ctx { scene, pal, u, off, view, dt, touches: input.touches, tap: tap_c, held: held_c, t: input.time, dx: self.slide.value * w, shift: 0.0, col_x: x0, enter: self.enter, blk: 0 };
        let top = 0.0;
        let end = match page {
            HOME => self.home_page(&mut cx, top, pad, cw),
            LOOK => self.look_page(&mut cx, top, pad, cw),
            SYSTEM => self.system_page(&mut cx, top, pad, cw),
            _ => self.logs_page(&mut cx, top, pad, cw),
        };
        // room under the last card for the floating bar
        self.heights[page] = end + bar_h + 44.0 * u;
        if page == LOGS && self.to_end {
            self.to_end = false;
            let max = (self.heights[LOGS] - view.h).max(0.0);
            self.scrolls[LOGS].offset = max;
        }
        let pal = cx.pal;
        cx.dx = 0.0;
        cx.shift = 0.0;

        // the title moves up into a small floating pill when the page scrolls
        let look_bar = if k > 0.5 { Appearance::Light } else { Appearance::Dark };
        let pill_glass = bar_mat(look_bar);
        // content never runs under the status bar; the pill sits just below it
        let safe = SAFE * u;
        cx.scene.list.solid(Rect::new(0.0, 0.0, w, safe), 0.0, [page_col[0], page_col[1], page_col[2], 1.0]);
        float_bar(cx.scene, w, x0, u, off, PAGE_TITLES[page], &pill_glass, pal.text);

        // floating tab bar above the page, and the toast above it
        // the bar uses the library's iOS glass: milky and bright on light, smoky on dark
        let look = if k > 0.5 { Appearance::Light } else { Appearance::Dark };
        let bar_glass = bar_mat(look);
        self.tabs.draw(&mut cx.scene.list, bar_area, u, &bar_glass);
        if let Some((msg, t)) = &self.toast {
            let a = (*t / 0.4).clamp(0.0, 1.0);
            let r = Rect::new(pad + 16.0 * u, bar_area.y - 52.0 * u, cw - 32.0 * u, 38.0 * u);
            let mut m = pal.key_glass(r.h, [pal.function[0], pal.function[1], pal.function[2], pal.function[3] * a]);
            m.radius = r.h * 0.5;
            cx.scene.list.glass(r, &m);
            cx.scene.label(r, TextStyle::new(13.0 * u, [pal.text[0], pal.text[1], pal.text[2], a]).align(Align::Center), msg);
        }
    }

    fn animating(&self) -> bool {
        // the render thread sleeps when the activity is hidden; with motion off the page only
        // redraws while something moves
        settings::get().motion || self.settle > 0.0 || self.toast.is_some() || self.slide.value.abs() > 0.001 || self.enter < 1.4
    }

    fn back(&mut self) -> bool {
        if self.tabs.selected != HOME {
            self.select_tab(HOME);
            return true;
        }
        false
    }
}

mod home;
mod logview;

const ROW: f32 = 52.0;

/// The small title pill grows out of the large title itself: the glass forms around the big
/// word, then the word shrinks and the glass glides to its resting place under the status bar.
fn float_bar(scene: &mut SceneInput, w: f32, col_x: f32, u: f32, offset: f32, title: &str, m: &GlassMaterial, ink: [f32; 4]) {
    let c = largetitle::collapse(offset, u);
    let k = ((c - 0.25) / 0.75).clamp(0.0, 1.0);
    if k <= 0.0 {
        return;
    }
    let e = k * k * (3.0 - 2.0 * k);
    // where the large title is right now, and where the pill rests
    let big_w = scene.measure(title, 36.0 * u) + 16.0 * u;
    let from = Rect::new(col_x + 12.0 * u, largetitle::TOP * u - offset.max(0.0) * 0.55 - 2.0 * u, big_w, 52.0 * u);
    let small_w = scene.measure(title, 17.0 * u) + 44.0 * u;
    let to = Rect::new((w - small_w) * 0.5, (SAFE + 6.0) * u, small_w, 38.0 * u);
    let lerp = |a: f32, b: f32| a + (b - a) * e;
    let r = Rect::new(lerp(from.x, to.x), lerp(from.y, to.y), lerp(from.w, to.w), lerp(from.h, to.h));
    // the shadow comes in last: a thing only casts one once it floats
    let lift = ((e - 0.5) * 2.0).clamp(0.0, 1.0);
    if lift > 0.0 {
        scene.list.glass_shadow(r, r.h * 0.5, 14.0 * u, (0.0, 5.0 * u), 0.35 * lift, 0.55);
    }
    scene.list.glass(r, &GlassMaterial { radius: r.h * 0.5, band: r.h * 0.5, ..*m });
    // the word itself shrinks into the pill: same text, same place, smaller each frame
    let px = lerp(36.0, 17.0) * u;
    scene.label(Rect::new(r.x, r.y, r.w, r.h), TextStyle::new(px, ink).bold().align(Align::Center), title);
}

/// Entrance of the `i`-th block of a page: it rises into place, one after another.
fn rise(enter: f32, _i: usize, u: f32) -> f32 {
    // one plain settle for the whole page (no per-block stagger): everything drops together
    let t = (enter / 0.45).clamp(0.0, 1.0);
    let e = 1.0 - (1.0 - t).powi(3);
    (1.0 - e) * 14.0 * u
}

fn rule(cx: &mut Ctx, x: f32, y: f32, w: f32) {
    let r = cx.screen(Rect::new(x, y, w, 1.0));
    cx.scene.list.solid(r, 0.0, [cx.pal.text[0], cx.pal.text[1], cx.pal.text[2], 0.10]);
}

fn section(cx: &mut Ctx, pad: f32, y: f32, title: &str) -> f32 {
    let u = cx.u;
    cx.shift = rise(cx.enter, cx.blk, u);
    cx.blk += 1;
    let c = cx.dim();
    cx.text_b(Rect::new(pad + 8.0 * u, y, 260.0 * u, 20.0 * u), 12.0, c, Align::Left, &title.to_uppercase());
    y + 22.0 * u
}

/// Big page title (iOS large title): it scrolls at half speed and fades, and the page hands
/// over to the small floating title. Returns the y where the page content starts.
fn title(cx: &mut Ctx, _pad: f32, _cw: f32, _y: f32, head: &str, sub: &str) -> f32 {
    let u = cx.u;
    let w = cx.view.w;
    let text = cx.pal.text;
    let dim = cx.dim();
    let c = largetitle::collapse(cx.off, u);
    // from a quarter of the way the pill carries the word
    let a0 = if c < 0.25 { 1.0 } else { 0.0 };
    if a0 > 0.0 {
        let y = largetitle::TOP * u - cx.off.max(0.0) * 0.55 + (-cx.off).max(0.0);
        let sc = 1.0 + (-cx.off).max(0.0) / (400.0 * u);
        let col = [text[0], text[1], text[2], text[3] * a0];
        cx.scene.label(Rect::new(cx.col_x + 20.0 * u, y, w - 40.0 * u, 48.0 * u * sc), TextStyle::new(36.0 * u * sc, col).bold(), head);
    }
    let a = (1.0 - largetitle::collapse(cx.off, u) * 1.6).clamp(0.0, 1.0);
    if a > 0.0 {
        let y = (largetitle::TOP + 46.0) * u - cx.off.max(0.0) * 0.55 + (-cx.off).max(0.0);
        let col = [dim[0], dim[1], dim[2], dim[3] * a];
        cx.scene.label(Rect::new(cx.col_x + 20.0 * u + cx.dx, y, w - 40.0 * u, 20.0 * u), TextStyle::new(13.0 * u, col).italic().align(Align::Left), sub);
    }
    (largetitle::TOP + 84.0) * u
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
        cx.text(Rect::new(pad + 16.0 * u, r.y, cw * 0.62, r.h), 15.0, ink, Align::Left, label);
        r
    }

    fn pill_at(cx: &mut Ctx, row: Rect, from_right: f32, w: f32, label: &str, primary: bool) -> bool {
        let u = cx.u;
        let r = Rect::new(row.x + row.w - (from_right + w) * u, row.y + (row.h - 32.0 * u) * 0.5, w * u, 32.0 * u);
        cx.pill(r, label, primary)
    }

    /// Toggle at the right of `row`; `which` picks the switch. True when it flipped.
    fn toggle_row(&mut self, cx: &mut Ctx, row: Rect, which: usize) -> bool {
        let u = cx.u;
        let flip = cx.tapped(row);
        let t = &mut self.toggles[which];
        if flip {
            t.on = !t.on;
        }
        let area = cx.screen(Rect::new(row.x, row.y, row.w - 14.0 * u, row.h));
        t.update(&[], area, u, cx.dt);
        let glass = cx.pal.key_glass(32.0 * u, [1.0, 1.0, 1.0, 0.3]);
        t.draw(&mut cx.scene.list, area, u, cx.pal.accent, &glass);
        flip
    }

    // ---- Look ------------------------------------------------------------

    /// Colourful scene for the demo, drawn in the content layer so the glass above really bends it.
    fn demo_scene(&mut self, cx: &mut Ctx, r: Rect, which: usize) {
        let u = cx.u;
        // base colour, then three discs (x, y, radius as fractions of the card, colour)
        let scenes: [([f32; 4], [(f32, f32, f32, [f32; 4]); 3]); 4] = [
            ([0.09, 0.07, 0.20, 1.0], [(0.22, 0.35, 0.30, [0.90, 0.28, 0.40, 1.0]), (0.78, 0.65, 0.34, [0.95, 0.60, 0.20, 1.0]), (0.55, 0.25, 0.20, [0.25, 0.70, 0.95, 1.0])]),
            ([0.02, 0.14, 0.26, 1.0], [(0.25, 0.60, 0.32, [0.05, 0.65, 0.80, 1.0]), (0.70, 0.30, 0.26, [0.85, 0.95, 1.00, 1.0]), (0.85, 0.75, 0.30, [0.10, 0.30, 0.70, 1.0])]),
            ([0.02, 0.05, 0.09, 1.0], [(0.30, 0.40, 0.34, [0.15, 0.85, 0.50, 1.0]), (0.72, 0.55, 0.30, [0.50, 0.30, 0.90, 1.0]), (0.50, 0.80, 0.22, [0.10, 0.60, 0.80, 1.0])]),
            ([0.93, 0.92, 0.88, 1.0], [(0.22, 0.40, 0.28, [0.90, 0.25, 0.25, 1.0]), (0.70, 0.35, 0.30, [0.20, 0.45, 0.90, 1.0]), (0.80, 0.80, 0.22, [0.98, 0.80, 0.15, 1.0])]),
        ];
        let (base, discs) = &scenes[which.min(3)];
        let s = cx.screen(r);
        cx.scene.content.solid(s, 22.0 * u, *base);
        for (fx, fy, fr, col) in discs {
            let rad = fr * r.h;
            let c = cx.screen(Rect::new(r.x + fx * r.w - rad, r.y + fy * r.h - rad, 2.0 * rad, 2.0 * rad));
            cx.scene.content.solid(c, rad.min(c.w * 0.5), *col);
        }
        // thin bars: the bending of straight lines under glass is the clearest sign of refraction
        let ink = if which == 3 { [0.1, 0.1, 0.12, 0.55] } else { [1.0, 1.0, 1.0, 0.55] };
        for k in 0..9 {
            let x = r.x + (k as f32 + 0.5) * r.w / 9.0;
            cx.scene.content.solid(cx.screen(Rect::new(x, r.y + 14.0 * u, 2.0 * u, r.h - 28.0 * u)), 0.0, ink);
        }
    }

    fn look_page(&mut self, cx: &mut Ctx, top: f32, pad: f32, cw: f32) -> f32 {
        let u = cx.u;
        let text = cx.pal.text;
        let dim = cx.dim();
        let mut y = title(cx, pad, cw, top, "Look", "Colours and glass of the keyboard");

        y = section(cx, pad, y, "Theme");
        cx.card(Rect::new(pad, y, cw, ROW * u));
        let r = Self::row(cx, pad, cw, y, 0, "Theme");
        let seg = Rect::new(r.x + r.w - 14.0 * u - 176.0 * u, r.y + (r.h - 32.0 * u) * 0.5, 176.0 * u, 32.0 * u);
        if cx.tapped(seg) {
            let i = (((cx.tap.map_or(0.0, |t| t.0) - seg.x) / seg.w) * 3.0).floor().clamp(0.0, 2.0) as usize;
            self.theme.selected = i;
            let t = [Theme::Auto, Theme::Dark, Theme::Light][i];
            settings::update(|s| s.theme = t);
        }
        let seg_s = cx.screen(seg);
        self.theme.update(&[], seg_s, cx.dt);
        let mut track = cx.pal.key_glass(seg.h, [cx.pal.function[0], cx.pal.function[1], cx.pal.function[2], 0.45]);
        track.blur = 0.5;
        self.theme.draw(&mut cx.scene.list, seg_s, u, &track, text);
        y += ROW * u + 20.0 * u;

        // demo: a scene under real glass; the keys use the same material as the keyboard
        y = section(cx, pad, y, "Demo");
        let demo_h = 176.0 * u;
        let dr = Rect::new(pad, y, cw, demo_h);
        let dm = settings::get().demo as usize;
        self.demo_scene(cx, dr, dm);
        let kh = 56.0 * u;
        let gap = 8.0 * u;
        let n = 4.0;
        let kw = (cw - 24.0 * u - gap * (n - 1.0)) / n;
        let labels = ["q", "w", "e", "r"];
        for (i, l) in labels.iter().enumerate() {
            let r = Rect::new(pad + 12.0 * u + i as f32 * (kw + gap), y + 20.0 * u, kw, kh);
            let m = cx.pal.key_glass(r.h, cx.pal.letter);
            let s = cx.screen(r);
            cx.scene.list.glass(s, &m);
            cx.scene.label(s, TextStyle::new(22.0 * u, text).align(Align::Center), l);
        }
        // a wide pill and a round button, so bars and buttons are judged too
        let pill = Rect::new(pad + 12.0 * u, y + 20.0 * u + kh + 12.0 * u, cw * 0.55, 44.0 * u);
        let pm = cx.pal.key_glass(pill.h, cx.pal.function);
        let ps = cx.screen(pill);
        cx.scene.list.glass(ps, &pm);
        cx.scene.label(ps, TextStyle::new(15.0 * u, text).align(Align::Center), "Glass pill");
        // scene choice: four dots in the corner
        let dot = 22.0 * u;
        for k in 0..4usize {
            let r = Rect::new(pad + cw - 12.0 * u - (4 - k) as f32 * (dot + 8.0 * u) + 8.0 * u, y + demo_h - dot - 14.0 * u, dot, dot);
            if cx.tapped(r) {
                settings::update(|s| s.demo = k as u8);
            }
            let sr = cx.screen(r);
            let c = DEMO_DOTS[k];
            if dm == k {
                cx.scene.list.solid(Rect::new(sr.x - 3.0 * u, sr.y - 3.0 * u, dot + 6.0 * u, dot + 6.0 * u), (dot + 6.0 * u) * 0.5, [1.0, 1.0, 1.0, 0.9]);
            }
            cx.scene.list.solid(sr, dot * 0.5, c);
        }
        y += demo_h + 20.0 * u;

        y = section(cx, pad, y, "Glass");
        let base = y + 8.0 * u;
        let card_h = 8.0 * u + 7.0 * 52.0 * u;
        cx.card(Rect::new(pad, y, cw, card_h));
        let mut changed = false;
        for i in 0..5 {
            let area = Rect::new(pad + 18.0 * u, base + i as f32 * 52.0 * u, cw - 36.0 * u, 44.0 * u);
            let mut sl = std::mem::replace(&mut self.sliders[i], Slider::new("", 0.0, 1.0, 0.0, 0));
            changed |= cx.slider(area, &mut sl);
            self.sliders[i] = sl;
        }
        if changed {
            let v = [0, 1, 2, 3, 4].map(|i| self.sliders[i].value.round() as u8);
            settings::update(|s| {
                s.frost = v[0];
                s.bend = v[1];
                s.shine = v[2];
                s.round = v[3];
                s.tone = v[4];
            });
        }
        // style: clear liquid glass or frosted glass, for the keyboard and the app alike
        let srow = Rect::new(pad + 18.0 * u, base + 5.0 * 52.0 * u + 6.0 * u, cw - 36.0 * u, 36.0 * u);
        cx.text(Rect::new(srow.x, srow.y, srow.w * 0.4, srow.h), 14.0, text, Align::Left, "Style");
        let sseg = Rect::new(srow.x + srow.w - 190.0 * u, srow.y + 2.0 * u, 190.0 * u, 32.0 * u);
        if cx.tapped(sseg) {
            let i = (((cx.tap.map_or(0.0, |t| t.0) - sseg.x) / sseg.w) * 2.0).floor().clamp(0.0, 1.0) as usize;
            self.styleseg.selected = i;
            settings::update(|s| s.style = i as u8);
        }
        let sseg_s = cx.screen(sseg);
        self.styleseg.update(&[], sseg_s, cx.dt);
        let mut strack = cx.pal.key_glass(sseg.h, [cx.pal.function[0], cx.pal.function[1], cx.pal.function[2], 0.45]);
        strack.blur = 0.5;
        self.styleseg.draw(&mut cx.scene.list, sseg_s, u, &strack, text);
        let reset = Rect::new(pad + cw - 12.0 * u - 90.0 * u, base + 6.0 * 52.0 * u + 8.0 * u, 90.0 * u, 32.0 * u);
        cx.text(Rect::new(pad + 18.0 * u, base + 6.0 * 52.0 * u, cw * 0.55, 48.0 * u), 12.0, dim, Align::Left, "Applies instantly");
        if cx.pill(reset, "Reset", false) {
            let d = settings::Settings::default();
            settings::update(|s| {
                s.frost = d.frost;
                s.bend = d.bend;
                s.shine = d.shine;
                s.round = d.round;
                s.tone = d.tone;
                s.style = d.style;
            });
            for (i, v) in [d.frost, d.bend, d.shine, d.round, d.tone].iter().enumerate() {
                self.sliders[i].value = *v as f32;
            }
            self.styleseg.selected = d.style as usize;
        }
        y += card_h + 20.0 * u;

        y = section(cx, pad, y, "Welcome");
        cx.card(Rect::new(pad, y, cw, 2.0 * ROW * u));
        let r = Self::row(cx, pad, cw, y, 0, "Greet me by name");
        if self.toggle_row(cx, r, T_GREET) {
            let on = self.toggles[T_GREET].on;
            settings::update(|s| s.greet = on);
        }
        let nm = settings::name();
        let r = Self::row(cx, pad, cw, y, 1, if nm.is_empty() { "No name yet" } else { &nm });
        if Self::pill_at(cx, r, 14.0, 96.0, if nm.is_empty() { "Add" } else { "Change" }, false) {
            self.host.ask_name();
        }
        y += 2.0 * ROW * u + 20.0 * u;

        y = section(cx, pad, y, "Colours");
        let th_h = 64.0 * u;
        cx.card(Rect::new(pad, y, cw, th_h));
        const SWATCH: [[f32; 4]; 5] = [[0.22, 0.95, 0.66, 1.0], [0.0, 0.48, 1.0, 1.0], [0.49, 0.23, 0.93, 1.0], [0.36, 0.69, 0.98, 1.0], [0.0, 0.70, 0.65, 1.0]];
        let d = 34.0 * u;
        let gap = (cw - 5.0 * d) / 6.0;
        for (i, c) in SWATCH.iter().enumerate() {
            let r = Rect::new(pad + gap + (d + gap) * i as f32, y + (th_h - d) * 0.5, d, d);
            if cx.tapped(r) {
                settings::update(|s| s.accent = i as u8);
            }
            let sr = cx.screen(r);
            cx.scene.list.solid(sr, d * 0.5, *c);
            if settings::get().accent as usize == i {
                let ring = Rect::new(sr.x - 4.0 * u, sr.y - 4.0 * u, d + 8.0 * u, d + 8.0 * u);
                cx.scene.list.solid(ring, (d + 8.0 * u) * 0.5, [cx.pal.text[0], cx.pal.text[1], cx.pal.text[2], 0.18]);
                cx.scene.list.solid(sr, d * 0.5, *c);
            }
        }
        y += th_h + 20.0 * u;

        y = section(cx, pad, y, "Background");
        let bg_h = 2.0 * ROW * u + 52.0 * u;
        cx.card(Rect::new(pad, y, cw, bg_h));
        let r = Self::row(cx, pad, cw, y, 0, "Style");
        let seg = Rect::new(r.x + r.w - 14.0 * u - 176.0 * u, r.y + (r.h - 32.0 * u) * 0.5, 176.0 * u, 32.0 * u);
        if cx.tapped(seg) {
            let i = (((cx.tap.map_or(0.0, |t| t.0) - seg.x) / seg.w) * 3.0).floor().clamp(0.0, 2.0) as usize;
            self.bgseg.selected = i;
            settings::update(|s| s.bg = i as u8);
        }
        let seg_s = cx.screen(seg);
        self.bgseg.update(&[], seg_s, cx.dt);
        let mut track = cx.pal.key_glass(seg.h, [cx.pal.function[0], cx.pal.function[1], cx.pal.function[2], 0.45]);
        track.blur = 0.5;
        self.bgseg.draw(&mut cx.scene.list, seg_s, u, &track, text);
        let r = Self::row(cx, pad, cw, y, 1, if mnx_wall_exists(&self.host.data_dir()) { "Photo saved" } else { "No photo" });
        let have = mnx_wall_exists(&self.host.data_dir());
                if Self::pill_at(cx, r, 100.0, 130.0, "Photo / video", false) {
            self.picking = Some(crate::wallpaper::stamp(&self.host.data_dir()));
            self.host.pick_wallpaper();
        }
        if have && Self::pill_at(cx, r, 14.0, 76.0, "Remove", false) {
            crate::wallpaper::remove(&self.host.data_dir());
            settings::update(|s| s.bg = 0);
            self.bgseg.selected = 0;
        }
        let area = Rect::new(pad + 18.0 * u, y + 2.0 * ROW * u + 4.0 * u, cw - 36.0 * u, 44.0 * u);
        let mut sl = std::mem::replace(&mut self.wall_dim, Slider::new("", 0.0, 1.0, 0.0, 0));
        let ch = cx.slider(area, &mut sl);
        let dim_v = sl.value.round() as u8;
        self.wall_dim = sl;
        if ch {
            settings::update(|s| s.wall_dim = dim_v);
        }
        y += bg_h + 20.0 * u;

        y = section(cx, pad, y, "See through");
        cx.card(Rect::new(pad, y, cw, 2.0 * ROW * u));
        let r = Self::row(cx, pad, cw, y, 0, "Blur the app behind it");
        if self.toggle_row(cx, r, T_BLUR) {
            let on = self.toggles[T_BLUR].on;
            settings::update(|s| s.blur = on);
            self.say("Applies the next time the keyboard opens");
        }
        let r = Self::row(cx, pad, cw, y, 1, "Active now");
        let on = settings::see_through() && settings::get().blur;
        cx.dot(pad + cw - 20.0 * u, r.y + r.h * 0.5, on);
        let why = match settings::SEE_REASON.load(std::sync::atomic::Ordering::Relaxed) {
            1 => "Yes",
            2 => "Off in settings",
            3 => "Needs Android 12",
            4 => "Blocked by phone",
            _ => "Open the keyboard once",
        };
        cx.text(Rect::new(r.x, r.y, r.w - 44.0 * u, r.h), 14.0, dim, Align::Right, if on { "Yes" } else { why });
        y += 2.0 * ROW * u + 8.0 * u;
        cx.text(Rect::new(pad + 8.0 * u, y, cw - 16.0 * u, 34.0 * u), 12.0, dim, Align::Left, "If blocked: Settings > Developer options > Enable window blurs (some phones disable it to save battery).");
        y + 44.0 * u
    }

    // ---- System ----------------------------------------------------------

    fn system_page(&mut self, cx: &mut Ctx, top: f32, pad: f32, cw: f32) -> f32 {
        let u = cx.u;
        let dim = cx.dim();
        let mut y = title(cx, pad, cw, top, "System", "Battery, memory and feel");

        y = section(cx, pad, y, "Feel");
        cx.card(Rect::new(pad, y, cw, 2.0 * ROW * u));
        let r = Self::row(cx, pad, cw, y, 0, "Haptic feedback");
        if self.toggle_row(cx, r, T_HAPTICS) {
            let on = self.toggles[T_HAPTICS].on;
            settings::update(|s| s.haptics = on);
        }
        let r = Self::row(cx, pad, cw, y, 1, "Moving background");
        if self.toggle_row(cx, r, T_MOTION) {
            let on = self.toggles[T_MOTION].on;
            settings::update(|s| s.motion = on);
            self.settle = 0.6;
        }
        y += 2.0 * ROW * u + 20.0 * u;

        y = section(cx, pad, y, "Performance");
        cx.card(Rect::new(pad, y, cw, 3.0 * ROW * u));
        let r = Self::row(cx, pad, cw, y, 0, "Keep compiled shaders");
        if self.toggle_row(cx, r, T_CACHE) {
            let on = self.toggles[T_CACHE].on;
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
        let r = Self::row(cx, pad, cw, y, 2, "Memory in use");
        cx.text(Rect::new(r.x, r.y, r.w - 16.0 * u, r.h), 14.0, dim, Align::Right, &size_text(resident_bytes()));
        y += 3.0 * ROW * u + 8.0 * u;
        cx.text(Rect::new(pad + 8.0 * u, y, cw - 16.0 * u, 34.0 * u), 12.0, dim, Align::Left, "Memory counts this app and the keyboard together.");
        y + 44.0 * u
    }

    // ---- Logs ------------------------------------------------------------

    fn logs_page(&mut self, cx: &mut Ctx, top: f32, pad: f32, cw: f32) -> f32 {
        let u = cx.u;
        let text = cx.pal.text;
        let dim = cx.dim();
        let mut y = title(cx, pad, cw, top, "Logs", "What the app did, to find problems");

        let rows = if self.has_crash { 4 } else { 3 };
        cx.card(Rect::new(pad, y, cw, rows as f32 * ROW * u));
        let r = Self::row(cx, pad, cw, y, 0, "Save log file");
        if self.toggle_row(cx, r, T_LOGS) {
            let on = self.toggles[T_LOGS].on;
            settings::update(|s| s.logs = on);
            applog::set_enabled(on);
        }
        let r = Self::row(cx, pad, cw, y, 1, "Log size");
        cx.text(Rect::new(r.x, r.y, r.w - 100.0 * u, r.h), 14.0, dim, Align::Right, &size_text(self.log_size));
        if Self::pill_at(cx, r, 14.0, 70.0, "Clear", false) {
            applog::clear();
            applog::clear_crash();
            self.load_log();
        }
        let r = Self::row(cx, pad, cw, y, 2, "Send to GitHub");
        let send = Self::pill_at(cx, r, 14.0, 70.0, "Send", true);
        if send {
            self.send_report();
        }
        if self.has_crash {
            let r = Self::row(cx, pad, cw, y, 3, "Last crash recorded");
            cx.dot(pad + cw - 20.0 * u, r.y + r.h * 0.5, false);
        }
        y += rows as f32 * ROW * u + 20.0 * u;

        // counters: one wide tile and two small ones
        cx.shift = rise(cx.enter, 2, u);
        let (errs, warns, total) = self.log_counts;
        let gap = 10.0 * u;
        let wide = (cw - gap) * 0.46;
        let small = (cw - gap - wide - gap) * 0.5;
        let h = 70.0 * u;
        let r = Rect::new(pad, y, wide, h);
        cx.card_r(r, 24.0);
        cx.text(Rect::new(r.x + 16.0 * u, r.y + 8.0 * u, wide - 24.0 * u, 20.0 * u), 12.0, dim, Align::Left, "Entries");
        cx.text_b(Rect::new(r.x + 16.0 * u, r.y + 28.0 * u, wide - 24.0 * u, 36.0 * u), 28.0, text, Align::Left, &total.to_string());
        for (i, (label, n, col)) in [("Errors", errs, [0.93, 0.45, 0.42, 1.0]), ("Warnings", warns, [0.92, 0.74, 0.42, 1.0])].iter().enumerate() {
            let r = Rect::new(pad + wide + gap + i as f32 * (small + gap), y, small, h);
            cx.card_r(r, 14.0);
            let c = if *n > 0 { *col } else { text };
            cx.text(Rect::new(r.x + 12.0 * u, r.y + 8.0 * u, small - 16.0 * u, 20.0 * u), 11.0, dim, Align::Left, label);
            cx.text_b(Rect::new(r.x + 12.0 * u, r.y + 28.0 * u, small - 16.0 * u, 36.0 * u), 24.0, c, Align::Left, &n.to_string());
        }
        y += h + 16.0 * u;

        cx.shift = rise(cx.enter, 3, u);
        self.log_list(cx, pad, cw, y)
    }
}

/// True when a keyboard photo has been saved.
fn mnx_wall_exists(dir: &std::path::Path) -> bool {
    crate::wallpaper::stamp(dir) != 0
}
