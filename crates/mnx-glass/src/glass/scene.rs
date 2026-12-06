// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! SceneInput: everything the app fills each frame, plus the text and image
//! services that need the atlas, wrapped so one call does the borrowing.

use crate::glass::{Atlas, FrameUniforms, GlassConfig, PhotoSlot};
use crate::media::{ImageStore, Source};
use crate::text::{TextStyle, TextSystem};
use crate::ui::{DrawList, Rect};
use crate::glass::atlas::Uv;

/// Where helper draws go.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Layer {
    /// Drawn into the backdrop before blur: glass bends and frosts it (photos, lists).
    Content,
    /// Drawn on top in the final pass: glass, bars, labels on glass.
    Overlay,
}

pub struct SceneInput {
    /// Overlay layer.
    pub list: DrawList,
    /// Content layer. Do not put glass here; glass reads this layer.
    pub content: DrawList,
    pub layer: Layer,
    pub uniforms: FrameUniforms,
    /// Blur pyramid depth, 1..=MAX_LEVELS.
    pub blur_levels: u32,
    pub atlas: Atlas,
    pub photo: PhotoSlot,
    pub text: TextSystem,
    pub images: ImageStore,
}

impl Default for SceneInput {
    fn default() -> Self {
        Self {
            list: DrawList::default(),
            content: DrawList::default(),
            layer: Layer::Overlay,
            uniforms: FrameUniforms::default(),
            blur_levels: 3,
            atlas: Atlas::default(),
            photo: PhotoSlot::default(),
            text: TextSystem::default(),
            images: ImageStore::default(),
        }
    }
}

impl SceneInput {
    /// Scene input whose atlas and photo slot match `cfg`.
    pub fn with_config(cfg: &GlassConfig) -> Self {
        let cfg = cfg.sanitized();
        let mut images = ImageStore::default();
        if !cfg.photo {
            images.photo_max = 0;
        }
        Self {
            atlas: Atlas::new(cfg.atlas_size, cfg.glyph_band),
            photo: if cfg.photo { PhotoSlot::default() } else { PhotoSlot::disabled() },
            images,
            ..Self::default()
        }
    }

    /// Starts a frame: clears draw data and moves finished decodes onto the GPU queue.
    pub fn begin(&mut self) {
        self.list.clear();
        self.content.clear();
        self.layer = Layer::Overlay;
        self.images.pump(&mut self.atlas, &mut self.photo);
    }

    /// Smooth text (any script, Arabic right to left) in `area`; returns its width.
    pub fn label(&mut self, area: Rect, style: TextStyle, text: &str) -> f32 {
        let list = match self.layer {
            Layer::Content => &mut self.content,
            Layer::Overlay => &mut self.list,
        };
        self.text.draw(list, &mut self.atlas, area, style, text)
    }

    /// Wrapped paragraph text from the top of `area`; returns the height used.
    pub fn paragraph(&mut self, area: Rect, style: TextStyle, text: &str) -> f32 {
        let list = match self.layer {
            Layer::Content => &mut self.content,
            Layer::Overlay => &mut self.list,
        };
        self.text.draw_wrapped(list, &mut self.atlas, area, style, text)
    }

    /// The list of the current layer.
    pub fn draw(&mut self) -> &mut DrawList {
        match self.layer {
            Layer::Content => &mut self.content,
            Layer::Overlay => &mut self.list,
        }
    }

    pub fn measure(&mut self, text: &str, px: f32) -> f32 {
        self.text.measure(text, px)
    }

    /// Thumbnail for `key` if decoded (decode starts on first call).
    pub fn thumb(&mut self, key: u64, src: impl FnOnce() -> Source) -> Option<Uv> {
        self.images.thumb(&mut self.atlas, key, src)
    }
}
