// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! GPU side of the atlas and the photo slot: owns the two textures and a
//! staging buffer per frame slot, and records queued uploads into a frame.

use crate::error::GlassResult;
use crate::glass::atlas::Upload;
use crate::glass::GlassConfig;
use crate::vk::{buffer::MappedBuffer, image::Texture, swapchain::color_range, upload, GpuCore, FRAMES_IN_FLIGHT};
use ash::{vk, Device};

/// Smallest staging buffer: a frame of glyphs is a few tens of KB.
const MIN_STAGING: u64 = 64 << 10;

pub struct GpuAtlas {
    pub atlas: Texture,
    pub photo: Texture,
    staging: Vec<Option<MappedBuffer>>,
}

struct Copy {
    image: vk::Image,
    region: vk::BufferImageCopy,
}

impl GpuAtlas {
    pub fn new(core: &GpuCore, cfg: &GlassConfig) -> GlassResult<Self> {
        let atlas = upload::cleared_rgba(core, cfg.atlas_size, cfg.atlas_size)?;
        let photo_side = if cfg.photo { crate::glass::photo::PHOTO_MAX } else { 1 };
        let photo = match upload::cleared_rgba(core, photo_side, photo_side) {
            Ok(t) => t,
            Err(e) => {
                let mut a = atlas;
                a.destroy(&core.device);
                return Err(e);
            }
        };
        Ok(Self { atlas, photo, staging: (0..FRAMES_IN_FLIGHT).map(|_| None).collect() })
    }

    /// Records copies for everything queued. `slot`'s previous GPU use is complete.
    pub fn record(&mut self, core: &GpuCore, cmd: vk::CommandBuffer, slot: usize, glyphs: &mut Vec<Upload>, photo: Option<(u32, u32, Vec<u8>)>) -> GlassResult<()> {
        if glyphs.is_empty() && photo.is_none() {
            return Ok(());
        }
        let total: usize = glyphs.iter().map(|u| u.rgba.len()).sum::<usize>() + photo.as_ref().map_or(0, |p| p.2.len());
        let need = (total as u64).max(MIN_STAGING);
        if self.staging[slot].as_ref().is_none_or(|b| b.size < need) {
            if let Some(mut old) = self.staging[slot].take() {
                old.destroy(&core.device);
            }
            self.staging[slot] = Some(MappedBuffer::new(core, need.next_power_of_two(), vk::BufferUsageFlags::TRANSFER_SRC)?);
        }
        let Some(buf) = self.staging[slot].as_mut() else { return Ok(()) };

        let mut copies = Vec::with_capacity(glyphs.len() + 1);
        let mut offset = 0usize;
        let mut put = |image: vk::Image, x: u32, y: u32, w: u32, h: u32, bytes: &[u8], buf: &mut MappedBuffer| {
            buf.write_at(offset, bytes);
            copies.push(Copy {
                image,
                region: vk::BufferImageCopy::default()
                    .buffer_offset(offset as u64)
                    .image_subresource(vk::ImageSubresourceLayers { aspect_mask: vk::ImageAspectFlags::COLOR, mip_level: 0, base_array_layer: 0, layer_count: 1 })
                    .image_offset(vk::Offset3D { x: x as i32, y: y as i32, z: 0 })
                    .image_extent(vk::Extent3D { width: w, height: h, depth: 1 }),
            });
            offset += bytes.len().next_multiple_of(16);
        };
        for u in glyphs.drain(..) {
            put(self.atlas.image, u.x, u.y, u.w, u.h, &u.rgba, buf);
        }
        if let Some((w, h, px)) = photo {
            put(self.photo.image, 0, 0, w, h, &px, buf);
        }
        record_copies(&core.device, cmd, buf.buffer, &copies, [self.atlas.image, self.photo.image]);
        Ok(())
    }

    pub fn destroy(&mut self, device: &Device) {
        for mut b in self.staging.drain(..).flatten() {
            b.destroy(device);
        }
        self.atlas.destroy(device);
        self.photo.destroy(device);
    }
}

fn record_copies(device: &Device, cmd: vk::CommandBuffer, src: vk::Buffer, copies: &[Copy], images: [vk::Image; 2]) {
    let barrier = |image, old, new, src_a, dst_a| {
        vk::ImageMemoryBarrier::default()
            .old_layout(old)
            .new_layout(new)
            .src_access_mask(src_a)
            .dst_access_mask(dst_a)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .image(image)
            .subresource_range(color_range())
    };
    let to_dst: Vec<_> = images
        .iter()
        .map(|&i| barrier(i, vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL, vk::ImageLayout::TRANSFER_DST_OPTIMAL, vk::AccessFlags::SHADER_READ, vk::AccessFlags::TRANSFER_WRITE))
        .collect();
    let to_read: Vec<_> = images
        .iter()
        .map(|&i| barrier(i, vk::ImageLayout::TRANSFER_DST_OPTIMAL, vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL, vk::AccessFlags::TRANSFER_WRITE, vk::AccessFlags::SHADER_READ))
        .collect();
    unsafe {
        device.cmd_pipeline_barrier(cmd, vk::PipelineStageFlags::FRAGMENT_SHADER, vk::PipelineStageFlags::TRANSFER, vk::DependencyFlags::empty(), &[], &[], &to_dst);
        for c in copies {
            device.cmd_copy_buffer_to_image(cmd, src, c.image, vk::ImageLayout::TRANSFER_DST_OPTIMAL, &[c.region]);
        }
        device.cmd_pipeline_barrier(cmd, vk::PipelineStageFlags::TRANSFER, vk::PipelineStageFlags::FRAGMENT_SHADER, vk::DependencyFlags::empty(), &[], &[], &to_read);
    }
}
