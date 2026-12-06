// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Fullscreen offscreen passes: the scene, then the blur pyramid down and back up.

use crate::glass::{pipelines::Pipelines, targets::Targets, MAX_LEVELS};
use crate::vk::pipeline::set_full_viewport;
use ash::{vk, Device};

pub const SET_SCENE: usize = 0;
pub const fn set_down(level: usize) -> usize {
    level
}
pub const fn set_up(level: usize) -> usize {
    MAX_LEVELS + level
}
pub const SET_COMPOSE: usize = 2 * MAX_LEVELS;
pub const SETS_PER_SLOT: usize = SET_COMPOSE + 1;

pub struct Fullscreen {
    pub pass: vk::RenderPass,
    pub framebuffer: vk::Framebuffer,
    pub extent: vk::Extent2D,
    pub pipeline: vk::Pipeline,
    pub layout: vk::PipelineLayout,
    pub set: vk::DescriptorSet,
}

/// Records one render pass that draws a single fullscreen triangle.
pub fn fullscreen(device: &Device, cmd: vk::CommandBuffer, f: &Fullscreen) {
    fullscreen_then(device, cmd, f, |_, _| {});
}

/// Same, and `after` records more draws inside the pass (the content layer).
pub fn fullscreen_then(device: &Device, cmd: vk::CommandBuffer, f: &Fullscreen, after: impl FnOnce(&Device, vk::CommandBuffer)) {
    let begin = vk::RenderPassBeginInfo::default()
        .render_pass(f.pass)
        .framebuffer(f.framebuffer)
        .render_area(vk::Rect2D { offset: vk::Offset2D::default(), extent: f.extent });
    unsafe {
        device.cmd_begin_render_pass(cmd, &begin, vk::SubpassContents::INLINE);
        device.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, f.pipeline);
        set_full_viewport(device, cmd, f.extent);
        device.cmd_bind_descriptor_sets(cmd, vk::PipelineBindPoint::GRAPHICS, f.layout, 0, &[f.set], &[]);
        device.cmd_draw(cmd, 3, 1, 0, 0);
        after(device, cmd);
        device.cmd_end_render_pass(cmd);
    }
}

/// Downsamples scene -> L1 .. Ln, then upsamples Ln -> .. -> L1. Result lives in L1.
pub fn record_pyramid(device: &Device, cmd: vk::CommandBuffer, p: &Pipelines, t: &Targets, sets: &[vk::DescriptorSet], levels: usize) {
    let n = levels.clamp(1, MAX_LEVELS);
    let pass = |pipeline, level: usize, set| Fullscreen {
        pass: p.offscreen_pass,
        framebuffer: t.level_fbs[level - 1],
        extent: t.levels[level - 1].extent,
        pipeline,
        layout: p.layout,
        set,
    };
    for level in 1..=n {
        fullscreen(device, cmd, &pass(p.down, level, sets[set_down(level)]));
    }
    for level in (1..n).rev() {
        fullscreen(device, cmd, &pass(p.up, level, sets[set_up(level)]));
    }
}
