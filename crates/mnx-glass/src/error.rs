// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Library-wide error type.

use ash::vk;
use std::fmt;

#[derive(Debug)]
pub enum GlassError {
    LoaderUnavailable(String),
    Vulkan { call: &'static str, result: vk::Result },
    NoSuitableGpu,
    NoSurfaceFormat,
    WindowMissing,
    InvalidShader(&'static str),
}

pub type GlassResult<T> = Result<T, GlassError>;

impl GlassError {
    pub fn vk(call: &'static str) -> impl FnOnce(vk::Result) -> GlassError {
        move |result| GlassError::Vulkan { call, result }
    }
}

impl fmt::Display for GlassError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GlassError::LoaderUnavailable(m) => write!(f, "vulkan loader unavailable: {m}"),
            GlassError::Vulkan { call, result } => write!(f, "{call} failed: {result:?}"),
            GlassError::NoSuitableGpu => write!(f, "no gpu with graphics+present support"),
            GlassError::NoSurfaceFormat => write!(f, "surface reports no formats"),
            GlassError::WindowMissing => write!(f, "native window not available"),
            GlassError::InvalidShader(n) => write!(f, "invalid SPIR-V: {n}"),
        }
    }
}

impl std::error::Error for GlassError {}
