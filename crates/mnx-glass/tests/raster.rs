// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! The glyph rasteriser must agree with a brute-force supersampled rendering of the same
//! outline. Skips fonts that are not installed on the machine.

use mnx_glass::text::raster;
use rustybuzz::ttf_parser::{GlyphId, OutlineBuilder};
use rustybuzz::Face;

/// Ground truth: fine polyline outline, nonzero winding sampled on an 8x8 grid per pixel.
struct Poly { pts: Vec<Vec<(f64, f64)>>, cur: Vec<(f64, f64)> }
impl Poly { fn flush(&mut self) { if self.cur.len() > 1 { let c = std::mem::take(&mut self.cur); self.pts.push(c); } else { self.cur.clear(); } } }
impl OutlineBuilder for Poly {
    fn move_to(&mut self, x: f32, y: f32) { self.flush(); self.cur.push((x as f64, y as f64)); }
    fn line_to(&mut self, x: f32, y: f32) { self.cur.push((x as f64, y as f64)); }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let p0 = *self.cur.last().unwrap(); let (p1, p2) = ((x1 as f64, y1 as f64), (x as f64, y as f64));
        for i in 1..=64 { let t = i as f64 / 64.0; let u = 1.0 - t; self.cur.push((u*u*p0.0 + 2.0*u*t*p1.0 + t*t*p2.0, u*u*p0.1 + 2.0*u*t*p1.1 + t*t*p2.1)); }
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let p0 = *self.cur.last().unwrap(); let (p1, p2, p3) = ((x1 as f64, y1 as f64), (x2 as f64, y2 as f64), (x as f64, y as f64));
        for i in 1..=64 { let t = i as f64 / 64.0; let u = 1.0 - t; let (a,b,c,d) = (u*u*u, 3.0*u*u*t, 3.0*u*t*t, t*t*t); self.cur.push((a*p0.0+b*p1.0+c*p2.0+d*p3.0, a*p0.1+b*p1.1+c*p2.1+d*p3.1)); }
    }
    fn close(&mut self) { self.flush(); }
}
fn winding(polys: &[Vec<(f64, f64)>], x: f64, y: f64) -> i32 {
    let mut w = 0;
    for poly in polys {
        for i in 0..poly.len() {
            let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
            if (a.1 <= y) != (b.1 <= y) {
                let t = (y - a.1) / (b.1 - a.1);
                if a.0 + t * (b.0 - a.0) > x { w += if b.1 > a.1 { 1 } else { -1 }; }
            }
        }
    }
    w
}
fn reference(face: &Face, gid: u16, px: f32, w: usize, h: usize, left: i32, top: i32) -> Vec<f64> {
    let s = px as f64 / face.units_per_em() as f64;
    let mut p = Poly { pts: vec![], cur: vec![] };
    face.outline_glyph(GlyphId(gid), &mut p);
    p.flush();
    // to pixel space (y down)
    let polys: Vec<Vec<(f64, f64)>> = p.pts.iter().map(|c| c.iter().map(|&(x, y)| (x * s - left as f64, top as f64 - y * s)).collect()).collect();
    let n = 16;
    let mut out = vec![0.0; w * h];
    for py in 0..h { for pxl in 0..w {
        let mut c = 0;
        for sy in 0..n { for sx in 0..n {
            let (x, y) = (pxl as f64 + (sx as f64 + 0.5) / n as f64, py as f64 + (sy as f64 + 0.5) / n as f64);
            if winding(&polys, x, y) != 0 { c += 1; }
        } }
        out[py * w + pxl] = c as f64 / (n * n) as f64 * 255.0;
    } }
    out
}

#[test]
fn matches_supersampled_reference() {
    for path in ["/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf"] {
        let Ok(bytes) = std::fs::read(path) else { println!("skip {path}"); continue };
        let bytes: &'static [u8] = Box::leak(bytes.into_boxed_slice());
        let face = Face::from_slice(bytes, 0).unwrap();
        let (mut mine_worst, mut mine_sum, mut n) = (0.0f64, 0.0f64, 0);
        let chars: Vec<char> = "0123456789.,+-×÷=%eAaBgQRsخطأ٣٤ثشعم@&$".chars().collect();
        for px in [14.0f32, 30.0] {
            for &c in &chars {
                let Some(gid) = face.glyph_index(c) else { continue };
                let Some(b) = raster::rasterize(&face, gid.0, px) else { continue };
                let reff = reference(&face, gid.0, px, b.w as usize, b.h as usize, b.left, b.top);
                let md = |v: &dyn Fn(usize) -> f64| { let mut s = 0.0; for i in 0..reff.len() { s += (v(i) - reff[i]).abs(); } s / reff.len() as f64 };
                let m = md(&|i| b.coverage[i] as f64);
                mine_worst = mine_worst.max(m); mine_sum += m; n += 1;
            }
        }
        assert!(n > 20, "too few glyphs compared in {path}");
        println!("{path}: {n} glyphs, mean abs error {:.3}/255, worst glyph {mine_worst:.3}", mine_sum / n as f64);
        assert!(mine_sum / (n as f64) < 1.5, "average error too high in {path}");
        assert!(mine_worst < 6.0, "a glyph is far from the reference in {path}");
    }
}
