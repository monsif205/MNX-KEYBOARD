// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! One frame in two submissions:
//! 1. offscreen work (scene, blur) is recorded and submitted without waiting
//!    for the display, so the GPU starts while the CPU acquires the image;
//! 2. composition waits for the acquired image, then presents.

use crate::error::{GlassError, GlassResult};
use crate::vk::{Gpu, GpuCore, Swapchain, FRAMES_IN_FLIGHT};
use ash::{vk, Device};

pub struct OffscreenCtx {
    pub cmd: vk::CommandBuffer,
    /// Frame-in-flight slot; its previous GPU use is complete.
    pub slot: usize,
}

pub struct PresentCtx {
    pub cmd: vk::CommandBuffer,
    pub slot: usize,
    pub image_index: u32,
}

pub trait FrameRecorder {
    /// Called after the swapchain was created or rebuilt.
    fn swapchain_changed(&mut self, core: &GpuCore, sc: &Swapchain) -> GlassResult<()>;
    fn record_offscreen(&mut self, core: &GpuCore, sc: &Swapchain, ctx: &OffscreenCtx) -> GlassResult<()>;
    fn record_present(&mut self, core: &GpuCore, sc: &Swapchain, ctx: &PresentCtx) -> GlassResult<()>;
}

fn begin(device: &Device, cmd: vk::CommandBuffer) -> GlassResult<()> {
    unsafe {
        device
            .reset_command_buffer(cmd, vk::CommandBufferResetFlags::empty())
            .map_err(GlassError::vk("vkResetCommandBuffer"))?;
        let info = vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);
        device.begin_command_buffer(cmd, &info).map_err(GlassError::vk("vkBeginCommandBuffer"))
    }
}

fn end(device: &Device, cmd: vk::CommandBuffer) -> GlassResult<()> {
    unsafe { device.end_command_buffer(cmd) }.map_err(GlassError::vk("vkEndCommandBuffer"))
}

impl Gpu {
    pub fn render(&mut self, recorder: &mut dyn FrameRecorder, window_size: (u32, u32)) -> GlassResult<()> {
        if self.seen_size != (0, 0) && self.seen_size != window_size {
            self.needs_rebuild = true;
        }
        self.seen_size = window_size;
        if self.needs_rebuild {
            self.rebuild_swapchain(window_size)?;
            return recorder.swapchain_changed(&self.core, &self.swapchain);
        }
        let device = &self.core.device;
        let f = self.frame;
        let fence = self.sync.in_flight[f];
        let bufs = self.commands.slots[f];
        unsafe { device.wait_for_fences(&[fence], true, u64::MAX) }
            .map_err(GlassError::vk("vkWaitForFences"))?;

        begin(device, bufs.offscreen)?;
        recorder.record_offscreen(&self.core, &self.swapchain, &OffscreenCtx { cmd: bufs.offscreen, slot: f })?;
        end(device, bufs.offscreen)?;
        let first = [bufs.offscreen];
        let submit = vk::SubmitInfo::default().command_buffers(&first);
        unsafe { device.queue_submit(self.core.queue, &[submit], vk::Fence::null()) }
            .map_err(GlassError::vk("vkQueueSubmit"))?;

        let acquired = unsafe {
            self.swap_fn.acquire_next_image(self.swapchain.handle, u64::MAX, self.sync.acquired[f], vk::Fence::null())
        };
        let (index, suboptimal) = match acquired {
            Ok(v) => v,
            Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => {
                // rebuild waits for the device to idle, so the offscreen buffer is free again
                self.rebuild_swapchain(window_size)?;
                return recorder.swapchain_changed(&self.core, &self.swapchain);
            }
            Err(e) => return Err(GlassError::Vulkan { call: "vkAcquireNextImageKHR", result: e }),
        };

        begin(device, bufs.present)?;
        recorder.record_present(&self.core, &self.swapchain, &PresentCtx { cmd: bufs.present, slot: f, image_index: index })?;
        end(device, bufs.present)?;

        unsafe { device.reset_fences(&[fence]) }.map_err(GlassError::vk("vkResetFences"))?;
        let wait = [self.sync.acquired[f]];
        // ALL_COMMANDS: nothing in this buffer, including its start timestamp, runs before the image is ours
        let stages = [vk::PipelineStageFlags::ALL_COMMANDS];
        let signal = [self.sync.rendered[index as usize]];
        let second = [bufs.present];
        let submit = vk::SubmitInfo::default()
            .wait_semaphores(&wait)
            .wait_dst_stage_mask(&stages)
            .command_buffers(&second)
            .signal_semaphores(&signal);
        unsafe { device.queue_submit(self.core.queue, &[submit], fence) }
            .map_err(GlassError::vk("vkQueueSubmit"))?;

        let swapchains = [self.swapchain.handle];
        let indices = [index];
        let present = vk::PresentInfoKHR::default()
            .wait_semaphores(&signal)
            .swapchains(&swapchains)
            .image_indices(&indices);
        let result = unsafe { self.swap_fn.queue_present(self.core.queue, &present) };
        self.frame = (f + 1) % FRAMES_IN_FLIGHT;

        match result {
            Ok(false) if !suboptimal => Ok(()),
            Ok(_) | Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => {
                self.needs_rebuild = true;
                Ok(())
            }
            Err(e) => Err(GlassError::Vulkan { call: "vkQueuePresentKHR", result: e }),
        }
    }
}
