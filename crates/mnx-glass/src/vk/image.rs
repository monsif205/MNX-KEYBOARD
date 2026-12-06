// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Texture: device-local 2D image with its view and memory.

use crate::error::{GlassError, GlassResult};
use crate::vk::{memory, swapchain::color_range, GpuCore};
use ash::{vk, Device};

pub struct Texture {
    pub image: vk::Image,
    pub view: vk::ImageView,
    pub memory: vk::DeviceMemory,
    pub extent: vk::Extent2D,
    pub format: vk::Format,
}

impl Texture {
    pub fn new(core: &GpuCore, width: u32, height: u32, format: vk::Format, usage: vk::ImageUsageFlags) -> GlassResult<Self> {
        let device = &core.device;
        let extent = vk::Extent2D { width: width.max(1), height: height.max(1) };
        let info = vk::ImageCreateInfo::default()
            .image_type(vk::ImageType::TYPE_2D)
            .format(format)
            .extent(vk::Extent3D { width: extent.width, height: extent.height, depth: 1 })
            .mip_levels(1)
            .array_layers(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(usage)
            .sharing_mode(vk::SharingMode::EXCLUSIVE)
            .initial_layout(vk::ImageLayout::UNDEFINED);
        let image = unsafe { device.create_image(&info, None) }.map_err(GlassError::vk("vkCreateImage"))?;
        let reqs = unsafe { device.get_image_memory_requirements(image) };
        let memory = memory::allocate(core, reqs, vk::MemoryPropertyFlags::DEVICE_LOCAL)?;
        unsafe { device.bind_image_memory(image, memory, 0) }.map_err(GlassError::vk("vkBindImageMemory"))?;

        let view_info = vk::ImageViewCreateInfo::default()
            .image(image)
            .view_type(vk::ImageViewType::TYPE_2D)
            .format(format)
            .subresource_range(color_range());
        let view = unsafe { device.create_image_view(&view_info, None) }.map_err(GlassError::vk("vkCreateImageView"))?;
        Ok(Self { image, view, memory, extent, format })
    }

    pub fn destroy(&mut self, device: &Device) {
        unsafe {
            device.destroy_image_view(self.view, None);
            device.destroy_image(self.image, None);
            device.free_memory(self.memory, None);
        }
        self.view = vk::ImageView::null();
        self.image = vk::Image::null();
        self.memory = vk::DeviceMemory::null();
    }
}
