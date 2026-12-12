// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Per-frame uniform block, layout identical to `Frame` in every shader.

pub const MAX_SHAPES: usize = 16;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct FrameUniforms {
    /// width, height, 1/width, 1/height
    pub screen: [f32; 4],
    /// animation time s, dt s, blur spread, reserved
    pub time: [f32; 4],
    /// light dir xy, intensity, reserved
    pub light: [f32; 4],
    /// shape count, merge smoothness px, reserved, reserved
    pub liquid: [f32; 4],
    /// touch x, y px, strength 0..1, radius px
    pub touch: [f32; 4],
    /// center x, y, half width, half height (px)
    pub shapes: [[f32; 4]; MAX_SHAPES],
    /// corner radius px, color rgb
    pub shape_info: [[f32; 4]; MAX_SHAPES],
    /// second light: dir xy, intensity, height
    pub light2: [f32; 4],
    /// press ripple: x, y px, ring radius px, strength
    pub ripple: [f32; 4],
    /// backdrop: x = 0 dark scene .. 1 light scene (face tone of the glass)
    pub backdrop: [f32; 4],
    /// live multipliers (see `GlassFx`): refraction, blur, reflection, dispersion
    pub fx: [f32; 4],
    /// backdrop palette, written by `Backdrop::apply` (all zero = original demo scene):
    /// [0] top rgb + 1, [1] bottom rgb + dots, [2..6] blob rgb + strength, [6] streaks, motion
    pub back: [[f32; 4]; BACK_VEC4S],
}

/// Size of the backdrop block in vec4s.
pub const BACK_VEC4S: usize = 7;

impl Default for FrameUniforms {
    fn default() -> Self {
        Self {
            screen: [0.0; 4],
            time: [0.0; 4],
            light: [0.0; 4],
            liquid: [0.0; 4],
            touch: [0.0; 4],
            shapes: [[0.0; 4]; MAX_SHAPES],
            shape_info: [[0.0; 4]; MAX_SHAPES],
            light2: [0.0; 4],
            ripple: [0.0; 4],
            backdrop: [0.0; 4],
            fx: [1.0; 4],
            back: [[0.0; 4]; BACK_VEC4S],
        }
    }
}

impl FrameUniforms {
    pub fn set_screen(&mut self, w: u32, h: u32) {
        let (w, h) = (w.max(1) as f32, h.max(1) as f32);
        self.screen = [w, h, 1.0 / w, 1.0 / h];
    }

    /// Starts a new merge group with smoothness `k` px (0 = shapes only touch, never melt).
    pub fn begin_group(&mut self, k: f32) {
        self.liquid[0] = 0.0;
        self.liquid[1] = k.max(0.0);
    }

    /// Adds a rounded rectangle to the merge group; ignored beyond MAX_SHAPES.
    pub fn push_rrect(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, color: [f32; 3]) {
        let i = self.liquid[0] as usize;
        if i < MAX_SHAPES {
            let (hw, hh) = (w.max(0.0) * 0.5, h.max(0.0) * 0.5);
            self.shapes[i] = [x + hw, y + hh, hw, hh];
            self.shape_info[i] = [radius.clamp(0.0, hw.min(hh)), color[0], color[1], color[2]];
            self.liquid[0] = (i + 1) as f32;
        }
    }

    pub fn push_circle(&mut self, cx: f32, cy: f32, r: f32, color: [f32; 3]) {
        self.push_rrect(cx - r, cy - r, 2.0 * r, 2.0 * r, r, color);
    }

    pub fn shape_count(&self) -> usize {
        self.liquid[0] as usize
    }
}
