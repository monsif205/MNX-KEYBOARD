// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Photo slot (CPU side): one large texture for the image shown full screen.
//! Setting new pixels queues a single upload; the renderer copies it next frame.
//! Its side comes from GlassConfig (`photo` off: no texture, uploads ignored).

pub const PHOTO_MAX: u32 = 2048;

pub struct PhotoSlot {
    pub pending: Option<(u32, u32, Vec<u8>)>,
    /// Size of what the texture currently holds.
    pub size: (u32, u32),
    /// Changes every time new pixels are set, so apps can tell photos apart.
    pub generation: u64,
    /// Side of the GPU texture; 0 when the app runs without a photo slot.
    max: u32,
}

impl Default for PhotoSlot {
    fn default() -> Self {
        Self { pending: None, size: (0, 0), generation: 0, max: PHOTO_MAX }
    }
}

impl PhotoSlot {
    /// Slot without any GPU texture: every `set` is ignored.
    pub fn disabled() -> Self {
        Self { max: 0, ..Self::default() }
    }

    pub fn max(&self) -> u32 {
        self.max
    }

    /// `rgba` must be at most `max()` on each side.
    pub fn set(&mut self, w: u32, h: u32, rgba: Vec<u8>) {
        if self.max == 0 {
            return;
        }
        let (w, h) = (w.min(self.max), h.min(self.max));
        self.size = (w, h);
        self.generation += 1;
        self.pending = Some((w, h, rgba));
    }

    /// Texture rect covering the photo.
    pub fn uv(&self) -> [f32; 4] {
        let s = 1.0 / self.max.max(1) as f32;
        [0.0, 0.0, self.size.0 as f32 * s, self.size.1 as f32 * s]
    }
}
