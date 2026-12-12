// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! The keyboard as a GlassApp: touch handling, key glass, preview bubble.
//! Keys with a letter fire when the finger lifts (sliding to another key
//! moves the choice); Shift, Backspace and the layer keys act on touch.

use crate::board::{Board, Enter, Shift};
use crate::emoji::EmojiPanel;
use crate::geometry::{Geo, MAX_KEYS};
use crate::layout::{Kind, Layer};
use crate::palette::Palette;
use crate::layout::alts;
use crate::sink::{Action, Menu, Sink};
use mnx_glass::anim::Spring;
use mnx_glass::app::{FrameInput, GlassApp};
use mnx_glass::glass::{GlassFx, QualityGovernor, SceneInput};
use mnx_glass::input::Phase;
use mnx_glass::platform::Haptic;
use mnx_glass::text::{Align, TextStyle};
use mnx_glass::ui::{Icon, Rect};

const POINTERS: usize = 5;
/// Seconds a finger on the globe key waits before handing over to the next keyboard.
const GLOBE_HOLD: f32 = 0.45;
const SETTLE: f32 = 0.5;
/// Seconds a finger rests on a letter before its alternates open.
const LONG_PRESS: f32 = 0.38;
/// Points kept of the slide trail, and how long each one lives (seconds).
const TRAIL: usize = 24;
const TRAIL_LIFE: f32 = 0.4;

#[derive(Clone, Copy)]
struct Pointer {
    id: i32,
    key: usize,
    kind: Kind,
    held: f32,
    fired_hold: bool,
    x: f32,
    y: f32,
    /// Where the finger first touched (a slide shorter than a few units is still a tap).
    sx: f32,
    sy: f32,
    /// The alternates popup is open; `sel` is the highlighted item.
    popup: bool,
    sel: u8,
}

pub struct KeyboardApp {
    pub board: Board,
    sink: Box<dyn Sink>,
    pointers: [Option<Pointer>; POINTERS],
    squash: [Spring; MAX_KEYS],
    glow: [Spring; MAX_KEYS],
    mode: Spring,
    mode_ready: bool,
    /// Keyboard photo: file stamp, atlas it was uploaded to, time to next file check.
    wall_stamp: u64,
    wall_atlas: u64,
    wall_check: f32,
    wall_on: bool,
    wall_meta: Option<crate::wallpaper::Meta>,
    wall_shown: u32,
    wall_time: f32,
    /// Suggestions for the current (previous word, word): worked out once, not every frame.
    sugg_key: (String, String, bool, bool),
    sugg: Vec<String>,
    settle: f32,
    /// Live glass tuning: a touch bends and shines the keys a little more; the governor sheds costly terms on a slow GPU.
    fx: GlassFx,
    gov: QualityGovernor,
    /// Flash of the three bar cells after a tap (1 → 0).
    bar_flash: [f32; 3],
    /// Fading slide trail: (x, y, age).
    trail: [(f32, f32, f32); TRAIL],
    trail_head: usize,
    trail_live: bool,
    /// Suggestions shown in the bar (left, centre, right) and whether the bar shows them.
    bar: [Option<String>; 3],
    bar_words: bool,
    /// Width of the clipboard button at the left edge of the bar.
    bar_side: f32,
    /// The bar shows Paste / Select all / Copy instead of words.
    tools: bool,
    pred_loaded: bool,
    emoji: EmojiPanel,
    emoji_open: bool,
    /// Layer the springs were last laid out for (they reset when it changes).
    shape: (bool, Layer),
    /// Force dark / light instead of following the system (tools, tests).
    pub force_dark: Option<bool>,
}

