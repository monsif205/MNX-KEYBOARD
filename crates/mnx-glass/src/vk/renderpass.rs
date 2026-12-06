// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Single-subpass color render passes for offscreen targets and the swapchain.
//! Every pass fully overwrites its target, so load is DONT_CARE (no tile load).

use crate::error::{GlassError, GlassResult};
use ash::{vk, Device};

pub enum PassTarget {
    /// Rendered, then sampled by a later pass.
    Sampled,
    /// Swapchain image, presented afterwards.
    Present,
}

pub fn color_pass(device: &Device, format: vk::Format, target: PassTarget) -> GlassResult<vk::RenderPass> {
    let final_layout = match target {
        PassTarget::Sampled => vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
        PassTarget::Present => vk::ImageLayout::PRESENT_SRC_KHR,
    };
    let attachments = [vk::AttachmentDescription::default()
        .format(format)
        .samples(vk::SampleCountFlags::TYPE_1)
        .load_op(vk::AttachmentLoadOp::DONT_CARE)
        .store_op(vk::AttachmentStoreOp::STORE)
        .stencil_load_op(vk::AttachmentLoadOp::DONT_CARE)
        .stencil_store_op(vk::AttachmentStoreOp::DONT_CARE)
        .initial_layout(vk::ImageLayout::UNDEFINED)
        .final_layout(final_layout)];
    let color_ref = [vk::AttachmentReference { attachment: 0, layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL }];
    let subpasses = [vk::SubpassDescription::default()
        .pipeline_bind_point(vk::PipelineBindPoint::GRAPHICS)
        .color_attachments(&color_ref)];

    let incoming = vk::SubpassDependency::default()
        .src_subpass(vk::SUBPASS_EXTERNAL)
        .dst_subpass(0)
        .src_stage_mask(vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT | vk::PipelineStageFlags::FRAGMENT_SHADER)
        .src_access_mask(vk::AccessFlags::COLOR_ATTACHMENT_WRITE)
        .dst_stage_mask(vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT)
        .dst_access_mask(vk::AccessFlags::COLOR_ATTACHMENT_WRITE);
    let outgoing = match target {
        PassTarget::Sampled => vk::SubpassDependency::default()
            .src_subpass(0)
            .dst_subpass(vk::SUBPASS_EXTERNAL)
            .src_stage_mask(vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT)
            .src_access_mask(vk::AccessFlags::COLOR_ATTACHMENT_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags::FRAGMENT_SHADER)
            .dst_access_mask(vk::AccessFlags::SHADER_READ),
        PassTarget::Present => vk::SubpassDependency::default()
            .src_subpass(0)
            .dst_subpass(vk::SUBPASS_EXTERNAL)
            .src_stage_mask(vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT)
            .src_access_mask(vk::AccessFlags::COLOR_ATTACHMENT_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags::BOTTOM_OF_PIPE)
            .dst_access_mask(vk::AccessFlags::empty()),
    };
    let deps = [incoming, outgoing];

    let info = vk::RenderPassCreateInfo::default()
        .attachments(&attachments)
        .subpasses(&subpasses)
        .dependencies(&deps);
    unsafe { device.create_render_pass(&info, None) }.map_err(GlassError::vk("vkCreateRenderPass"))
}

pub fn framebuffer(device: &Device, pass: vk::RenderPass, view: vk::ImageView, extent: vk::Extent2D) -> GlassResult<vk::Framebuffer> {
    let views = [view];
    let info = vk::FramebufferCreateInfo::default()
        .render_pass(pass)
        .attachments(&views)
        .width(extent.width)
        .height(extent.height)
        .layers(1);
    unsafe { device.create_framebuffer(&info, None) }.map_err(GlassError::vk("vkCreateFramebuffer"))
}
