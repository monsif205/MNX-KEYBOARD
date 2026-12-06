// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Render passes, shared layouts and the five glass pipelines.

use crate::error::GlassResult;
use crate::glass::targets::OFFSCREEN_FORMAT;
use crate::ui::prim::{INSTANCE_STRIDE, INSTANCE_VEC4S};
use crate::vk::pipeline::{self, PipelineDesc};
use crate::vk::renderpass::{self, PassTarget};
use crate::vk::shader::{self, spirv};
use crate::vk::{cache, descriptors};
use ash::{vk, Device};

pub struct Pipelines {
    pub offscreen_pass: vk::RenderPass,
    pub present_pass: vk::RenderPass,
    pub present_format: vk::Format,
    pub set_layout: vk::DescriptorSetLayout,
    pub layout: vk::PipelineLayout,
    pub scene: vk::Pipeline,
    pub down: vk::Pipeline,
    pub up: vk::Pipeline,
    pub blit: vk::Pipeline,
    pub ui: vk::Pipeline,
    /// UI shader into the offscreen scene: content that glass refracts.
    pub content: vk::Pipeline,
}

impl Pipelines {
    pub fn new(device: &Device, present_format: vk::Format) -> GlassResult<Self> {
        let mut p = Self { present_format, ..Self::null_like() };
        match p.build(device) {
            Ok(()) => Ok(p),
            Err(e) => {
                p.destroy(device);
                Err(e)
            }
        }
    }

    fn build(&mut self, device: &Device) -> GlassResult<()> {
        self.offscreen_pass = renderpass::color_pass(device, OFFSCREEN_FORMAT, PassTarget::Sampled)?;
        self.present_pass = renderpass::color_pass(device, self.present_format, PassTarget::Present)?;
        self.set_layout = descriptors::layout(device)?;
        let layouts = [self.set_layout];
        let info = vk::PipelineLayoutCreateInfo::default().set_layouts(&layouts);
        self.layout = unsafe { device.create_pipeline_layout(&info, None) }
            .map_err(crate::GlassError::vk("vkCreatePipelineLayout"))?;

        let specs: [(&'static str, &[u8], bool, bool); 6] = [
            ("scene", spirv::SCENE, false, false),
            ("down", spirv::DOWN, false, false),
            ("up", spirv::UP, false, false),
            ("blit", spirv::BLIT, true, false),
            ("ui", spirv::UI, true, true),
            ("content", spirv::UI, false, true),
        ];
        let pcache = cache::load(device);
        for (slot, (name, code, to_present, instanced)) in specs.iter().enumerate() {
            let module = shader::module(device, name, code)?;
            let result = pipeline::build(device, &PipelineDesc {
                module,
                pass: if *to_present { self.present_pass } else { self.offscreen_pass },
                layout: self.layout,
                instance_vec4s: if *instanced { INSTANCE_VEC4S } else { 0 },
                instance_stride: INSTANCE_STRIDE,
                blend: *instanced,
                cache: pcache,
                label: name,
            });
            unsafe { device.destroy_shader_module(module, None) };
            let pipe = match result {
                Ok(p) => p,
                Err(e) => {
                    cache::save_and_destroy(device, pcache);
                    return Err(e);
                }
            };
            match slot {
                0 => self.scene = pipe,
                1 => self.down = pipe,
                2 => self.up = pipe,
                3 => self.blit = pipe,
                4 => self.ui = pipe,
                _ => self.content = pipe,
            }
        }
        cache::save_and_destroy(device, pcache);
        Ok(())
    }

    pub fn destroy(&mut self, device: &Device) {
        unsafe {
            for p in [self.scene, self.down, self.up, self.blit, self.ui, self.content] {
                if p != vk::Pipeline::null() {
                    device.destroy_pipeline(p, None);
                }
            }
            if self.layout != vk::PipelineLayout::null() {
                device.destroy_pipeline_layout(self.layout, None);
            }
            if self.set_layout != vk::DescriptorSetLayout::null() {
                device.destroy_descriptor_set_layout(self.set_layout, None);
            }
            for rp in [self.offscreen_pass, self.present_pass] {
                if rp != vk::RenderPass::null() {
                    device.destroy_render_pass(rp, None);
                }
            }
        }
        *self = Self {
            present_format: self.present_format,
            ..Self::null_like()
        };
    }

    pub(crate) fn null_like() -> Self {
        Self {
            offscreen_pass: vk::RenderPass::null(),
            present_pass: vk::RenderPass::null(),
            present_format: vk::Format::UNDEFINED,
            set_layout: vk::DescriptorSetLayout::null(),
            layout: vk::PipelineLayout::null(),
            scene: vk::Pipeline::null(),
            down: vk::Pipeline::null(),
            up: vk::Pipeline::null(),
            blit: vk::Pipeline::null(),
            ui: vk::Pipeline::null(),
            content: vk::Pipeline::null(),
        }
    }
}
