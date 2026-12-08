// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! DrawList: per-frame instance batch built by the app, drawn in order.

use crate::glass::material::GlassMaterial;
use crate::ui::font;
use crate::ui::icon::Icon;
use crate::ui::prim::{Instance, Kind};
use crate::glass::atlas::Uv;
use crate::ui::rect::Rect;

/// A run of instances drawn under one scissor rect (x, y, w, h in pixels).
#[derive(Clone, Copy, Debug)]
pub struct Batch {
    pub start: u32,
    pub clip: Option<[f32; 4]>,
}

#[derive(Default)]
pub struct DrawList {
    pub items: Vec<Instance>,
    /// Scissor changes in draw order; instances before the first batch are unclipped.
    pub batches: Vec<Batch>,
    stack: Vec<[f32; 4]>,
}

fn kind(k: Kind) -> f32 {
    k as u32 as f32
}

fn glass_instance(rect: Rect, m: &GlassMaterial, k: Kind) -> Instance {
    Instance {
        rect: rect.to_array(),
        color: m.tint,
        p0: [m.radius, kind(k), m.refraction, m.dispersion],
        p1: [m.blur, m.specular, m.saturation, m.band],
        p2: [m.border, m.edge_shade, m.adapt, m.zoom],
        p3: [m.profile as u32 as f32, m.ior.max(1.0), m.blur_falloff.clamp(0.0, 1.0), m.sheen.clamp(0.0, 1.0)],
    }
}

impl DrawList {
    pub fn clear(&mut self) {
        self.items.clear();
        self.batches.clear();
        self.stack.clear();
    }

    fn mark(&mut self, clip: Option<[f32; 4]>) {
        let start = self.items.len() as u32;
        match self.batches.last_mut() {
            Some(b) if b.start == start => b.clip = clip,
            _ => self.batches.push(Batch { start, clip }),
        }
    }

    /// Everything drawn until the matching pop_clip is cut to `rect`
    /// (intersected with any enclosing clip).
    pub fn push_clip(&mut self, rect: Rect) {
        let mut r = [rect.x, rect.y, rect.x + rect.w, rect.y + rect.h];
        if let Some(p) = self.stack.last() {
            r = [r[0].max(p[0]), r[1].max(p[1]), r[2].min(p[2]), r[3].min(p[3])];
        }
        self.stack.push(r);
        self.mark(Some(r));
    }

    pub fn pop_clip(&mut self) {
        self.stack.pop();
        let top = self.stack.last().copied();
        self.mark(top);
    }

    pub fn solid(&mut self, rect: Rect, radius: f32, color: [f32; 4]) {
        self.items.push(Instance {
            rect: rect.to_array(),
            color,
            p0: [radius, kind(Kind::Solid), 0.0, 0.0],
            ..Default::default()
        });
    }

    /// Soft shadow. `hidden` > 0: pixels deeper than that inside the shape are
    /// covered by the opaque glass above and are skipped entirely.
    pub fn shadow(&mut self, rect: Rect, radius: f32, softness: f32, hidden: f32, color: [f32; 4]) {
        self.items.push(Instance {
            rect: rect.to_array(),
            color,
            p0: [radius, kind(Kind::Shadow), 0.0, 0.0],
            p2: [0.0, 0.0, softness, hidden],
            ..Default::default()
        });
    }

    /// Shadow of a glass shape that carries the colours seen through it, with
    /// a caustic: light focused by the glass into a bright patch inside the
    /// shadow. `offset` is how far the shadow sits from its glass.
    pub fn glass_shadow(&mut self, rect: Rect, radius: f32, softness: f32, offset: (f32, f32), color_amount: f32, caustic: f32) {
        self.items.push(Instance {
            rect: rect.offset(offset.0, offset.1).to_array(),
            color: [0.0, 0.0, 0.0, 0.42],
            p0: [radius, kind(Kind::Shadow), 0.0, 0.0],
            p1: [color_amount.clamp(0.0, 1.0), caustic.max(0.0), offset.0, offset.1],
            p2: [0.0, 0.0, softness, 0.0],
            ..Default::default()
        });
    }

