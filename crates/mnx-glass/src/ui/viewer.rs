// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Photo viewer: opens from a grid cell into full screen on a spring,
//! pinch to zoom around the fingers, pan when zoomed, double tap to zoom,
//! swipe sideways for the next photo, drag down to dismiss back into the cell.

use crate::anim::Spring;
use crate::input::{Gestures, Tap, Touch};
use crate::ui::list::DrawList;
use crate::ui::rect::Rect;

pub enum ViewerEvent {
    None,
    Next,
    Prev,
    Closed,
}

pub struct Viewer {
    open: Spring,
    zoom: f32,
    pan: (f32, f32),
    zoom_to: Option<(f32, (f32, f32))>,
    swipe: f32,
    dismiss: (f32, f32),
    gestures: Gestures,
    from: Rect,
    /// Width / height of the photo shown.
    pub aspect: f32,
    closing: bool,
}

impl Default for Viewer {
    fn default() -> Self {
        Self {
            open: Spring::new(0.0, 260.0, 26.0),
            zoom: 1.0,
            pan: (0.0, 0.0),
            zoom_to: None,
            swipe: 0.0,
            dismiss: (0.0, 0.0),
            gestures: Gestures::default(),
            from: Rect::new(0.0, 0.0, 1.0, 1.0),
            aspect: 1.0,
            closing: false,
        }
    }
}

const MAX_ZOOM: f32 = 5.0;

impl Viewer {
    pub fn is_open(&self) -> bool {
        self.open.target > 0.0 || self.open.value > 0.002
    }

    /// Opens from the on-screen rect of the tapped cell.
    pub fn present(&mut self, from: Rect, aspect: f32) {
        *self = Self { from, aspect, ..Self::default() };
        self.open.set_target(1.0);
    }

    pub fn close(&mut self) {
        self.closing = true;
        self.open.set_target(0.0);
    }

    /// Updates the cell the viewer closes into (e.g. after a swipe).
    pub fn set_origin(&mut self, from: Rect, aspect: f32) {
        self.from = from;
        self.aspect = aspect;
    }

    fn fit(&self, screen: Rect) -> Rect {
        let (w, h) = if screen.w / screen.h > self.aspect { (screen.h * self.aspect, screen.h) } else { (screen.w, screen.w / self.aspect) };
        Rect::new(screen.x + (screen.w - w) * 0.5, screen.y + (screen.h - h) * 0.5, w, h)
    }

    pub fn update(&mut self, touches: &[Touch], screen: Rect, u: f32, dt: f32) -> ViewerEvent {
        let mut ev = ViewerEvent::None;
        if !self.is_open() {
            return ev;
        }
        let (m, tap) = self.gestures.update(touches, dt, 10.0 * u);
        let base = self.fit(screen);
        let (cx, cy) = (base.x + base.w * 0.5, base.y + base.h * 0.5);

        if m.fingers >= 2 {
            let z = (self.zoom * m.scale).clamp(0.6, MAX_ZOOM * 1.3);
            let k = z / self.zoom;
            self.pan.0 = (self.pan.0 - (m.center.0 - cx)) * k + (m.center.0 - cx) + m.pan.0;
            self.pan.1 = (self.pan.1 - (m.center.1 - cy)) * k + (m.center.1 - cy) + m.pan.1;
            self.zoom = z;
            self.zoom_to = None;
        } else if m.fingers == 1 {
            if self.zoom > 1.01 {
                self.pan.0 += m.pan.0;
                self.pan.1 += m.pan.1;
            } else if self.dismiss.1.abs() > 1.0 || (m.pan.1.abs() > m.pan.0.abs() * 1.2 && self.swipe.abs() < 1.0) {
                self.dismiss.0 += m.pan.0;
                self.dismiss.1 += m.pan.1;
            } else {
                self.swipe += m.pan.0;
            }
        }

        if let Tap::Double(x, y) = tap {
            self.zoom_to = Some(if self.zoom > 1.2 { (1.0, (0.0, 0.0)) } else { (2.5, ((cx - x) * 1.5, (cy - y) * 1.5)) });
        }

        if m.fingers == 0 {
            if self.dismiss.1 > 110.0 * u {
                self.dismiss = (0.0, 0.0);
                self.close();
                ev = ViewerEvent::Closed;
            } else if self.swipe < -90.0 * u {
                ev = ViewerEvent::Next;
                self.swipe = 0.0;
            } else if self.swipe > 90.0 * u {
                ev = ViewerEvent::Prev;
                self.swipe = 0.0;
            }
            let k = 1.0 - (-dt * 14.0).exp();
            if let Some((z, p)) = self.zoom_to {
                self.zoom += (z - self.zoom) * k;
                self.pan.0 += (p.0 - self.pan.0) * k;
                self.pan.1 += (p.1 - self.pan.1) * k;
                if (z - self.zoom).abs() < 0.002 {
                    self.zoom_to = None;
                }
            } else {
                let z = self.zoom.clamp(1.0, MAX_ZOOM);
                self.zoom += (z - self.zoom) * k;
                let lim = ((base.w * self.zoom - screen.w).max(0.0) * 0.5, (base.h * self.zoom - screen.h).max(0.0) * 0.5);
                let tx = self.pan.0.clamp(-lim.0, lim.0);
                let ty = self.pan.1.clamp(-lim.1, lim.1);
                self.pan.0 += (tx - self.pan.0) * k;
                self.pan.1 += (ty - self.pan.1) * k;
            }
            self.swipe -= self.swipe * k;
            self.dismiss.0 -= self.dismiss.0 * k;
            self.dismiss.1 -= self.dismiss.1 * k;
        }
        self.open.step(dt);
        ev
    }

    /// Rect where the photo is drawn this frame.
    pub fn photo_rect(&self, screen: Rect) -> Rect {
        let base = self.fit(screen);
        let t = self.open.value.clamp(0.0, 1.1);
        let pull = 1.0 - (self.dismiss.1.max(0.0) / screen.h).min(0.5);
        let s = self.zoom * pull;
        let w = base.w * s;
        let h = base.h * s;
        let x = base.x + (base.w - w) * 0.5 + self.pan.0 + self.swipe + self.dismiss.0;
        let y = base.y + (base.h - h) * 0.5 + self.pan.1 + self.dismiss.1;
        let full = Rect::new(x, y, w, h);
        let lerp = |a: f32, b: f32| a + (b - a) * t;
        Rect::new(lerp(self.from.x, full.x), lerp(self.from.y, full.y), lerp(self.from.w, full.w), lerp(self.from.h, full.h))
    }

    /// 0..1 backdrop darkness: fades with opening and with the dismiss drag.
    pub fn backdrop(&self, screen: Rect) -> f32 {
        let drag = 1.0 - (self.dismiss.1.abs() / (screen.h * 0.4)).min(1.0);
        self.open.value.clamp(0.0, 1.0) * drag
    }

    pub fn draw_backdrop(&self, list: &mut DrawList, screen: Rect) {
        list.solid(screen, 0.0, [0.0, 0.0, 0.0, self.backdrop(screen)]);
    }

    /// Corner radius morphing from the cell's to none.
    pub fn radius(&self, cell_radius: f32) -> f32 {
        cell_radius * (1.0 - self.open.value.clamp(0.0, 1.0))
    }

    pub fn is_animating(&self) -> bool {
        (self.open.value - self.open.target).abs() > 0.001 || self.gestures.fingers() > 0 || self.zoom_to.is_some() || self.swipe.abs() > 0.5 || self.dismiss.1.abs() > 0.5
    }
}
