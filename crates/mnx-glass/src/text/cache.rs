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
    map: HashMap<(u8, u16, u16), Option<Glyph>>,
}

impl GlyphCache {
    /// Forgets every cached glyph (the face set changed).
    pub fn clear(&mut self) {
        self.map.clear();
    }

    pub fn get(&mut self, fonts: &FontSet, atlas: &mut Atlas, face: u8, glyph: u16, px: f32) -> Option<Glyph> {
        if atlas.glyphs_full {
            self.map.clear();
            atlas.reset_glyphs();
        }
        let size = (px.round() as u16).max(1);
        *self.map.entry((face, glyph, size)).or_insert_with(|| raster(fonts, atlas, face, glyph, size as f32))
    }
}

fn raster(fonts: &FontSet, atlas: &mut Atlas, face: u8, glyph: u16, px: f32) -> Option<Glyph> {
    let bmp = raster::rasterize(&fonts.faces.get(face as usize)?.shaper, glyph, px)?;
    let (x, y) = atlas.alloc_glyph(bmp.w, bmp.h)?;
    let mut rgba = Vec::with_capacity(bmp.coverage.len() * 4);
    for a in bmp.coverage {
        rgba.extend_from_slice(&[255, 255, 255, a]);
    }
    atlas.queue(x, y, bmp.w, bmp.h, rgba);
    Some(Glyph { uv: atlas.uv(x, y, bmp.w, bmp.h), w: bmp.w as f32, h: bmp.h as f32, left: bmp.left as f32, top: bmp.top as f32 })
}
