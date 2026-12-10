// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Smooth text: system fonts, Arabic shaping and right-to-left layout,
//! glyphs cached in the atlas and drawn as coverage quads.

pub mod cache;
pub mod fonts;
pub mod raster;
pub mod shape;
pub mod wrap;

use crate::glass::atlas::Atlas;
use crate::ui::{DrawList, Rect};
use cache::GlyphCache;
use fonts::{FontSet, FontStore};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Align {
    /// Start edge of the text's own direction: left for Latin, right for Arabic.
    Start,
    /// End edge of the text's own direction.
    End,
    Center,
    Left,
    Right,
}

/// Size in pixels, colour and alignment of a line.
#[derive(Clone, Copy, Debug)]
pub struct TextStyle {
    pub px: f32,
    pub color: [f32; 4],
    pub align: Align,
    /// 0..1, colour taken from what is behind the text (Apple vibrancy).
    pub vibrancy: f32,
    /// Heavier strokes (drawn twice, half a pixel apart).
    pub bold: bool,
    /// Letters leaning right (outline sheared 12 degrees; Arabic is left upright).
    pub italic: bool,
}

impl TextStyle {
    pub fn new(px: f32, color: [f32; 4]) -> Self {
        Self { px, color, align: Align::Start, vibrancy: 0.0, bold: false, italic: false }
    }

    pub fn vibrant(self, vibrancy: f32) -> Self {
        Self { vibrancy, ..self }
    }

    pub fn bold(self) -> Self {
        Self { bold: true, ..self }
    }

    pub fn italic(self) -> Self {
        Self { italic: true, ..self }
    }

    pub fn align(self, align: Align) -> Self {
        Self { align, ..self }
    }
}

pub struct TextSystem {
    fonts: Option<Option<FontSet>>,
    store: FontStore,
    cache: GlyphCache,
    arabic: bool,
}

impl Default for TextSystem {
    fn default() -> Self {
        Self { fonts: None, store: FontStore::default(), cache: GlyphCache::default(), arabic: true }
    }
}

impl TextSystem {
    /// Whether the Arabic face is part of the font set (on by default). Apps
    /// that show Latin text only can leave it off and never read that font.
    pub fn set_arabic(&mut self, on: bool) {
        if self.arabic != on {
            self.arabic = on;
            self.fonts = None;
            self.cache.clear();
        }
    }

    fn fonts(&mut self) -> Option<&FontSet> {
        let (store, arabic) = (&mut self.store, self.arabic);
        self.fonts.get_or_insert_with(|| store.set(arabic)).as_ref()
    }

    /// Width in pixels of `text` at size `px`.
    pub fn measure(&mut self, text: &str, px: f32) -> f32 {
        self.fonts().map_or(0.0, |f| shape::shape(f, text, px).width)
    }

    /// Line ranges of `text` wrapped to `width`.
    pub fn wrap(&mut self, text: &str, px: f32, width: f32) -> Vec<std::ops::Range<usize>> {
        self.fonts().map_or_else(|| std::iter::once(0..text.len()).collect(), |f| wrap::wrap(f, text, px, width))
    }

    /// Distance between baselines for size `px`.
    pub fn line_height(px: f32) -> f32 {
        (px * 1.35).round()
    }

    /// Draws `text` wrapped inside `area` (from its top). Returns the height used.
    pub fn draw_wrapped(&mut self, list: &mut DrawList, atlas: &mut Atlas, area: Rect, style: TextStyle, text: &str) -> f32 {
        let lh = Self::line_height(style.px);
        let lines = self.wrap(text, style.px, area.w);
        for (i, r) in lines.iter().enumerate() {
            let row = Rect::new(area.x, area.y + i as f32 * lh, area.w, lh);
            if row.y > area.y + area.h {
                break;
            }
            self.draw(list, atlas, row, style, text[r.clone()].trim_end());
        }
        lines.len() as f32 * lh
    }

    /// Height `text` takes wrapped to `width`.
    pub fn wrapped_height(&mut self, text: &str, px: f32, width: f32) -> f32 {
        self.wrap(text, px, width).len() as f32 * Self::line_height(px)
    }

    /// True if the first strong character is right to left.
    pub fn is_rtl(&mut self, text: &str) -> bool {
        self.fonts().is_some_and(|f| shape::shape(f, text, 1.0).rtl)
    }

    /// Draws one line inside `area` (vertically centred). Returns its width.
    pub fn draw(&mut self, list: &mut DrawList, atlas: &mut Atlas, area: Rect, style: TextStyle, text: &str) -> f32 {
        let TextStyle { px, color, align, vibrancy, bold, italic } = style;
        if self.fonts().is_none() {
            return 0.0;
        }
        let Some(Some(fonts)) = self.fonts.as_ref() else { return 0.0 };
        let line = shape::shape(fonts, text, px);
        let f0 = &fonts.faces[0];
        let scale = px / f0.units_per_em;
        let (asc, desc) = (f0.ascent * scale, -f0.descent * scale);
        let baseline = area.y + (area.h - (asc + desc)) * 0.5 + asc;
        let start_right = line.rtl;
        let x0 = match (align, start_right) {
            (Align::Center, _) => area.x + (area.w - line.width) * 0.5,
            (Align::Left, _) | (Align::Start, false) | (Align::End, true) => area.x,
            (Align::Right, _) | (Align::Start, true) | (Align::End, false) => area.x + area.w - line.width,
        };
        for g in &line.glyphs {
            let Some(c) = self.cache.get(fonts, atlas, g.face, g.glyph, px, italic) else { continue };
            let x = (x0 + g.x + c.left).round();
            let y = (baseline + g.y - c.top).round();
            list.glyph_vibrant(Rect::new(x, y, c.w, c.h), c.uv, color, vibrancy);
            if bold {
                // a second pass half a pixel to the right thickens every stroke
                let d = (px * 0.045).max(0.8);
                list.glyph_vibrant(Rect::new(x + d * 0.5, y, c.w, c.h), c.uv, color, vibrancy);
                list.glyph_vibrant(Rect::new(x + d, y, c.w, c.h), c.uv, color, vibrancy);
            }
        }
        line.width
    }
}
