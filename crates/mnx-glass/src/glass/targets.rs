// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Offscreen targets (scene + blur pyramid) and all framebuffers; rebuilt on resize.

use crate::error::GlassResult;
use crate::glass::MAX_LEVELS;
use crate::vk::{image::Texture, renderpass, GpuCore, Swapchain};
use ash::{vk, Device};

/// 32-bit linear format, mandatory for color attachment + filtered sampling.
pub const OFFSCREEN_FORMAT: vk::Format = vk::Format::A2B10G10R10_UNORM_PACK32;

pub struct Targets {
    pub scene: Texture,
    pub scene_fb: vk::Framebuffer,
    pub levels: Vec<Texture>,
    pub level_fbs: Vec<vk::Framebuffer>,
    pub swap_fbs: Vec<vk::Framebuffer>,
    pub swap_extent: vk::Extent2D,
}

impl Targets {
    /// `shift` lowers the backdrop (scene + blur pyramid) resolution by 2^shift;
    /// the swapchain framebuffers always stay full size.
    pub fn new(core: &GpuCore, sc: &Swapchain, offscreen: vk::RenderPass, present: vk::RenderPass, shift: u32) -> GlassResult<Self> {
        let device = &core.device;
        let usage = vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::SAMPLED;
        let (w, h) = ((sc.extent.width >> shift).max(1), (sc.extent.height >> shift).max(1));

        let mut t = Self {
            scene: Texture::new(core, w, h, OFFSCREEN_FORMAT, usage)?,
            scene_fb: vk::Framebuffer::null(),
            levels: Vec::with_capacity(MAX_LEVELS),
            level_fbs: Vec::with_capacity(MAX_LEVELS),
            swap_fbs: Vec::with_capacity(sc.views.len()),
            swap_extent: sc.extent,
        };
        let built = (|| -> GlassResult<()> {
            t.scene_fb = renderpass::framebuffer(device, offscreen, t.scene.view, t.scene.extent)?;
            for i in 1..=MAX_LEVELS {
                let level = Texture::new(core, (w >> i).max(1), (h >> i).max(1), OFFSCREEN_FORMAT, usage)?;
                t.levels.push(level);
                let l = t.levels.last().unwrap();
                t.level_fbs.push(renderpass::framebuffer(device, offscreen, l.view, l.extent)?);
            }
            for &view in &sc.views {
                t.swap_fbs.push(renderpass::framebuffer(device, present, view, sc.extent)?);
            }
            Ok(())
        })();
        match built {
            Ok(()) => Ok(t),
            Err(e) => {
                t.destroy(device);
                Err(e)
            }
        }
    }

    pub fn destroy(&mut self, device: &Device) {
        unsafe {
            for fb in self.swap_fbs.drain(..).chain(self.level_fbs.drain(..)) {
                device.destroy_framebuffer(fb, None);
            }
            if self.scene_fb != vk::Framebuffer::null() {
                device.destroy_framebuffer(self.scene_fb, None);
                self.scene_fb = vk::Framebuffer::null();
            }
        }
        for mut l in self.levels.drain(..) {
            l.destroy(device);
        }
        self.scene.destroy(device);
    }
}
