// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Vulkan core: device, swapchain, resources, per-frame submission.

pub mod buffer;
pub mod cache;
pub mod commands;
pub mod context;
pub mod descriptors;
pub mod device;
pub mod frame;
#[cfg(feature = "headless")]
pub mod headless;
pub mod image;
pub mod loader;
pub mod memory;
pub mod physical;
pub mod pipeline;
pub mod renderpass;
pub mod sampler;
pub mod shader;
pub mod surface;
pub mod swapchain;
pub mod sync;
pub mod timing;
pub mod upload;

pub use context::{Gpu, GpuCore};
pub use frame::{FrameRecorder, OffscreenCtx, PresentCtx};
pub use surface::SurfaceSource;
pub use swapchain::Swapchain;

/// Frames the CPU may record ahead of the GPU.
pub const FRAMES_IN_FLIGHT: usize = 2;
