// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Shared bilinear clamp-to-edge sampler.

use crate::error::{GlassError, GlassResult};
use ash::{vk, Device};

pub fn linear_clamp(device: &Device) -> GlassResult<vk::Sampler> {
    let info = vk::SamplerCreateInfo::default()
        .mag_filter(vk::Filter::LINEAR)
        .min_filter(vk::Filter::LINEAR)
        .mipmap_mode(vk::SamplerMipmapMode::NEAREST)
        .address_mode_u(vk::SamplerAddressMode::CLAMP_TO_EDGE)
        .address_mode_v(vk::SamplerAddressMode::CLAMP_TO_EDGE)
        .address_mode_w(vk::SamplerAddressMode::CLAMP_TO_EDGE)
        .max_lod(0.0);
    unsafe { device.create_sampler(&info, None) }.map_err(GlassError::vk("vkCreateSampler"))
}
