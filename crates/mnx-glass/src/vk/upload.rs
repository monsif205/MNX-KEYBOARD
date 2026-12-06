// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! One-time upload of pixel data into a sampled texture, left SHADER_READ_ONLY.

use crate::error::{GlassError, GlassResult};
use crate::vk::{buffer::MappedBuffer, image::Texture, swapchain::color_range, GpuCore};
use ash::vk;

pub fn r8_texture(core: &GpuCore, width: u32, height: u32, pixels: &[u8]) -> GlassResult<Texture> {
    texture(core, width, height, vk::Format::R8_UNORM, pixels)
}

/// Transparent sRGB RGBA8 texture that later frames update region by region.
pub fn cleared_rgba(core: &GpuCore, width: u32, height: u32) -> GlassResult<Texture> {
    texture(core, width, height, vk::Format::R8G8B8A8_SRGB, &vec![0u8; (width * height * 4) as usize])
}

fn texture(core: &GpuCore, width: u32, height: u32, format: vk::Format, pixels: &[u8]) -> GlassResult<Texture> {
    let device = &core.device;
    let mut tex = Texture::new(core, width, height, format, vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST)?;
    let mut staging = MappedBuffer::new(core, pixels.len() as u64, vk::BufferUsageFlags::TRANSFER_SRC)?;
    staging.write(pixels);

    let pool_info = vk::CommandPoolCreateInfo::default()
        .queue_family_index(core.queue_family)
        .flags(vk::CommandPoolCreateFlags::TRANSIENT);
    let pool = unsafe { device.create_command_pool(&pool_info, None) }.map_err(GlassError::vk("vkCreateCommandPool"))?;

    let result = (|| -> GlassResult<()> {
        let alloc = vk::CommandBufferAllocateInfo::default()
            .command_pool(pool)
            .level(vk::CommandBufferLevel::PRIMARY)
            .command_buffer_count(1);
        let cmd = unsafe { device.allocate_command_buffers(&alloc) }.map_err(GlassError::vk("vkAllocateCommandBuffers"))?[0];
        let begin = vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);
        unsafe {
            device.begin_command_buffer(cmd, &begin).map_err(GlassError::vk("vkBeginCommandBuffer"))?;
            let to_dst = vk::ImageMemoryBarrier::default()
                .old_layout(vk::ImageLayout::UNDEFINED)
                .new_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
                .src_access_mask(vk::AccessFlags::empty())
                .dst_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .image(tex.image)
                .subresource_range(color_range());
            device.cmd_pipeline_barrier(cmd, vk::PipelineStageFlags::TOP_OF_PIPE, vk::PipelineStageFlags::TRANSFER,
                vk::DependencyFlags::empty(), &[], &[], &[to_dst]);
            let region = vk::BufferImageCopy::default()
                .image_subresource(vk::ImageSubresourceLayers {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    mip_level: 0,
                    base_array_layer: 0,
                    layer_count: 1,
                })
                .image_extent(vk::Extent3D { width, height, depth: 1 });
            device.cmd_copy_buffer_to_image(cmd, staging.buffer, tex.image, vk::ImageLayout::TRANSFER_DST_OPTIMAL, &[region]);
            let to_read = to_dst
                .old_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
                .new_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
                .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                .dst_access_mask(vk::AccessFlags::SHADER_READ);
            device.cmd_pipeline_barrier(cmd, vk::PipelineStageFlags::TRANSFER, vk::PipelineStageFlags::FRAGMENT_SHADER,
                vk::DependencyFlags::empty(), &[], &[], &[to_read]);
            device.end_command_buffer(cmd).map_err(GlassError::vk("vkEndCommandBuffer"))?;
            let cmds = [cmd];
            let submit = vk::SubmitInfo::default().command_buffers(&cmds);
            device.queue_submit(core.queue, &[submit], vk::Fence::null()).map_err(GlassError::vk("vkQueueSubmit"))?;
            device.queue_wait_idle(core.queue).map_err(GlassError::vk("vkQueueWaitIdle"))?;
        }
        Ok(())
    })();

    unsafe { device.destroy_command_pool(pool, None) };
    staging.destroy(device);
    match result {
        Ok(()) => Ok(tex),
        Err(e) => {
            tex.destroy(device);
            Err(e)
        }
    }
}
