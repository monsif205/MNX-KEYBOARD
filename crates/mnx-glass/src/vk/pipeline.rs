// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Graphics pipeline construction with dynamic viewport and scissor.

use crate::error::{GlassError, GlassResult};
use ash::{vk, Device};
use std::ffi::CStr;

pub struct PipelineDesc<'a> {
    pub module: vk::ShaderModule,
    pub pass: vk::RenderPass,
    pub layout: vk::PipelineLayout,
    /// Per-instance vertex attributes: count of vec4 locations, stride in bytes.
    pub instance_vec4s: u32,
    pub instance_stride: u32,
    /// Premultiplied alpha blending.
    pub blend: bool,
    pub cache: vk::PipelineCache,
    pub label: &'a str,
}

const VS: &CStr = c"vs_main";
const FS: &CStr = c"fs_main";

pub fn build(device: &Device, d: &PipelineDesc) -> GlassResult<vk::Pipeline> {
    let stages = [
        vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::VERTEX).module(d.module).name(VS),
        vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::FRAGMENT).module(d.module).name(FS),
    ];

    let bindings = [vk::VertexInputBindingDescription {
        binding: 0,
        stride: d.instance_stride,
        input_rate: vk::VertexInputRate::INSTANCE,
    }];
    let attrs: Vec<vk::VertexInputAttributeDescription> = (0..d.instance_vec4s)
        .map(|i| vk::VertexInputAttributeDescription {
            location: i,
            binding: 0,
            format: vk::Format::R32G32B32A32_SFLOAT,
            offset: i * 16,
        })
        .collect();
    let vertex_input = if d.instance_vec4s > 0 {
        vk::PipelineVertexInputStateCreateInfo::default()
            .vertex_binding_descriptions(&bindings)
            .vertex_attribute_descriptions(&attrs)
    } else {
        vk::PipelineVertexInputStateCreateInfo::default()
    };

    let assembly = vk::PipelineInputAssemblyStateCreateInfo::default().topology(vk::PrimitiveTopology::TRIANGLE_LIST);
    let viewport = vk::PipelineViewportStateCreateInfo::default().viewport_count(1).scissor_count(1);
    let raster = vk::PipelineRasterizationStateCreateInfo::default()
        .polygon_mode(vk::PolygonMode::FILL)
        .cull_mode(vk::CullModeFlags::NONE)
        .front_face(vk::FrontFace::COUNTER_CLOCKWISE)
        .line_width(1.0);
    let multisample = vk::PipelineMultisampleStateCreateInfo::default().rasterization_samples(vk::SampleCountFlags::TYPE_1);

    let blend_attachment = [if d.blend {
        vk::PipelineColorBlendAttachmentState::default()
            .blend_enable(true)
            .src_color_blend_factor(vk::BlendFactor::ONE)
            .dst_color_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
            .color_blend_op(vk::BlendOp::ADD)
            .src_alpha_blend_factor(vk::BlendFactor::ONE)
            .dst_alpha_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
            .alpha_blend_op(vk::BlendOp::ADD)
            .color_write_mask(vk::ColorComponentFlags::RGBA)
    } else {
        vk::PipelineColorBlendAttachmentState::default().color_write_mask(vk::ColorComponentFlags::RGBA)
    }];
    let blend = vk::PipelineColorBlendStateCreateInfo::default().attachments(&blend_attachment);
    let dynamic_states = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
    let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&dynamic_states);

    let info = vk::GraphicsPipelineCreateInfo::default()
        .stages(&stages)
        .vertex_input_state(&vertex_input)
        .input_assembly_state(&assembly)
        .viewport_state(&viewport)
        .rasterization_state(&raster)
        .multisample_state(&multisample)
        .color_blend_state(&blend)
        .dynamic_state(&dynamic)
        .layout(d.layout)
        .render_pass(d.pass)
        .subpass(0);

    let result = unsafe { device.create_graphics_pipelines(d.cache, &[info], None) };
    match result {
        Ok(p) => Ok(p[0]),
        Err((_, e)) => {
            log::error!("pipeline {} failed: {e:?}", d.label);
            Err(GlassError::Vulkan { call: "vkCreateGraphicsPipelines", result: e })
        }
    }
}

/// Viewport + scissor covering `extent`.
pub fn set_full_viewport(device: &Device, cmd: vk::CommandBuffer, extent: vk::Extent2D) {
    let viewport = vk::Viewport {
        x: 0.0,
        y: 0.0,
        width: extent.width as f32,
        height: extent.height as f32,
        min_depth: 0.0,
        max_depth: 1.0,
    };
    let scissor = vk::Rect2D { offset: vk::Offset2D::default(), extent };
    unsafe {
        device.cmd_set_viewport(cmd, 0, &[viewport]);
        device.cmd_set_scissor(cmd, 0, &[scissor]);
    }
}
