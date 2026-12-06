// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Where every key sits for the current layer, and which key a finger is on.
//! Units: u = min(width / 360, height / 280). The top strip holds the bar
//! (paste / word / copy); the key preview bubble may rise over it.

use crate::layout::{columns, rows, Kind, Lang, Layer};
use mnx_glass::ui::Rect;

pub const MAX_KEYS: usize = 48;
const STRIP: f32 = 40.0;
const SIDE: f32 = 3.0;
const BOTTOM: f32 = 8.0;
const COL_GAP: f32 = 5.0;
/// Arabic rows have 11 keys; a slightly tighter margin and gap keep the keys wide.
const AR_SIDE: f32 = 1.5;
const AR_GAP: f32 = 3.6;
const ROW_GAP: f32 = 11.0;

#[derive(Clone, Copy)]
pub struct Slot {
    pub rect: Rect,
    pub kind: Kind,
    /// Row of the key, 0..4.
    pub row: u8,
}

pub struct Geo {
    pub u: f32,
    pub slots: [Slot; MAX_KEYS],
    pub count: usize,
    pub strip: f32,
    /// Height of a key row and the y of the bottom row (the emoji panel lines up with them).
    pub key_h: f32,
    pub bar_y: f32,
}

impl Geo {
    pub fn new(w: f32, h: f32, lang: Lang, layer: Layer) -> Geo {
        let u = (w / 360.0).min(h / 280.0).max(0.1);
        let strip = STRIP * u;
        let rws = rows(lang, layer);
        let cols = columns(&rws);
        let ar = lang.is_arabic() && layer == Layer::Letters;
        let side = if ar { AR_SIDE } else { SIDE } * u;
        let unit = (w - 2.0 * side) / cols;
        let top = strip;
        let key_h = ((h - top - BOTTOM * u) - 3.0 * ROW_GAP * u) / 4.0;
        let dummy = Slot { rect: Rect::new(0.0, 0.0, 0.0, 0.0), kind: Kind::Space, row: 0 };
        let mut slots = [dummy; MAX_KEYS];
        let mut n = 0;
        for (ri, row) in rws.iter().enumerate() {
            let total: f32 = row.iter().map(|d| d.w).sum();
            let mut x = side + (cols - total) * unit * 0.5;
            let y = top + ri as f32 * (key_h + ROW_GAP * u);
            for d in row.iter() {
                if n < MAX_KEYS {
                    let gap = if ar { AR_GAP } else { COL_GAP } * u;
                    slots[n] = Slot { rect: Rect::new(x + gap * 0.5, y, d.w * unit - gap, key_h), kind: d.kind, row: ri as u8 };
                    n += 1;
                }
                x += d.w * unit;
            }
        }
        Geo { u, slots, count: n, strip, key_h, bar_y: top + 3.0 * (key_h + ROW_GAP * u) }
    }

    /// Key under (x, y). Gaps and edges belong to the nearest key, so a tap never falls between keys.
    pub fn hit(&self, x: f32, y: f32) -> Option<usize> {
        if self.count == 0 {
            return None;
        }
        // nearest row by vertical distance to its band
        let mut best_row = 0u8;
        let mut best = f32::MAX;
        for s in &self.slots[..self.count] {
            let r = s.rect;
            let d = if y < r.y { r.y - y } else if y > r.y + r.h { y - (r.y + r.h) } else { 0.0 };
            if d < best {
                best = d;
                best_row = s.row;
            }
        }
        let mut pick = None;
        let mut best_x = f32::MAX;
        for (i, s) in self.slots[..self.count].iter().enumerate() {
            if s.row != best_row {
                continue;
            }
            let r = s.rect;
            let d = if x < r.x { r.x - x } else if x > r.x + r.w { x - (r.x + r.w) } else { 0.0 };
            if d < best_x {
                best_x = d;
                pick = Some(i);
            }
        }
        pick
    }
}
