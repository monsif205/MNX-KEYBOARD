// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Memory type selection and allocation.

use crate::error::{GlassError, GlassResult};
use crate::vk::GpuCore;
use ash::vk;

pub fn find_type(core: &GpuCore, type_bits: u32, want: vk::MemoryPropertyFlags) -> Option<u32> {
    let props = &core.memory;
    (0..props.memory_type_count).find(|&i| {
        type_bits & (1 << i) != 0 && props.memory_types[i as usize].property_flags.contains(want)
    })
}

pub fn allocate(core: &GpuCore, reqs: vk::MemoryRequirements, want: vk::MemoryPropertyFlags) -> GlassResult<vk::DeviceMemory> {
    let index = find_type(core, reqs.memory_type_bits, want)
        .ok_or(GlassError::Vulkan { call: "find memory type", result: vk::Result::ERROR_OUT_OF_DEVICE_MEMORY })?;
    let info = vk::MemoryAllocateInfo::default().allocation_size(reqs.size).memory_type_index(index);
    unsafe { core.device.allocate_memory(&info, None) }.map_err(GlassError::vk("vkAllocateMemory"))
}
