// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Creates the logical device and its single graphics queue.

use crate::error::{GlassError, GlassResult};
use ash::{vk, Device, Instance};
use std::ffi::c_char;

pub fn create(
    instance: &Instance,
    physical: vk::PhysicalDevice,
    queue_family: u32,
) -> GlassResult<(Device, vk::Queue)> {
    let priorities = [1.0f32];
    let queues = [vk::DeviceQueueCreateInfo::default()
        .queue_family_index(queue_family)
        .queue_priorities(&priorities)];
    let ext: [*const c_char; 1] = [ash::khr::swapchain::NAME.as_ptr()];

    let info = vk::DeviceCreateInfo::default()
        .queue_create_infos(&queues)
        .enabled_extension_names(&ext);

    let device = unsafe { instance.create_device(physical, &info, None) }
        .map_err(GlassError::vk("vkCreateDevice"))?;
    let queue = unsafe { device.get_device_queue(queue_family, 0) };
    Ok((device, queue))
}
