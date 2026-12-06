// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Live performance numbers shown by apps: frame pacing, GPU time, CPU and RAM.

pub mod clock;
pub mod proc;

pub use clock::FrameClock;
pub use proc::{ProcSampler, SystemStats};

#[derive(Clone, Debug, Default)]
pub struct Stats {
    pub fps: f32,
    pub frame_ms: f32,
    pub gpu_ms: Option<f32>,
    pub system: SystemStats,
    pub gpu_name: String,
    pub width: u32,
    pub height: u32,
}