impl KeyboardApp {
    pub fn new(sink: Box<dyn Sink>) -> Self {
        Self {
            board: Board::default(),
            sink,
            pointers: [None; POINTERS],
            squash: [pop_spring(1.0); MAX_KEYS],
            glow: [Spring::new(0.0, 380.0, 30.0); MAX_KEYS],
            mode: Spring::new(0.0, 160.0, 20.0),
            mode_ready: false,
            wall_stamp: 0,
            wall_atlas: 0,
            wall_check: 0.0,
            wall_on: false,
            wall_meta: None,
            wall_shown: 0,
            wall_time: 0.0,
            sugg_key: (String::new(), String::new(), false, false),
            sugg: Vec::new(),
            settle: SETTLE,
            fx: GlassFx::default(),
            gov: QualityGovernor::default(),
            bar_flash: [0.0; 3],
            trail: [(0.0, 0.0, 9.0); TRAIL],
            trail_head: 0,
            trail_live: false,
            bar: [None, None, None],
            bar_words: false,
            bar_side: 0.0,
            tools: false,
            pred_loaded: false,
            emoji: EmojiPanel::default(),
            emoji_open: false,
            shape: (false, Layer::Letters),
            force_dark: None,
        }
    }

    fn handle_touches(&mut self, input: &FrameInput, geo: &Geo) {
        let u = geo.u;
        for t in input.touches {
            match t.phase {
                Phase::Down => {
                    if t.y < geo.strip {
                        self.strip_tap(t.x, input.width as f32, input);
                        continue;
                    }
                    let Some(key) = geo.hit(t.x, t.y) else { continue };
                    let Some(slot) = self.pointers.iter().position(|p| p.is_none()) else { continue };
                    let kind = geo.slots[key].kind;
                    self.pointers[slot] = Some(Pointer { id: t.id, key, kind, held: 0.0, fired_hold: false, x: t.x, y: t.y, sx: t.x, sy: t.y, popup: false, sel: 0 });
                    input.platform.haptic(Haptic::Tap);
                    if Board::acts_on_down(kind) {
                        if kind == Kind::Backspace {
                            self.board.down(kind, self.sink.as_mut());
                        } else {
                            self.board.press(kind, self.sink.as_mut());
                        }
                    }
                }
                Phase::Move => {
                    for i in 0..POINTERS {
                        let Some(mut p) = self.pointers[i] else { continue };
                        if p.id != t.id || Board::acts_on_down(p.kind) {
                            continue;
                        }
                        p.x = t.x;
                        p.y = t.y;
                        if p.popup {
                            let n = popup_items(&self.board, p.kind).len();
                            let (rect, cw) = popup_rect(geo, p.key, n, input.width as f32);
                            let sel = ((t.x - rect.x) / cw).floor().max(0.0) as usize;
                            let sel = sel.min(n.saturating_sub(1)) as u8;
                            if sel != p.sel {
                                p.sel = sel;
                                input.platform.haptic(Haptic::Tap);
                            }
                        } else {
                            if let Some(key) = geo.hit(t.x, t.y) {
                                if key != p.key && !Board::acts_on_down(geo.slots[key].kind) {
                                    p.key = key;
                                    p.kind = geo.slots[key].kind;
                                    p.held = 0.0;
                                }
                            }
                            // a slide across the keys leaves a fading trail
                            let (dx, dy) = (t.x - p.sx, t.y - p.sy);
                            if dx * dx + dy * dy > (8.0 * u) * (8.0 * u) {
                                self.trail_head = (self.trail_head + 1) % TRAIL;
                                self.trail[self.trail_head] = (t.x, t.y, 0.0);
                            }
                        }
                        self.pointers[i] = Some(p);
                    }
                }
                Phase::Up => {
                    for i in 0..POINTERS {
                        if let Some(p) = self.pointers[i] {
                            if p.id == t.id {
                                self.pointers[i] = None;
                                if p.popup {
                                    let items = popup_items(&self.board, p.kind);
                                    if let Some(text) = items.get(p.sel as usize) {
                                        self.board.commit_alt(text, self.sink.as_mut());
                                    }
                                } else if !Board::acts_on_down(p.kind) && !p.fired_hold {
                                    self.board.press(p.kind, self.sink.as_mut());
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /// A tap on the bar above the keys: left, middle or right cell.
    fn strip_tap(&mut self, x: f32, w: f32, input: &FrameInput) {
        let side = self.bar_side;
        input.platform.haptic(Haptic::Tap);
        if x < side {
            self.tools = !self.tools;
            self.bar_flash[0] = 0.0;
            return;
        }
        let cell = (((x - side) / (w - side)) * 3.0).floor().clamp(0.0, 2.0) as usize;
        self.bar_flash[cell] = 1.0;
        match cell {
            _ if self.bar_words && !self.tools => {
                if let Some(s) = self.bar[cell].clone() {
                    self.board.accept(&s, self.sink.as_mut());
                }
            }
            0 => self.board.menu(Menu::Paste, self.sink.as_mut()),
            1 => self.board.menu(Menu::SelectAll, self.sink.as_mut()),
            _ => self.board.menu(Menu::Copy, self.sink.as_mut()),
        }
        self.tools = false;
    }

    /// The bar above the keys: three word suggestions, or Paste | Select all | Copy when there are none.
    fn draw_bar(&mut self, scene: &mut SceneInput, pal: &Palette, w: f32, strip: f32, u: f32, dt: f32) {
        let ar = self.board.lang.is_arabic();
        let letters = self.board.layer == crate::layout::Layer::Letters && !self.board.field.no_predict();
        let key = (self.board.ctx(), self.board.word.clone(), letters, ar);
        if key != self.sugg_key {
            self.sugg = if letters { self.board.pred.suggest(&key.0, &key.1, ar) } else { Vec::new() };
            self.sugg_key = key;
        }
        let sugg = self.sugg.clone();
        self.bar_words = !sugg.is_empty();
        let show_words = self.bar_words && !self.tools;
        let labels: [String; 3] = if show_words {
            // best suggestion in the middle, like iOS
            let g = |i: usize| sugg.get(i).cloned();
            self.bar = [g(1), g(0), g(2)];
            [0, 1, 2].map(|i| self.bar[i].clone().unwrap_or_default())
        } else {
            self.bar = [None, None, None];
            [if ar { "لصق" } else { "Paste" }.to_string(), if ar { "تحديد الكل" } else { "Select all" }.to_string(), if ar { "نسخ" } else { "Copy" }.to_string()]
        };
        let side = strip;
        self.bar_side = side;
        let cw = (w - side) / 3.0;
        let (y, h) = (3.0 * u, strip - 6.0 * u);
        let on = if self.tools { pal.accent } else { pal.text };
        let s = h * 0.5;
        scene.list.icon(Rect::new((side - s) * 0.5, y + (h - s) * 0.5, s, s), Icon::Clipboard, [on[0], on[1], on[2], 0.85]);
        for (i, text) in labels.iter().enumerate() {
            let cell = Rect::new(side + cw * i as f32, y, cw, h);
            let f = self.bar_flash[i];
            if f > 0.0 {
                scene.list.solid(Rect::new(cell.x + 4.0 * u, cell.y + 2.0 * u, cell.w - 8.0 * u, cell.h - 4.0 * u), h * 0.3, [pal.text[0], pal.text[1], pal.text[2], 0.14 * f]);
            }
            self.bar_flash[i] = (f - dt * 4.0).max(0.0);
            let dim = if show_words { if i == 1 { 1.0 } else { 0.85 } } else { 0.9 };
            let ink = [pal.text[0], pal.text[1], pal.text[2], pal.text[3] * dim];
            let mut px = 15.0 * u;
            let wide = scene.text.measure(text, px);
            if wide > cw * 0.9 {
                px *= cw * 0.9 / wide;
            }
            scene.label(cell, TextStyle::new(px, ink).align(Align::Center), text);
            if i > 0 {
                scene.list.solid(Rect::new(side + cw * i as f32 - 0.5, y + 6.0 * u, 1.0, h - 12.0 * u), 0.0, [pal.text[0], pal.text[1], pal.text[2], 0.16]);
            }
        }
    }

    fn effective_dark(&self, input: &FrameInput) -> bool {
        self.force_dark.or(input.platform.system_dark()).unwrap_or(true)
    }
}

fn icon_for(kind: Kind, shift: Shift) -> Option<Icon> {
    match kind {
        Kind::Shift => Some(match shift {
            Shift::Off => Icon::Shift,
            Shift::Once => Icon::ShiftOn,
            Shift::Caps => Icon::CapsLock,
        }),
        Kind::Backspace => Some(Icon::Backspace),
        Kind::Globe => Some(Icon::Globe),
        Kind::Emoji => Some(Icon::Smile),
        _ => None,
    }
}

impl KeyboardApp {
    /// Keeps the keyboard photo or video in the atlas: checks the file about once a second,
    /// uploads a picture once, and a video frame by frame as time passes. Says whether it can be drawn.
    fn wall_update(&mut self, input: &FrameInput, scene: &mut SceneInput, dt: f32, want: bool) {
        if !want {
            self.wall_on = false;
            self.wall_meta = None;
            return;
        }
        self.wall_check -= dt;
        let fresh = scene.atlas.id != self.wall_atlas;
        let Some(dir) = input.platform.data_dir() else { return };
        if self.wall_check <= 0.0 || fresh {
            self.wall_check = 1.0;
            let stamp = crate::wallpaper::stamp(&dir);
            if stamp == 0 {
                self.wall_on = false;
                self.wall_stamp = 0;
                self.wall_meta = None;
                return;
            }
            if stamp != self.wall_stamp || fresh {
                self.wall_meta = crate::wallpaper::meta(&dir);
                self.wall_stamp = stamp;
                self.wall_shown = u32::MAX;
                self.wall_time = 0.0;
            }
        }
        let Some(m) = self.wall_meta else { return };
        self.wall_time += dt;
        let index = (self.wall_time * m.fps as f32) as u32 % m.frames;
        if index != self.wall_shown || fresh {
            if let Some(px) = crate::wallpaper::frame(&dir, &m, index) {
                let b = scene.atlas.band();
                scene.atlas.queue(0, b, m.w, m.h, px);
                self.wall_shown = index;
                self.wall_atlas = scene.atlas.id;
                self.wall_on = true;
            }
        }
    }
}

impl GlassApp for KeyboardApp {
    fn frame(&mut self, input: &FrameInput, scene: &mut SceneInput) {
        let (w, h) = (input.width as f32, input.height as f32);
        let dt = input.dt;
        if !self.pred_loaded {
            self.pred_loaded = true;
            if let Some(d) = input.platform.data_dir() {
                self.emoji.load(Some(d.clone()));
                self.board.pred.load(d);
            }
        }
        let geo = Geo::new(w, h, self.board.lang, self.board.layer);
        let u = geo.u;

        if !self.mode_ready {
            self.mode_ready = true;
            self.mode = Spring::new(if self.effective_dark(input) { 0.0 } else { 1.0 }, 160.0, 20.0);
        }
        let shape = (self.board.lang.is_arabic(), self.board.layer);
        if shape != self.shape {
            self.shape = shape;
            // the new keys pop in: they start slightly small and spring up with a little overshoot
            self.squash = [pop_spring(0.86); MAX_KEYS];
            self.glow = [Spring::new(0.0, 380.0, 30.0); MAX_KEYS];
        }
        scene.text.set_arabic(true);

        // input
        if self.board.emoji != self.emoji_open {
            self.emoji_open = self.board.emoji;
            self.pointers = [None; POINTERS];
            if self.emoji_open {
                self.emoji.open();
            }
        }
        self.settle = if input.touches.is_empty() && self.pointers.iter().all(|p| p.is_none()) { (self.settle - dt).max(0.0) } else { SETTLE };
        if self.emoji_open {
            if self.emoji.touches(input, &geo, &mut self.board, self.sink.as_mut()) {
                self.board.emoji = false;
                self.emoji_open = false;
            }
        } else {
            self.handle_touches(input, &geo);
        }
        let mut backspace_held = false;
        for p in self.pointers.iter_mut().flatten() {
            p.held += dt;
            if !p.popup && p.held > LONG_PRESS && popup_items(&self.board, p.kind).len() > 1 {
                p.popup = true;
                p.sel = 0;
                input.platform.haptic(Haptic::Confirm);
            }
            backspace_held |= p.kind == Kind::Backspace;
            if p.kind == Kind::Globe && p.held > GLOBE_HOLD && !p.fired_hold {
                p.fired_hold = true;
                self.sink.send(Action::SwitchIme);
                input.platform.haptic(Haptic::Confirm);
            }
        }
        self.board.tick(dt, backspace_held, self.sink.as_mut());

        // springs
        let mut down = [false; MAX_KEYS];
        for p in self.pointers.iter().flatten() {
            if p.key < MAX_KEYS {
                down[p.key] = true;
            }
        }
        for i in 0..MAX_KEYS {
            self.squash[i].set_target(if down[i] { 0.91 } else { 1.0 });
            self.glow[i].set_target(if down[i] { 1.0 } else { 0.0 });
            self.squash[i].step(dt);
            self.glow[i].step(dt);
        }
        self.mode.set_target(if self.effective_dark(input) { 0.0 } else { 1.0 });
        self.mode.step(dt);
        let see = crate::settings::see_through() && crate::settings::get().blur;
        let set = crate::settings::get();
        let dark = if set.bg == 1 { Palette::dark() } else { Palette::dark_black() }.themed(set.accent);
        let light = if set.bg == 2 { Palette::light().without_backdrop() } else { Palette::light() }.themed(set.accent);
        let pal = dark.mix(&light, self.mode.value.clamp(0.0, 1.0));
        let pal = if see { pal.without_backdrop() } else { pal };
        self.wall_update(input, scene, dt, set.bg == 2 && !see);

        // backdrop
        scene.blur_levels = 3;
        scene.uniforms.time = [0.0, dt, 1.0, 0.0];
        scene.uniforms.light = [-0.5, -0.85, 1.0, 0.0];
        pal.backdrop.apply(&mut scene.uniforms);
        scene.uniforms.backdrop[0] = if pal.text[0] < 0.5 { 1.0 } else { 0.0 };
        let touching = !input.touches.is_empty() || self.pointers.iter().any(|p| p.is_some());
        self.gov.update(input.stats.gpu_ms.unwrap_or(dt * 1000.0), dt);
        let goal = if touching { GlassFx { refraction: 1.25, blur: 1.0, reflection: 1.3, dispersion: 1.2 } } else { GlassFx::default() };
        self.fx.ease_to(goal, 14.0, dt);
        let mut fx = self.fx;
        self.gov.limit_fx(&mut fx);
        fx.apply(&mut scene.uniforms);
        scene.uniforms.time[3] = if see { 1.0 } else { 0.0 };
        scene.uniforms.begin_group(0.0);

        if let (true, Some(m)) = (self.wall_on, self.wall_meta) {
            let (fw, fh) = crate::wallpaper::cover(&m, w, h);
            let (u0, v0) = ((1.0 - fw) * 0.5, (1.0 - fh) * 0.5);
            let b = scene.atlas.band();
            let uv = scene.atlas.uv(0, b, m.w, m.h);
            let (uw, uh) = (uv[2] - uv[0], uv[3] - uv[1]);
            let uv = [uv[0] + uw * u0, uv[1] + uh * v0, uv[0] + uw * (u0 + fw), uv[1] + uh * (v0 + fh)];
            let k = 1.0 - set.wall_dim as f32 / 100.0 * 0.9;
            scene.content.image(Rect::new(0.0, 0.0, w, h), 0.0, uv, false, [k, k, k, 1.0]);
        }
        if self.emoji_open {
            self.emoji.draw(scene, input.platform, &pal, &geo, w, dt, self.board.lang.is_arabic());
            return;
        }

        // keys
        for i in 0..geo.count {
            let slot = geo.slots[i];
            let r = scaled(slot.rect, self.squash[i].value);
            let is_func = !matches!(slot.kind, Kind::Char(..) | Kind::Space);
            let enter_accent = slot.kind == Kind::Enter && self.board.enter != Enter::NewLine;
            let mut tint = if enter_accent { [pal.accent[0], pal.accent[1], pal.accent[2], 0.85] } else if is_func { pal.function } else { pal.letter };
            let on = (slot.kind == Kind::Shift && self.board.shift != Shift::Off) as u8 as f32;
            let glow = self.glow[i].value.clamp(0.0, 1.0);
            tint[3] = (tint[3] + 0.20 * glow + 0.25 * on).min(1.0);
            if on > 0.0 {
                tint = [1.0 - (1.0 - tint[0]) * 0.2, 1.0 - (1.0 - tint[1]) * 0.2, 1.0 - (1.0 - tint[2]) * 0.2, tint[3]];
            }
            scene.list.shadow(r.offset(0.0, 1.5 * u), r.h * 0.24, 4.0 * u, 4.0 * u, pal.shadow);
            scene.list.glass(r, &pal.key_glass(r.h, tint));
            let ink = if enter_accent { pal.accent_ink } else if on > 0.0 && pal.text[0] > 0.5 { [1.0, 1.0, 1.0, 1.0] } else { pal.text };
            let ink = if on > 0.0 && pal.text[0] < 0.5 { [0.05, 0.06, 0.10, 0.94] } else { ink };
            if let Some(icon) = icon_for(slot.kind, self.board.shift) {
                let s = r.h * 0.46;
                scene.list.icon(Rect::new(r.x + (r.w - s) * 0.5, r.y + (r.h - s) * 0.5, s, s), icon, ink);
                continue;
            }
            let label = self.board.label(slot.kind);
            let px = match slot.kind {
                Kind::Char(..) => 22.0 * u,
                Kind::Space => 13.0 * u,
                _ => 15.0 * u,
            };
            // wide letters shrink to fit their key; narrow ones keep the full size
            let mut px = px;
            if matches!(slot.kind, Kind::Char(..)) {
                let wide = scene.text.measure(&label, px);
                let room = r.w * 0.80;
                if wide > room {
                    px *= room / wide;
                }
            }
            scene.label(r, TextStyle::new(px, ink).align(Align::Center), &label);
        }

        self.draw_bar(scene, &pal, w, geo.strip, u, dt);

        // slide trail
        let mut live = false;
        for t in self.trail.iter_mut() {
            t.2 += dt;
            if t.2 < TRAIL_LIFE {
                live = true;
                let k = 1.0 - t.2 / TRAIL_LIFE;
                let rad = (2.0 + 5.0 * k) * u;
                scene.list.solid(Rect::new(t.0 - rad, t.1 - rad, rad * 2.0, rad * 2.0), rad, [pal.accent[0], pal.accent[1], pal.accent[2], 0.55 * k]);
            }
        }
        self.trail_live = live;

        // preview bubble over each held letter key
        for p in self.pointers.iter().flatten() {
            if !matches!(p.kind, Kind::Char(..)) || p.key >= geo.count {
                continue;
            }
            if p.popup {
                let items = popup_items(&self.board, p.kind);
                let (b0, cw0) = popup_rect(&geo, p.key, items.len(), w);
                let sc = 0.72 + 0.28 * ease_back(((p.held - LONG_PRESS) / 0.16).clamp(0.0, 1.0));
                let (b, cw) = (scaled(b0, sc), cw0 * sc);
                let mut m = pal.key_glass(b.h, [pal.letter[0], pal.letter[1], pal.letter[2], (pal.letter[3] + pal.function[3] * 0.8).min(1.0)]);
                m.radius = b.h * 0.3;
                scene.list.shadow(b.offset(0.0, 4.0 * u), m.radius, 12.0 * u, 12.0 * u, pal.shadow);
                scene.list.glass(b, &m);
                for (i, text) in items.iter().enumerate() {
                    let cell = Rect::new(b.x + cw * i as f32, b.y, cw, b.h);
                    let on = i == p.sel as usize;
                    if on {
                        let pad = 3.0 * u;
                        scene.list.solid(Rect::new(cell.x + pad, cell.y + pad, cell.w - 2.0 * pad, cell.h - 2.0 * pad), b.h * 0.24, [pal.accent[0], pal.accent[1], pal.accent[2], 0.95]);
                    }
                    let ink = if on { pal.accent_ink } else { pal.text };
                    scene.label(cell, TextStyle::new(24.0 * u * sc, ink).align(Align::Center), text);
                }
                continue;
            }
            let k = geo.slots[p.key].rect;
            let (bw, bh) = (k.w * 1.55, k.h * 1.55);
            let x = (k.x + (k.w - bw) * 0.5).clamp(2.0 * u, w - bw - 2.0 * u);
            let y = (k.y - bh + k.h * 0.28).max(2.0 * u);
            let sc = 0.6 + 0.4 * ease_back((p.held / 0.12).clamp(0.0, 1.0));
            let b = scaled(Rect::new(x, y, bw, bh), sc);
            let mut bubble = pal.key_glass(bh, [pal.letter[0], pal.letter[1], pal.letter[2], (pal.letter[3] + pal.function[3] * 0.8).min(1.0)]);
            bubble.radius = bh * 0.2;
            bubble.refraction = bh * 0.14;
            bubble.blur = 0.75;
            bubble.adapt = 0.0;
            scene.list.shadow(b.offset(0.0, 4.0 * u), bubble.radius, 12.0 * u, 12.0 * u, pal.shadow);
            scene.list.glass(b, &bubble);
            let label = self.board.label(p.kind);
            scene.label(b, TextStyle::new(34.0 * u * sc, pal.text).align(Align::Center), &label);
        }
    }

    fn animating(&self) -> bool {
        self.settle > 0.0
            || !self.fx.settled(GlassFx::default())
            || (self.wall_on && self.wall_meta.is_some_and(|m| m.frames > 1))
            || self.pointers.iter().any(|p| p.is_some())
            || self.trail_live
            || (self.emoji_open && self.emoji.animating())
            || self.emoji_open != self.board.emoji
            || self.bar_flash.iter().any(|f| *f > 0.0)
            || !self.mode.is_settled()
            || self.squash.iter().any(|s| !s.is_settled())
            || self.glow.iter().any(|s| !s.is_settled())
    }
}

/// What the popup of a held key offers: the key's own character first, then its alternates.
fn popup_items(board: &Board, kind: Kind) -> Vec<String> {
    let Kind::Char(normal, shifted) = kind else { return Vec::new() };
    let up = board.shifted() && board.layer == crate::layout::Layer::Letters;
    let mut v = vec![(if up { shifted } else { normal }).to_string()];
    for a in alts(normal) {
        v.push(if up { a.to_uppercase() } else { a.to_string() });
    }
    v
}

/// Popup rectangle over key `key` for `n` items, and the width of one cell.
fn popup_rect(geo: &Geo, key: usize, n: usize, w: f32) -> (Rect, f32) {
    let u = geo.u;
    let k = geo.slots[key.min(geo.count.saturating_sub(1))].rect;
    let cw = (k.w * 1.12).max(24.0 * u);
    let total = cw * n as f32;
    let h = k.h * 1.2;
    let x = (k.x + (k.w - total) * 0.5).clamp(2.0 * u, (w - total - 2.0 * u).max(2.0 * u));
    let y = (k.y - h - 6.0 * u).max(2.0 * u);
    (Rect::new(x, y, total, h), cw)
}

/// Press spring: a little bouncy, so keys settle with a small overshoot like glass drops.
fn pop_spring(v: f32) -> Spring {
    let mut s = Spring::new(v, 480.0, 15.0);
    s.set_target(1.0);
    s
}

/// Ease-out with a slight overshoot: 0 -> 1.
fn ease_back(t: f32) -> f32 {
    let x = t - 1.0;
    1.0 + 2.70158 * x * x * x + 1.70158 * x * x
}

fn scaled(r: Rect, s: f32) -> Rect {
    let (w, h) = (r.w * s, r.h * s);
    Rect::new(r.x + (r.w - w) * 0.5, r.y + (r.h - h) * 0.5, w, h)
}
