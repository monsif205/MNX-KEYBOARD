// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Glyph rasteriser: turns one outline into an 8-bit coverage bitmap.
//! Outlines are read straight from the font on demand, so memory stays at the
//! size of the font file plus the one bitmap being drawn.
//!
//! Method: exact area coverage. Every flattened outline edge adds the signed
//! area it sweeps to the pixels it crosses; a running sum along each row then
//! yields how much of every pixel lies inside the outline.

use rustybuzz::ttf_parser::{Face, GlyphId, OutlineBuilder};

/// A glyph bitmap and where it sits relative to the pen.
pub struct Bitmap {
    pub w: u32,
    pub h: u32,
    /// Pixels from the pen to the bitmap's left edge.
    pub left: i32,
    /// Pixels from the baseline up to the bitmap's top edge.
    pub top: i32,
    /// w * h coverage values, rows from the top.
    pub coverage: Vec<u8>,
}

/// Maximum distance a flattened curve may stray from the true curve, in pixels.
const FLATNESS: f32 = 0.01;

/// Rasterises `glyph` at `px` pixels per em. None for blank glyphs (spaces).
pub fn rasterize(face: &Face<'_>, glyph: u16, px: f32) -> Option<Bitmap> {
    rasterize_sheared(face, glyph, px, 0.0)
}

/// Same, leaning right by `shear` (x grows by shear * y): synthetic italic.
pub fn rasterize_sheared(face: &Face<'_>, glyph: u16, px: f32, shear: f32) -> Option<Bitmap> {
    let upem = face.units_per_em() as f32;
    if upem <= 0.0 || px <= 0.0 {
        return None;
    }
    let scale = px / upem;
    let bb = face.glyph_bounding_box(GlyphId(glyph))?;
    let lean = |y: i16| y as f32 * scale * shear;
    let x0 = (bb.x_min as f32 * scale + lean(bb.y_min).min(lean(bb.y_max)).min(0.0)).floor() as i32;
    let y0 = (bb.y_min as f32 * scale).floor() as i32;
    let x1 = (bb.x_max as f32 * scale + lean(bb.y_min).max(lean(bb.y_max)).max(0.0)).ceil() as i32;
    let y1 = (bb.y_max as f32 * scale).ceil() as i32;
    let (w, h) = ((x1 - x0).max(0) as u32, (y1 - y0).max(0) as u32);
    if w == 0 || h == 0 || w > 4096 || h > 4096 {
        return None;
    }
    let mut sink = Sink::new(w as usize, h as usize, scale, x0 as f32, y1 as f32, shear);
    face.outline_glyph(GlyphId(glyph), &mut sink)?;
    sink.close();
    Some(Bitmap { w, h, left: x0, top: y1, coverage: sink.finish() })
}

/// Accumulation buffer plus the outline walker that fills it.
struct Sink {
    w: usize,
    h: usize,
    /// Row length of `acc`: two spare cells absorb edges that touch the right border.
    stride: usize,
    acc: Vec<f32>,
    scale: f32,
    /// Bitmap origin in font space after scaling: left edge x, top edge y.
    ox: f32,
    oy: f32,
    start: (f32, f32),
    pen: (f32, f32),
    open: bool,
    shear: f32,
}

impl Sink {
    fn new(w: usize, h: usize, scale: f32, ox: f32, oy: f32, shear: f32) -> Self {
        let stride = w + 2;
        Self { w, h, stride, acc: vec![0.0; stride * h + 2], scale, ox, oy, start: (0.0, 0.0), pen: (0.0, 0.0), open: false, shear }
    }

    /// Font units to bitmap pixels (y grows downward).
    fn map(&self, x: f32, y: f32) -> (f32, f32) {
        (x * self.scale + y * self.scale * self.shear - self.ox, self.oy - y * self.scale)
    }

    fn line(&mut self, to: (f32, f32)) {
        let from = self.pen;
        self.edge(from, to);
        self.pen = to;
    }

