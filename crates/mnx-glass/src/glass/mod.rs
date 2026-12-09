// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Liquid glass renderer: backdrop scene, blur pyramid, glass composition.

pub mod atlas;
pub mod backdrop;
pub mod fx;
pub mod governor;
pub mod blur;
pub mod compose;
pub mod config;
pub mod gpu_atlas;
pub mod material;
pub mod photo;
pub mod pipelines;
pub mod renderer;
pub mod scene;
pub mod targets;
pub mod uniforms;

pub use atlas::{Atlas, Uv};
pub use backdrop::Backdrop;
pub use fx::GlassFx;
pub use governor::QualityGovernor;
pub use config::GlassConfig;
pub use material::{Appearance, GlassMaterial, Profile};
pub use photo::PhotoSlot;
pub use renderer::GlassRenderer;
pub use scene::{Layer, SceneInput};
pub use uniforms::{FrameUniforms, MAX_SHAPES};

/// Blur pyramid depth (levels at 1/2 .. 1/32 resolution).
pub const MAX_LEVELS: usize = 5;
