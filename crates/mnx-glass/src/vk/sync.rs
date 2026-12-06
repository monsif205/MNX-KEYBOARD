// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Per-frame fences and per-image semaphores.

use crate::error::{GlassError, GlassResult};
use crate::vk::FRAMES_IN_FLIGHT;
use ash::{vk, Device};

pub struct FrameSync {
    pub acquired: [vk::Semaphore; FRAMES_IN_FLIGHT],
    pub in_flight: [vk::Fence; FRAMES_IN_FLIGHT],
    /// One per swapchain image: safe to reuse only once that image is re-acquired.
    pub rendered: Vec<vk::Semaphore>,
}

impl FrameSync {
    pub fn new(device: &Device, image_count: usize) -> GlassResult<Self> {
        let mut acquired = [vk::Semaphore::null(); FRAMES_IN_FLIGHT];
        let mut in_flight = [vk::Fence::null(); FRAMES_IN_FLIGHT];
        let fence_info = vk::FenceCreateInfo::default().flags(vk::FenceCreateFlags::SIGNALED);
        for i in 0..FRAMES_IN_FLIGHT {
            acquired[i] = semaphore(device)?;
            in_flight[i] = unsafe { device.create_fence(&fence_info, None) }
                .map_err(GlassError::vk("vkCreateFence"))?;
        }
        let rendered = (0..image_count).map(|_| semaphore(device)).collect::<GlassResult<_>>()?;
        Ok(Self { acquired, in_flight, rendered })
    }

    pub fn resize_rendered(&mut self, device: &Device, image_count: usize) -> GlassResult<()> {
        unsafe {
            for s in self.rendered.drain(..) {
                device.destroy_semaphore(s, None);
            }
        }
        self.rendered = (0..image_count).map(|_| semaphore(device)).collect::<GlassResult<_>>()?;
        Ok(())
    }

    pub fn destroy(&mut self, device: &Device) {
        unsafe {
            for s in self.acquired.iter().chain(self.rendered.iter()) {
                device.destroy_semaphore(*s, None);
            }
            for f in self.in_flight {
                device.destroy_fence(f, None);
            }
        }
        self.rendered.clear();
    }
}

fn semaphore(device: &Device) -> GlassResult<vk::Semaphore> {
    unsafe { device.create_semaphore(&vk::SemaphoreCreateInfo::default(), None) }
        .map_err(GlassError::vk("vkCreateSemaphore"))
}