    /// Adds the signed area of one straight edge.
    fn edge(&mut self, a: (f32, f32), b: (f32, f32)) {
        if a.1 == b.1 {
            return;
        }
        let (dir, p0, p1) = if a.1 < b.1 { (1.0, a, b) } else { (-1.0, b, a) };
        let slope = (p1.0 - p0.0) / (p1.1 - p0.1);
        let mut x = p0.0;
        let mut y_top = p0.1;
        if y_top < 0.0 {
            x -= y_top * slope;
            y_top = 0.0;
        }
        let y_end = p1.1.min(self.h as f32);
        if y_top >= y_end {
            return;
        }
        let first = y_top as usize;
        let last = (y_end.ceil() as usize).min(self.h);
        let max_x = self.w as f32;
        for row in first..last {
            let dy = ((row + 1) as f32).min(y_end) - (row as f32).max(y_top);
            let x_next = x + slope * dy;
            let d = dy * dir;
            let (lo, hi) = if x < x_next { (x, x_next) } else { (x_next, x) };
            let (lo, hi) = (lo.clamp(0.0, max_x), hi.clamp(0.0, max_x));
            let base = row * self.stride;
            let lo_i = lo.floor();
            let c0 = lo_i as usize;
            let c1 = hi.ceil() as usize;
            if c1 <= c0 + 1 {
                // the edge stays inside one pixel column
                let mid = 0.5 * (lo + hi) - lo_i;
                self.acc[base + c0] += d * (1.0 - mid);
                self.acc[base + c0 + 1] += d * mid;
            } else {
                // the edge crosses several columns: split its area by how much of
                // the row's height lies over each of them
                let span = 1.0 / (hi - lo);
                let lo_f = lo - lo_i;
                let first_part = 0.5 * span * (1.0 - lo_f) * (1.0 - lo_f);
                let hi_f = hi - (c1 as f32 - 1.0);
                let last_part = 0.5 * span * hi_f * hi_f;
                self.acc[base + c0] += d * first_part;
                if c1 == c0 + 2 {
                    self.acc[base + c0 + 1] += d * (1.0 - first_part - last_part);
                } else {
                    let second = span * (1.5 - lo_f);
                    self.acc[base + c0 + 1] += d * (second - first_part);
                    for c in c0 + 2..c1 - 1 {
                        self.acc[base + c] += d * span;
                    }
                    let before_last = second + (c1 - c0 - 3) as f32 * span;
                    self.acc[base + c1 - 1] += d * (1.0 - before_last - last_part);
                }
                self.acc[base + c1] += d * last_part;
            }
            x = x_next;
        }
    }

    fn close(&mut self) {
        if self.open {
            let s = self.start;
            self.line(s);
            self.open = false;
        }
    }

    /// Running sums along each row, clamped to 0..=255.
    fn finish(self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.w * self.h);
        for row in 0..self.h {
            let mut sum = 0.0f32;
            for c in 0..self.w {
                sum += self.acc[row * self.stride + c];
                out.push((sum.abs().min(1.0) * 255.0 + 0.5) as u8);
            }
        }
        out
    }
}

impl OutlineBuilder for Sink {
    fn move_to(&mut self, x: f32, y: f32) {
        self.close();
        let p = self.map(x, y);
        self.start = p;
        self.pen = p;
        self.open = true;
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let p = self.map(x, y);
        self.line(p);
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (p0, p1, p2) = (self.pen, self.map(x1, y1), self.map(x, y));
        let dev = ((p0.0 - 2.0 * p1.0 + p2.0).powi(2) + (p0.1 - 2.0 * p1.1 + p2.1).powi(2)).sqrt();
        let n = ((dev / (4.0 * FLATNESS)).sqrt().ceil() as usize).clamp(1, 64);
        for i in 1..=n {
            let t = i as f32 / n as f32;
            let u = 1.0 - t;
            let q = (u * u * p0.0 + 2.0 * u * t * p1.0 + t * t * p2.0, u * u * p0.1 + 2.0 * u * t * p1.1 + t * t * p2.1);
            self.line(q);
        }
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (p0, p1, p2, p3) = (self.pen, self.map(x1, y1), self.map(x2, y2), self.map(x, y));
        let d1 = ((p0.0 - 2.0 * p1.0 + p2.0).powi(2) + (p0.1 - 2.0 * p1.1 + p2.1).powi(2)).sqrt();
        let d2 = ((p1.0 - 2.0 * p2.0 + p3.0).powi(2) + (p1.1 - 2.0 * p2.1 + p3.1).powi(2)).sqrt();
        let n = ((0.75 * d1.max(d2) / FLATNESS).sqrt().ceil() as usize).clamp(1, 64);
        for i in 1..=n {
            let t = i as f32 / n as f32;
            let u = 1.0 - t;
            let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
            self.line((a * p0.0 + b * p1.0 + c * p2.0 + d * p3.0, a * p0.1 + b * p1.1 + c * p2.1 + d * p3.1));
        }
    }

    fn close(&mut self) {
        Sink::close(self);
    }
}