    /// Icon whose colour comes from what is behind it (Apple vibrancy), 0..1.
    pub fn icon_vibrant(&mut self, rect: Rect, icon: Icon, color: [f32; 4], vibrancy: f32) {
        self.items.push(Instance {
            rect: rect.to_array(),
            color,
            p0: [0.0, kind(Kind::Icon), 0.0, 0.0],
            p2: [0.0, icon as u32 as f32, 0.0, vibrancy],
            ..Default::default()
        });
    }

    /// Smooth glyph with vibrancy 0..1.
    pub fn glyph_vibrant(&mut self, rect: Rect, uv: Uv, color: [f32; 4], vibrancy: f32) {
        self.items.push(Instance {
            rect: rect.to_array(),
            color,
            p0: [0.0, kind(Kind::Text), 0.0, 0.0],
            p1: uv,
            p2: [0.0, 0.0, 0.0, vibrancy],
            ..Default::default()
        });
    }

    pub fn glass(&mut self, rect: Rect, m: &GlassMaterial) {
        self.items.push(glass_instance(rect, m, Kind::Glass));
    }

    /// One glass body made of every shape in the frame's merge group, drawn
    /// inside `area`; shapes melt together where they come close.
    pub fn glass_group(&mut self, area: Rect, m: &GlassMaterial) {
        self.items.push(glass_instance(area, m, Kind::Group));
    }

    /// Stroked vector icon filling the square `rect`.
    /// Solid variant of an icon (the selected tab of an iOS bar).
    pub fn icon_filled(&mut self, rect: Rect, icon: Icon, color: [f32; 4]) {
        self.items.push(Instance {
            rect: rect.to_array(),
            color,
            p0: [0.0, kind(Kind::Icon), 0.0, 0.0],
            p2: [1.0, icon as u32 as f32, 0.0, 0.0],
            ..Default::default()
        });
    }

    pub fn icon(&mut self, rect: Rect, icon: Icon, color: [f32; 4]) {
        self.items.push(Instance {
            rect: rect.to_array(),
            color,
            p0: [0.0, kind(Kind::Icon), 0.0, 0.0],
            p2: [0.0, icon as u32 as f32, 0.0, 0.0],
            ..Default::default()
        });
    }

    /// Image from the atlas (`photo` false) or the photo slot, `uv` = u0 v0 u1 v1.
    pub fn image(&mut self, rect: Rect, radius: f32, uv: Uv, photo: bool, color: [f32; 4]) {
        self.items.push(Instance {
            rect: rect.to_array(),
            color,
            p0: [radius, kind(Kind::Image), if photo { 1.0 } else { 0.0 }, 0.0],
            p1: uv,
            ..Default::default()
        });
    }

    /// One smooth glyph: coverage from the atlas alpha at `uv`.
    pub fn glyph(&mut self, rect: Rect, uv: Uv, color: [f32; 4]) {
        self.items.push(Instance { rect: rect.to_array(), color, p0: [0.0, kind(Kind::Text), 0.0, 0.0], p1: uv, ..Default::default() });
    }

    /// Draws text with font pixels of `scale` px. Returns the advance width.
    pub fn text(&mut self, x: f32, y: f32, scale: f32, color: [f32; 4], s: &str) -> f32 {
        let mut pen = x;
        for c in s.chars() {
            if let Some(cell) = font::cell(c) {
                self.items.push(Instance {
                    rect: [pen, y, font::GLYPH_W * scale, font::GLYPH_H * scale],
                    color,
                    p0: [0.0, kind(Kind::Glyph), 0.0, 0.0],
                    p2: [0.0, cell as f32, 0.0, 0.0],
                    ..Default::default()
                });
            }
            pen += font::ADVANCE * scale;
        }
        pen - x
    }

    pub fn text_width(scale: f32, s: &str) -> f32 {
        s.chars().count() as f32 * font::ADVANCE * scale - scale
    }
}
