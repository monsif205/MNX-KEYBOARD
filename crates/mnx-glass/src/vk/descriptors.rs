// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! The single descriptor layout shared by every glass pipeline:
//! 0 frame uniforms, 1 source texture, 2 blurred texture, 3 font atlas, 4 sampler,
//! 5 glyph/thumbnail atlas, 6 photo.

use crate::error::{GlassError, GlassResult};
use ash::{vk, Device};

pub const MAX_SETS: u32 = 64;

pub fn layout(device: &Device) -> GlassResult<vk::DescriptorSetLayout> {
    let all = vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT;
    let entry = |binding: u32, ty: vk::DescriptorType| {
        vk::DescriptorSetLayoutBinding::default()
            .binding(binding)
            .descriptor_type(ty)
            .descriptor_count(1)
            .stage_flags(all)
    };
    let bindings = [
        entry(0, vk::DescriptorType::UNIFORM_BUFFER),
        entry(1, vk::DescriptorType::SAMPLED_IMAGE),
        entry(2, vk::DescriptorType::SAMPLED_IMAGE),
        entry(3, vk::DescriptorType::SAMPLED_IMAGE),
        entry(4, vk::DescriptorType::SAMPLER),
        entry(5, vk::DescriptorType::SAMPLED_IMAGE),
        entry(6, vk::DescriptorType::SAMPLED_IMAGE),
    ];
    let info = vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings);
    unsafe { device.create_descriptor_set_layout(&info, None) }.map_err(GlassError::vk("vkCreateDescriptorSetLayout"))
}

pub fn pool(device: &Device) -> GlassResult<vk::DescriptorPool> {
    let sizes = [
        vk::DescriptorPoolSize { ty: vk::DescriptorType::UNIFORM_BUFFER, descriptor_count: MAX_SETS },
        vk::DescriptorPoolSize { ty: vk::DescriptorType::SAMPLED_IMAGE, descriptor_count: MAX_SETS * 5 },
        vk::DescriptorPoolSize { ty: vk::DescriptorType::SAMPLER, descriptor_count: MAX_SETS },
    ];
    let info = vk::DescriptorPoolCreateInfo::default().max_sets(MAX_SETS).pool_sizes(&sizes);
    unsafe { device.create_descriptor_pool(&info, None) }.map_err(GlassError::vk("vkCreateDescriptorPool"))
}

pub fn allocate(device: &Device, pool: vk::DescriptorPool, layout: vk::DescriptorSetLayout, count: usize) -> GlassResult<Vec<vk::DescriptorSet>> {
    let layouts = vec![layout; count];
    let info = vk::DescriptorSetAllocateInfo::default().descriptor_pool(pool).set_layouts(&layouts);
    unsafe { device.allocate_descriptor_sets(&info) }.map_err(GlassError::vk("vkAllocateDescriptorSets"))
}

pub struct SetContents {
    pub uniforms: vk::Buffer,
    pub uniforms_size: u64,
    pub source: vk::ImageView,
    pub blurred: vk::ImageView,
    pub font: vk::ImageView,
    pub atlas: vk::ImageView,
    pub photo: vk::ImageView,
    pub sampler: vk::Sampler,
}

pub fn write(device: &Device, set: vk::DescriptorSet, c: &SetContents) {
    let buf = [vk::DescriptorBufferInfo { buffer: c.uniforms, offset: 0, range: c.uniforms_size }];
    let img = |view| [vk::DescriptorImageInfo {
        sampler: vk::Sampler::null(),
        image_view: view,
        image_layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
    }];
    let src = img(c.source);
    let blur = img(c.blurred);
    let font = img(c.font);
    let atlas = img(c.atlas);
    let photo = img(c.photo);
    let smp = [vk::DescriptorImageInfo { sampler: c.sampler, image_view: vk::ImageView::null(), image_layout: vk::ImageLayout::UNDEFINED }];

    let w = |binding: u32, ty: vk::DescriptorType| {
        vk::WriteDescriptorSet::default().dst_set(set).dst_binding(binding).descriptor_type(ty)
    };
    let writes = [
        w(0, vk::DescriptorType::UNIFORM_BUFFER).buffer_info(&buf),
        w(1, vk::DescriptorType::SAMPLED_IMAGE).image_info(&src),
        w(2, vk::DescriptorType::SAMPLED_IMAGE).image_info(&blur),
        w(3, vk::DescriptorType::SAMPLED_IMAGE).image_info(&font),
        w(4, vk::DescriptorType::SAMPLER).image_info(&smp),
        w(5, vk::DescriptorType::SAMPLED_IMAGE).image_info(&atlas),
        w(6, vk::DescriptorType::SAMPLED_IMAGE).image_info(&photo),
    ];
    unsafe { device.update_descriptor_sets(&writes, &[]) };
}
