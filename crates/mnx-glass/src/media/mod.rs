// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Media: decoding photos off the UI thread and placing them on the GPU.

pub mod video;
pub mod decode;
pub mod loader;
pub mod store;

pub use loader::Source;
pub use store::ImageStore;
