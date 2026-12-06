// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Command pool and per-frame command buffers: one offscreen + one present per slot.

use crate::error::{GlassError, GlassResult};
use crate::vk::FRAMES_IN_FLIGHT;
use ash::{vk, Device};

#[derive(Clone, Copy)]
pub struct SlotBuffers {
    /// Scene and blur work; submitted before the swapchain image is acquired.
    pub offscreen: vk::CommandBuffer,
    /// Composition into the swapchain image.
    pub present: vk::CommandBuffer,
}

pub struct Commands {
    pub pool: vk::CommandPool,
    pub slots: [SlotBuffers; FRAMES_IN_FLIGHT],
}

impl Commands {
    pub fn new(device: &Device, queue_family: u32) -> GlassResult<Self> {
        let info = vk::CommandPoolCreateInfo::default()
            .queue_family_index(queue_family)
            .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER);
        let pool = unsafe { device.create_command_pool(&info, None) }
            .map_err(GlassError::vk("vkCreateCommandPool"))?;

        let alloc = vk::CommandBufferAllocateInfo::default()
            .command_pool(pool)
            .level(vk::CommandBufferLevel::PRIMARY)
            .command_buffer_count(2 * FRAMES_IN_FLIGHT as u32);
        let list = match unsafe { device.allocate_command_buffers(&alloc) } {
            Ok(l) => l,
            Err(e) => {
                unsafe { device.destroy_command_pool(pool, None) };
                return Err(GlassError::Vulkan { call: "vkAllocateCommandBuffers", result: e });
            }
        };
        let slots = std::array::from_fn(|i| SlotBuffers { offscreen: list[2 * i], present: list[2 * i + 1] });
        Ok(Self { pool, slots })
    }

    pub fn destroy(&mut self, device: &Device) {
        unsafe { device.destroy_command_pool(self.pool, None) };
        self.pool = vk::CommandPool::null();
    }
}
