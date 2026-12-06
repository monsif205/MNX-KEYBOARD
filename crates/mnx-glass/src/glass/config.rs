// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! GlassConfig: how much memory the renderer may use. The defaults suit the
//! photo-heavy demo; `compact()` suits small apps that draw only glass and text.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlassConfig {
    /// Side of the square glyph/thumbnail atlas (power of two, 256..=2048).
    pub atlas_size: u32,
    /// Atlas rows kept for glyphs; the rows below are thumbnail cells.
    /// Equal to `atlas_size` means no thumbnails at all.
    pub glyph_band: u32,
    /// Allocate the full-screen photo texture. Off: a 1x1 stand-in is used.
    pub photo: bool,
    /// Backdrop (scene + blur pyramid) resolution: 0 full, 1 half, 2 quarter.
    pub backdrop_shift: u32,
    /// Capacity of each frame's instance buffer (one instance = 96 bytes).
    pub max_instances: usize,
}

impl Default for GlassConfig {
    fn default() -> Self {
        Self { atlas_size: 2048, glyph_band: 512, photo: true, backdrop_shift: 0, max_instances: 4096 }
    }
}

impl GlassConfig {
    /// Glass and text only: about 1/16 of the default atlas, no photo texture,
    /// half-resolution backdrop, small instance buffers.
    pub fn compact() -> Self {
        Self { atlas_size: 512, glyph_band: 512, photo: false, backdrop_shift: 1, max_instances: 512 }
    }

    /// Values the renderer can rely on whatever the caller passed.
    pub fn sanitized(self) -> Self {
        let atlas_size = self.atlas_size.clamp(256, 2048).next_power_of_two().min(2048);
        let cell = crate::glass::atlas::CELL;
        let band = self.glyph_band.clamp(64, atlas_size);
        // thumbnail rows come in whole cells; a partial cell row is given to the glyphs
        let band = if band < atlas_size { (atlas_size - (atlas_size - band) / cell * cell).max(64) } else { band };
        Self { atlas_size, glyph_band: band, photo: self.photo, backdrop_shift: self.backdrop_shift.min(2), max_instances: self.max_instances.clamp(64, 65536) }
    }
}
