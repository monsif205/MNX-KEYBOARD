// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Platform-neutral surface creation contract.

use crate::error::GlassResult;
use ash::{vk, Entry, Instance};
use std::ffi::CStr;

/// Anything that can produce a VkSurfaceKHR (a native window).
pub trait SurfaceSource {
    fn required_extensions(&self) -> &'static [&'static CStr];
    fn create_surface(&self, entry: &Entry, instance: &Instance) -> GlassResult<vk::SurfaceKHR>;
    fn pixel_size(&self) -> (u32, u32);
}
