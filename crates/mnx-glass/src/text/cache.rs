// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Glyph cache: rasterises each (face, glyph, size) once into the atlas.

use crate::glass::atlas::{Atlas, Uv};
use crate::text::fonts::FontSet;
use crate::text::raster;
use std::collections::HashMap;

#[derive(Clone, Copy)]
pub struct Glyph {
    pub uv: Uv,
    pub w: f32,
    pub h: f32,
    /// Bitmap offset from the pen: left, and top above the baseline.
    pub left: f32,
    pub top: f32,
}

#[derive(Default)]
pub struct GlyphCache {
    map: HashMap<(u8, u16, u16, bool), Option<Glyph>>,
}

impl GlyphCache {
    /// Forgets every cached glyph (the face set changed).
    pub fn clear(&mut self) {
        self.map.clear();
    }

    pub fn get(&mut self, fonts: &FontSet, atlas: &mut Atlas, face: u8, glyph: u16, px: f32, italic: bool) -> Option<Glyph> {
        if atlas.glyphs_full {
            self.map.clear();
            atlas.reset_glyphs();
        }
        let size = (px.round() as u16).max(1);
        *self.map.entry((face, glyph, size, italic)).or_insert_with(|| raster(fonts, atlas, face, glyph, size as f32, italic))
    }
}

fn raster(fonts: &FontSet, atlas: &mut Atlas, face: u8, glyph: u16, px: f32, italic: bool) -> Option<Glyph> {
    let shear = if italic && face == 0 { 0.21 } else { 0.0 };
    let bmp = raster::rasterize_sheared(&fonts.faces.get(face as usize)?.shaper, glyph, px, shear)?;
    // one empty pixel all round: linear sampling at a glyph's edge must not pick up the
    // neighbour, or thin lines show between letters (worse while a size is animating)
    let (w, h) = (bmp.w as usize, bmp.h as usize);
    let (pw, ph) = (w + 2, h + 2);
    let (x, y) = atlas.alloc_glyph(pw as u32, ph as u32)?;
    let mut rgba = vec![0u8; pw * ph * 4];
    for row in 0..h {
        for col in 0..w {
            let o = ((row + 1) * pw + col + 1) * 4;
            rgba[o..o + 4].copy_from_slice(&[255, 255, 255, bmp.coverage[row * w + col]]);
        }
    }
    atlas.queue(x, y, pw as u32, ph as u32, rgba);
    let uv = atlas.uv(x + 1, y + 1, bmp.w, bmp.h);
    Some(Glyph { uv, w: bmp.w as f32, h: bmp.h as f32, left: bmp.left as f32, top: bmp.top as f32 })
}
