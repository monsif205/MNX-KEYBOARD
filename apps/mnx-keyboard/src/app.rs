//! The keyboard as a GlassApp: touch handling, key glass, preview bubble.
//! Keys with a letter fire when the finger lifts (sliding to another key
//! moves the choice); Shift, Backspace and the layer keys act on touch.

use crate::board::{Board, Enter, Shift};
use crate::geometry::{Geo, MAX_KEYS};
use crate::layout::{Kind, Layer};
use crate::palette::Palette;
use crate::sink::{Action, Sink};
use mnx_glass::anim::Spring;
use mnx_glass::app::{FrameInput, GlassApp};
use mnx_glass::glass::SceneInput;
use mnx_glass::input::Phase;
use mnx_glass::platform::Haptic;
use mnx_glass::text::{Align, TextStyle};
use mnx_glass::ui::{Icon, Rect};

const POINTERS: usize = 5;
/// Seconds a finger on the globe key waits before handing over to the next keyboard.
const GLOBE_HOLD: f32 = 0.45;
const SETTLE: f32 = 0.5;

#[derive(Clone, Copy)]
struct Pointer {
    id: i32,
    key: usize,
    kind: Kind,
    held: f32,
    fired_hold: bool,
}

pub struct KeyboardApp {
    pub board: Board,
    sink: Box<dyn Sink>,
    pointers: [Option<Pointer>; POINTERS],
    squash: [Spring; MAX_KEYS],
    glow: [Spring; MAX_KEYS],
    mode: Spring,
    mode_ready: bool,
    settle: f32,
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
            squash: [Spring::snappy(1.0); MAX_KEYS],
            glow: [Spring::new(0.0, 380.0, 30.0); MAX_KEYS],
            mode: Spring::new(0.0, 160.0, 20.0),
            mode_ready: false,
            settle: SETTLE,
            shape: (false, Layer::Letters),
            force_dark: None,
        }
    }

    fn handle_touches(&mut self, input: &FrameInput, geo: &Geo) {
        for t in input.touches {
            match t.phase {
                Phase::Down => {
                    let Some(key) = geo.hit(t.x, t.y) else { continue };
                    let Some(slot) = self.pointers.iter().position(|p| p.is_none()) else { continue };
                    let kind = geo.slots[key].kind;
                    self.pointers[slot] = Some(Pointer { id: t.id, key, kind, held: 0.0, fired_hold: false });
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
                    for p in self.pointers.iter_mut().flatten() {
                        if p.id == t.id && !Board::acts_on_down(p.kind) {
                            if let Some(key) = geo.hit(t.x, t.y) {
                                if key != p.key && !Board::acts_on_down(geo.slots[key].kind) {
                                    p.key = key;
                                    p.kind = geo.slots[key].kind;
                                    p.held = 0.0;
                                }
                            }
                        }
                    }
                }
                Phase::Up => {
                    for i in 0..POINTERS {
                        if let Some(p) = self.pointers[i] {
                            if p.id == t.id {
                                self.pointers[i] = None;
                                if !Board::acts_on_down(p.kind) && !p.fired_hold {
                                    self.board.press(p.kind, self.sink.as_mut());
                                }
                            }
                        }
                    }
                }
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
        _ => None,
    }
}

impl GlassApp for KeyboardApp {
    fn frame(&mut self, input: &FrameInput, scene: &mut SceneInput) {
        let (w, h) = (input.width as f32, input.height as f32);
        let dt = input.dt;
        let geo = Geo::new(w, h, self.board.lang, self.board.layer);
        let u = geo.u;

        if !self.mode_ready {
            self.mode_ready = true;
            self.mode = Spring::new(if self.effective_dark(input) { 0.0 } else { 1.0 }, 160.0, 20.0);
        }
        let shape = (self.board.lang.is_arabic(), self.board.layer);
        if shape != self.shape {
            self.shape = shape;
            self.squash = [Spring::snappy(1.0); MAX_KEYS];
            self.glow = [Spring::new(0.0, 380.0, 30.0); MAX_KEYS];
        }
        scene.text.set_arabic(true);

        // input
        self.settle = if input.touches.is_empty() && self.pointers.iter().all(|p| p.is_none()) { (self.settle - dt).max(0.0) } else { SETTLE };
        self.handle_touches(input, &geo);
        let mut backspace_held = false;
        for p in self.pointers.iter_mut().flatten() {
            p.held += dt;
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
            self.squash[i].set_target(if down[i] { 0.93 } else { 1.0 });
            self.glow[i].set_target(if down[i] { 1.0 } else { 0.0 });
            self.squash[i].step(dt);
            self.glow[i].step(dt);
        }
        self.mode.set_target(if self.effective_dark(input) { 0.0 } else { 1.0 });
        self.mode.step(dt);
        let pal = Palette::dark().mix(&Palette::light(), self.mode.value.clamp(0.0, 1.0));

        // backdrop
        scene.blur_levels = 3;
        scene.uniforms.time = [0.0, dt, 1.0, 0.0];
        scene.uniforms.light = [-0.5, -0.85, 1.0, 0.0];
        pal.backdrop.apply(&mut scene.uniforms);
        scene.uniforms.begin_group(0.0);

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
            scene.label(r, TextStyle::new(px, ink).align(Align::Center), &label);
        }

        // preview bubble over each held letter key
        for p in self.pointers.iter().flatten() {
            if !matches!(p.kind, Kind::Char(..)) || p.key >= geo.count {
                continue;
            }
            let k = geo.slots[p.key].rect;
            let (bw, bh) = (k.w * 1.55, k.h * 1.55);
            let x = (k.x + (k.w - bw) * 0.5).clamp(2.0 * u, w - bw - 2.0 * u);
            let y = (k.y - bh + k.h * 0.28).max(2.0 * u);
            let b = Rect::new(x, y, bw, bh);
            let mut bubble = pal.key_glass(bh, [pal.letter[0], pal.letter[1], pal.letter[2], (pal.letter[3] + 0.25).min(1.0)]);
            bubble.radius = bh * 0.2;
            bubble.refraction = bh * 0.14;
            bubble.blur = 0.75;
            bubble.adapt = 0.0;
            scene.list.shadow(b.offset(0.0, 4.0 * u), bubble.radius, 12.0 * u, 12.0 * u, pal.shadow);
            scene.list.glass(b, &bubble);
            let label = self.board.label(p.kind);
            scene.label(b, TextStyle::new(34.0 * u, pal.text).align(Align::Center), &label);
        }
    }

    fn animating(&self) -> bool {
        self.settle > 0.0
            || self.pointers.iter().any(|p| p.is_some())
            || !self.mode.is_settled()
            || self.squash.iter().any(|s| !s.is_settled())
            || self.glow.iter().any(|s| !s.is_settled())
    }
}

fn scaled(r: Rect, s: f32) -> Rect {
    let (w, h) = (r.w * s, r.h * s);
    Rect::new(r.x + (r.w - w) * 0.5, r.y + (r.h - h) * 0.5, w, h)
}
