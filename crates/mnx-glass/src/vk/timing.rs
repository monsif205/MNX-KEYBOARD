// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! True GPU work time per frame: four timestamps per slot bracket the offscreen
//! and the present command buffers, so time spent waiting for the display is excluded.

use crate::error::{GlassError, GlassResult};
use crate::vk::{GpuCore, FRAMES_IN_FLIGHT};
use ash::{vk, Device};

const PER_SLOT: u32 = 4;

pub struct GpuTimer {
    pool: vk::QueryPool,
    written: [bool; FRAMES_IN_FLIGHT],
    period_ns: f64,
    mask: u64,
    /// Last measured GPU work time in milliseconds.
    pub last_ms: f32,
}

impl GpuTimer {
    pub fn new(core: &GpuCore) -> GlassResult<Option<Self>> {
        if core.timestamp_period <= 0.0 {
            return Ok(None);
        }
        let info = vk::QueryPoolCreateInfo::default()
            .query_type(vk::QueryType::TIMESTAMP)
            .query_count(PER_SLOT * FRAMES_IN_FLIGHT as u32);
        let pool = unsafe { core.device.create_query_pool(&info, None) }.map_err(GlassError::vk("vkCreateQueryPool"))?;
        Ok(Some(Self {
            pool,
            written: [false; FRAMES_IN_FLIGHT],
            period_ns: core.timestamp_period as f64,
            mask: core.timestamp_mask,
            last_ms: 0.0,
        }))
    }

    fn base(slot: usize) -> u32 {
        slot as u32 * PER_SLOT
    }

    fn span(&self, a: u64, b: u64) -> f64 {
        ((b & self.mask).wrapping_sub(a & self.mask) & self.mask) as f64 * self.period_ns
    }

    /// Start of the offscreen buffer: reads this slot's previous frame, resets, stamps.
    pub fn offscreen_begin(&mut self, device: &Device, cmd: vk::CommandBuffer, slot: usize) {
        let first = Self::base(slot);
        if self.written[slot] {
            let mut t = [0u64; PER_SLOT as usize];
            let ok = unsafe { device.get_query_pool_results(self.pool, first, &mut t, vk::QueryResultFlags::TYPE_64) };
            if ok.is_ok() {
                let ns = self.span(t[0], t[1]) + self.span(t[2], t[3]);
                self.last_ms = (ns / 1.0e6) as f32;
            }
        }
        unsafe {
            device.cmd_reset_query_pool(cmd, self.pool, first, PER_SLOT);
            device.cmd_write_timestamp(cmd, vk::PipelineStageFlags::TOP_OF_PIPE, self.pool, first);
        }
    }

    pub fn offscreen_end(&mut self, device: &Device, cmd: vk::CommandBuffer, slot: usize) {
        unsafe { device.cmd_write_timestamp(cmd, vk::PipelineStageFlags::BOTTOM_OF_PIPE, self.pool, Self::base(slot) + 1) };
    }

    pub fn present_begin(&mut self, device: &Device, cmd: vk::CommandBuffer, slot: usize) {
        unsafe { device.cmd_write_timestamp(cmd, vk::PipelineStageFlags::TOP_OF_PIPE, self.pool, Self::base(slot) + 2) };
    }

    pub fn present_end(&mut self, device: &Device, cmd: vk::CommandBuffer, slot: usize) {
        unsafe { device.cmd_write_timestamp(cmd, vk::PipelineStageFlags::BOTTOM_OF_PIPE, self.pool, Self::base(slot) + 3) };
        self.written[slot] = true;
    }

    pub fn destroy(&mut self, device: &Device) {
        unsafe { device.destroy_query_pool(self.pool, None) };
        self.pool = vk::QueryPool::null();
    }
}
