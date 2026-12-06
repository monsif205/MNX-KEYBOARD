// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Atlas (CPU side): one RGBA texture shared by glyphs and image thumbnails.
//! The top band is shelf-packed for glyphs; the rest is a grid of square
//! thumbnail cells recycled least-recently-used. Pixel uploads are queued
//! here and copied to the GPU by the renderer at the start of a frame.
//! The size comes from GlassConfig, so small apps pay for a small atlas.

pub const CELL: u32 = 256;

pub struct Upload {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

/// Normalised texture rect: u0, v0, u1, v1.
pub type Uv = [f32; 4];

pub struct Atlas {
    size: u32,
    band: u32,
    shelf_x: u32,
    shelf_y: u32,
    shelf_h: u32,
    owner: Vec<u64>,
    used: Vec<u64>,
    tick: u64,
    pub pending: Vec<Upload>,
    /// Set when the glyph band filled up; the text cache then starts over.
    pub glyphs_full: bool,
    /// Counts band resets, so caches that hold atlas positions know when they are stale.
    pub epoch: u32,
    /// Unique per atlas, so a cache can tell a new atlas (new surface) from the one it filled.
    pub id: u64,
}

static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

impl Default for Atlas {
    fn default() -> Self {
        let c = crate::glass::GlassConfig::default();
        Self::new(c.atlas_size, c.glyph_band)
    }
}

impl Atlas {
    /// `size` is the side in pixels, `band` the rows reserved for glyphs.
    pub fn new(size: u32, band: u32) -> Self {
        let band = band.min(size);
        let cells = (size / CELL * ((size - band) / CELL)) as usize;
        Self {
            size,
            band,
            shelf_x: 0,
            shelf_y: 0,
            shelf_h: 0,
            owner: vec![u64::MAX; cells],
            used: vec![0; cells],
            tick: 0,
            pending: Vec::new(),
            glyphs_full: false,
            epoch: 0,
            id: NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        }
    }

    /// First row below the glyph band (where thumbnail cells, or a fixed picture, can live).
    pub fn band(&self) -> u32 {
        self.band
    }

    pub fn size(&self) -> u32 {
        self.size
    }

    /// Number of thumbnail cells (0 when the atlas holds glyphs only).
    pub fn cells(&self) -> usize {
        self.owner.len()
    }

    /// Texture rect of the pixel rect (x, y, w, h).
    pub fn uv(&self, x: u32, y: u32, w: u32, h: u32) -> Uv {
        let s = 1.0 / self.size as f32;
        [x as f32 * s, y as f32 * s, (x + w) as f32 * s, (y + h) as f32 * s]
    }

    /// Space for a glyph bitmap (1 px gutter). None once the band is full.
    pub fn alloc_glyph(&mut self, w: u32, h: u32) -> Option<(u32, u32)> {
        let (gw, gh) = (w + 1, h + 1);
        if gw > self.size {
            self.glyphs_full = true;
            return None;
        }
        if self.shelf_x + gw > self.size {
            self.shelf_y += self.shelf_h;
            self.shelf_x = 0;
            self.shelf_h = 0;
        }
        if self.shelf_y + gh > self.band {
            self.glyphs_full = true;
            return None;
        }
        let at = (self.shelf_x, self.shelf_y);
        self.shelf_x += gw;
        self.shelf_h = self.shelf_h.max(gh);
        Some(at)
    }

    /// Forgets every glyph so the band can be refilled.
    pub fn reset_glyphs(&mut self) {
        self.shelf_x = 0;
        self.shelf_y = 0;
        self.shelf_h = 0;
        self.glyphs_full = false;
        self.epoch = self.epoch.wrapping_add(1);
    }

    pub fn cell_origin(&self, cell: usize) -> (u32, u32) {
        let c = cell as u32;
        let per_row = self.size / CELL;
        ((c % per_row) * CELL, self.band + (c / per_row) * CELL)
    }

    /// Marks a cell as seen this frame so it is not recycled.
    pub fn touch_cell(&mut self, cell: usize) {
        if let Some(u) = self.used.get_mut(cell) {
            *u = self.tick;
        }
    }

    pub fn cell_owner(&self, cell: usize) -> u64 {
        self.owner.get(cell).copied().unwrap_or(u64::MAX)
    }

    /// Claims the least recently used cell for `key`; returns (cell, previous owner).
    /// Only call when `cells() > 0`.
    pub fn claim_cell(&mut self, key: u64) -> (usize, Option<u64>) {
        let cell = (0..self.owner.len()).min_by_key(|&i| (self.owner[i] != u64::MAX, self.used[i])).unwrap_or(0);
        let Some(slot) = self.owner.get_mut(cell) else { return (0, None) };
        let prev = *slot;
        *slot = key;
        self.used[cell] = self.tick;
        (cell, (prev != u64::MAX).then_some(prev))
    }

    pub fn next_frame(&mut self) {
        self.tick += 1;
    }

    pub fn queue(&mut self, x: u32, y: u32, w: u32, h: u32, rgba: Vec<u8>) {
        debug_assert_eq!(rgba.len(), (w * h * 4) as usize);
        self.pending.push(Upload { x, y, w, h, rgba });
    }
}
