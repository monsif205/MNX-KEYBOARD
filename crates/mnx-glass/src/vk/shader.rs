// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! SPIR-V module loading from build-time compiled bytes.

use crate::error::{GlassError, GlassResult};
use ash::{vk, Device};

pub fn module(device: &Device, name: &'static str, spirv: &[u8]) -> GlassResult<vk::ShaderModule> {
    let words = ash::util::read_spv(&mut std::io::Cursor::new(spirv)).map_err(|_| GlassError::InvalidShader(name))?;
    let info = vk::ShaderModuleCreateInfo::default().code(&words);
    unsafe { device.create_shader_module(&info, None) }.map_err(GlassError::vk("vkCreateShaderModule"))
}

/// Embedded SPIR-V produced by build.rs.
pub mod spirv {
    pub const SCENE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/scene.spv"));
    pub const DOWN: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/down.spv"));
    pub const UP: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/up.spv"));
    pub const BLIT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/blit.spv"));
    pub const UI: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/ui.spv"));
}
