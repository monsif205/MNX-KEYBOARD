// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Final pass into the swapchain image: sharp backdrop, then every UI instance.

use crate::glass::{pipelines::Pipelines, targets::Targets};
use crate::ui::DrawList;
use crate::vk::pipeline::set_full_viewport;
use ash::{vk, Device};

pub struct Compose<'a> {
    pub image_index: u32,
    pub set: vk::DescriptorSet,
    pub instances: vk::Buffer,
    pub draws: &'a [Draw],
}

/// One instanced draw under a scissor rect.
#[derive(Clone, Copy)]
pub struct Draw {
    pub first: u32,
    pub count: u32,
    pub scissor: vk::Rect2D,
}

/// Issues each draw under its scissor (pipeline and buffers already bound).
pub fn draw_all(device: &Device, cmd: vk::CommandBuffer, draws: &[Draw]) {
    for d in draws {
        unsafe {
            device.cmd_set_scissor(cmd, 0, &[d.scissor]);
            device.cmd_draw(cmd, 6, d.count, 0, d.first);
        }
    }
}

/// Turns the list's clip batches into draws over the `count` instances uploaded.
/// `base` is where the list's first instance sits in the instance buffer.
/// Clip rects are in screen pixels; `scale` (1 for the screen, 1/2^shift for a
/// lower resolution backdrop) maps them onto a target of size `extent`.
pub fn batches(list: &DrawList, base: u32, count: u32, extent: vk::Extent2D, scale: f32, out: &mut Vec<Draw>) {
    out.clear();
    let full = vk::Rect2D { offset: vk::Offset2D::default(), extent };
    let to_rect = |c: Option<[f32; 4]>| match c {
        None => full,
        Some([x0, y0, x1, y1]) => {
            let (x0, y0, x1, y1) = (x0 * scale, y0 * scale, x1 * scale, y1 * scale);
            let x0 = x0.clamp(0.0, extent.width as f32) as i32;
            let y0 = y0.clamp(0.0, extent.height as f32) as i32;
            let x1 = (x1.clamp(0.0, extent.width as f32).ceil() as i32).max(x0);
            let y1 = (y1.clamp(0.0, extent.height as f32).ceil() as i32).max(y0);
            vk::Rect2D { offset: vk::Offset2D { x: x0, y: y0 }, extent: vk::Extent2D { width: (x1 - x0) as u32, height: (y1 - y0) as u32 } }
        }
    };
    let mut start = 0u32;
    let mut clip = full;
    for b in &list.batches {
        let s = b.start.min(count);
        if s > start {
            out.push(Draw { first: base + start, count: s - start, scissor: clip });
        }
        start = s;
        clip = to_rect(b.clip);
    }
    if count > start {
        out.push(Draw { first: base + start, count: count - start, scissor: clip });
    }
    out.retain(|d| d.scissor.extent.width > 0 && d.scissor.extent.height > 0);
}

pub fn record(device: &Device, cmd: vk::CommandBuffer, p: &Pipelines, t: &Targets, c: &Compose<'_>) {
    let Compose { image_index, set, instances, draws } = *c;
    let begin = vk::RenderPassBeginInfo::default()
        .render_pass(p.present_pass)
        .framebuffer(t.swap_fbs[image_index as usize])
        .render_area(vk::Rect2D { offset: vk::Offset2D::default(), extent: t.swap_extent });
    unsafe {
        device.cmd_begin_render_pass(cmd, &begin, vk::SubpassContents::INLINE);
        set_full_viewport(device, cmd, t.swap_extent);
        device.cmd_bind_descriptor_sets(cmd, vk::PipelineBindPoint::GRAPHICS, p.layout, 0, &[set], &[]);

        device.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, p.blit);
        device.cmd_draw(cmd, 3, 1, 0, 0);

        if !draws.is_empty() {
            device.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, p.ui);
            device.cmd_bind_vertex_buffers(cmd, 0, &[instances], &[0]);
            draw_all(device, cmd, draws);
        }
        device.cmd_end_render_pass(cmd);
    }
}
