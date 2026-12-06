// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! GlassRenderer: owns every glass GPU resource and records the whole frame.

use crate::error::{GlassError, GlassResult};
use crate::glass::blur::{self, Fullscreen, SETS_PER_SLOT, SET_COMPOSE, SET_SCENE};
use crate::glass::{compose, gpu_atlas::GpuAtlas, pipelines::Pipelines, scene::SceneInput, targets::Targets, FrameUniforms, GlassConfig, MAX_LEVELS};
use crate::ui::{font, prim::Instance};
use crate::vk::descriptors::{self, SetContents};
use crate::vk::{buffer::MappedBuffer, image::Texture, sampler, timing::GpuTimer, upload};
use crate::vk::{FrameRecorder, GpuCore, OffscreenCtx, PresentCtx, Swapchain, FRAMES_IN_FLIGHT};
use ash::{vk, Device};

/// Instances per frame in the default configuration (see GlassConfig::max_instances).
pub const INSTANCE_CAPACITY: usize = 4096;

pub struct GlassRenderer {
    pub scene: SceneInput,
    cfg: GlassConfig,
    pipes: Pipelines,
    targets: Option<Targets>,
    sampler: vk::Sampler,
    font: Option<Texture>,
    images: Option<GpuAtlas>,
    batches: [Vec<compose::Draw>; FRAMES_IN_FLIGHT],
    content_draws: Vec<compose::Draw>,
    pool: vk::DescriptorPool,
    sets: Vec<vk::DescriptorSet>,
    ubos: Vec<MappedBuffer>,
    instances: Vec<MappedBuffer>,
    timer: Option<GpuTimer>,
    last_backdrop: Option<BackdropKey>,
    pub backdrop_reused: bool,
}

/// Everything the backdrop (scene, content layer, blur) depends on. When it
/// matches the previous frame the offscreen pass is skipped and the last
/// blur pyramid is reused.
#[derive(PartialEq)]
struct BackdropKey {
    time: f32,
    spread: f32,
    levels: u32,
    extent: (u32, u32),
    content: Vec<Instance>,
}

impl GlassRenderer {
    pub fn new(core: &GpuCore, sc: &Swapchain) -> GlassResult<Self> {
        Self::with_config(core, sc, GlassConfig::default())
    }

    /// Renderer sized by `cfg` (see GlassConfig::compact for small apps).
    pub fn with_config(core: &GpuCore, sc: &Swapchain, cfg: GlassConfig) -> GlassResult<Self> {
        let cfg = cfg.sanitized();
        let mut r = Self {
            scene: SceneInput::with_config(&cfg),
            cfg,
            pipes: Pipelines::null_like(),
            targets: None,
            sampler: vk::Sampler::null(),
            font: None,
            images: None,
            batches: Default::default(),
            content_draws: Vec::new(),
            pool: vk::DescriptorPool::null(),
            sets: Vec::new(),
            ubos: Vec::new(),
            instances: Vec::new(),
            timer: None,
            last_backdrop: None,
            backdrop_reused: false,
        };
        match r.build(core, sc) {
            Ok(()) => Ok(r),
            Err(e) => {
                r.destroy(&core.device);
                Err(e)
            }
        }
    }

    fn build(&mut self, core: &GpuCore, sc: &Swapchain) -> GlassResult<()> {
        let device = &core.device;
        self.pipes = Pipelines::new(device, sc.format)?;
        self.sampler = sampler::linear_clamp(device)?;
        self.font = Some(upload::r8_texture(core, font::ATLAS_SIZE, font::ATLAS_SIZE, &font::bake_atlas())?);
        self.images = Some(GpuAtlas::new(core, &self.cfg)?);
        self.pool = descriptors::pool(device)?;
        let ubo_size = std::mem::size_of::<FrameUniforms>() as u64;
        let inst_size = (self.cfg.max_instances * std::mem::size_of::<Instance>()) as u64;
        for _ in 0..FRAMES_IN_FLIGHT {
            self.ubos.push(MappedBuffer::new(core, ubo_size, vk::BufferUsageFlags::UNIFORM_BUFFER)?);
            self.instances.push(MappedBuffer::new(core, inst_size, vk::BufferUsageFlags::VERTEX_BUFFER)?);
        }
        self.timer = GpuTimer::new(core)?;
        self.rebuild_targets(core, sc)
    }

    /// Last measured GPU frame time, if the device supports timestamps.
    pub fn gpu_ms(&self) -> Option<f32> {
        self.timer.as_ref().map(|t| t.last_ms)
    }

    fn rebuild_targets(&mut self, core: &GpuCore, sc: &Swapchain) -> GlassResult<()> {
        let device = &core.device;
        if let Some(mut t) = self.targets.take() {
            t.destroy(device);
        }
        if sc.format != self.pipes.present_format {
            self.pipes.destroy(device);
            self.pipes = Pipelines::new(device, sc.format)?;
        }
        self.targets = Some(Targets::new(core, sc, self.pipes.offscreen_pass, self.pipes.present_pass, self.cfg.backdrop_shift)?);

        unsafe { device.reset_descriptor_pool(self.pool, vk::DescriptorPoolResetFlags::empty()) }
            .map_err(GlassError::vk("vkResetDescriptorPool"))?;
        self.sets = descriptors::allocate(device, self.pool, self.pipes.set_layout, FRAMES_IN_FLIGHT * SETS_PER_SLOT)?;
        self.write_sets(device);
        Ok(())
    }

    fn write_sets(&self, device: &Device) {
        let (Some(t), Some(font), Some(img)) = (self.targets.as_ref(), self.font.as_ref(), self.images.as_ref()) else { return };
        let dummy = font.view;
        for slot in 0..FRAMES_IN_FLIGHT {
            let base = slot * SETS_PER_SLOT;
            let put = |index: usize, source: vk::ImageView, blurred: vk::ImageView| {
                descriptors::write(device, self.sets[base + index], &SetContents {
                    uniforms: self.ubos[slot].buffer,
                    uniforms_size: self.ubos[slot].size,
                    source,
                    blurred,
                    font: font.view,
                    atlas: img.atlas.view,
                    photo: img.photo.view,
                    sampler: self.sampler,
                });
            };
            put(SET_SCENE, dummy, dummy);
            for level in 1..=MAX_LEVELS {
                let source = if level == 1 { t.scene.view } else { t.levels[level - 2].view };
                put(blur::set_down(level), source, dummy);
            }
            for level in 1..MAX_LEVELS {
                put(blur::set_up(level), t.levels[level].view, dummy);
            }
            put(blur::set_up(MAX_LEVELS), dummy, dummy);
            put(SET_COMPOSE, t.scene.view, t.levels[0].view);
        }
    }

    pub fn destroy(&mut self, device: &Device) {
        if let Some(mut t) = self.timer.take() {
            t.destroy(device);
        }
        for mut b in self.ubos.drain(..).chain(self.instances.drain(..)) {
            b.destroy(device);
        }
        self.sets.clear();
        unsafe {
            device.destroy_descriptor_pool(self.pool, None);
            device.destroy_sampler(self.sampler, None);
        }
        self.pool = vk::DescriptorPool::null();
        self.sampler = vk::Sampler::null();
        if let Some(mut a) = self.images.take() {
            a.destroy(device);
        }
        if let Some(mut f) = self.font.take() {
            f.destroy(device);
        }
        if let Some(mut t) = self.targets.take() {
            t.destroy(device);
        }
        self.pipes.destroy(device);
    }
}

impl FrameRecorder for GlassRenderer {
    fn swapchain_changed(&mut self, core: &GpuCore, sc: &Swapchain) -> GlassResult<()> {
        self.last_backdrop = None;
        self.rebuild_targets(core, sc)
    }

    fn record_offscreen(&mut self, core: &GpuCore, sc: &Swapchain, ctx: &OffscreenCtx) -> GlassResult<()> {
        let device = &core.device;
        let (cmd, slot) = (ctx.cmd, ctx.slot);
        let Some(t) = self.targets.as_ref() else { return Ok(()) };

        if let Some(timer) = self.timer.as_mut() {
            timer.offscreen_begin(device, cmd, slot);
        }
        self.scene.uniforms.set_screen(sc.extent.width, sc.extent.height);
        self.ubos[slot].write(std::slice::from_ref(&self.scene.uniforms));
        let count = self.instances[slot].write(&self.scene.list.items) as u32;
        compose::batches(&self.scene.list, 0, count, sc.extent, 1.0, &mut self.batches[slot]);
        let stride = std::mem::size_of::<Instance>();
        let room = self.cfg.max_instances.saturating_sub(count as usize);
        let content = &self.scene.content.items[..self.scene.content.items.len().min(room)];
        let bytes = unsafe { std::slice::from_raw_parts(content.as_ptr() as *const u8, std::mem::size_of_val(content)) };
        self.instances[slot].write_at(count as usize * stride, bytes);
        let backdrop_scale = 1.0 / (1u32 << self.cfg.backdrop_shift) as f32;
        compose::batches(&self.scene.content, count, content.len() as u32, t.scene.extent, backdrop_scale, &mut self.content_draws);
        let uploads = !self.scene.atlas.pending.is_empty() || self.scene.photo.pending.is_some();
        if let Some(img) = self.images.as_mut() {
            img.record(core, cmd, slot, &mut self.scene.atlas.pending, self.scene.photo.pending.take())?;
        }
        self.scene.atlas.next_frame();
        let u = &self.scene.uniforms;
        let key = BackdropKey {
            time: u.time[0],
            spread: u.time[2],
            levels: self.scene.blur_levels,
            extent: (sc.extent.width, sc.extent.height),
            content: content.to_vec(),
        };
        self.backdrop_reused = !uploads && self.last_backdrop.as_ref() == Some(&key);
        self.last_backdrop = Some(key);
        if self.backdrop_reused {
            if let Some(timer) = self.timer.as_mut() {
                timer.offscreen_end(device, cmd, slot);
            }
            return Ok(());
        }
        let sets = &self.sets[slot * SETS_PER_SLOT..(slot + 1) * SETS_PER_SLOT];

        let (content_pipe, inst, draws) = (self.pipes.content, self.instances[slot].buffer, &self.content_draws);
        blur::fullscreen_then(device, cmd, &Fullscreen {
            pass: self.pipes.offscreen_pass,
            framebuffer: t.scene_fb,
            extent: t.scene.extent,
            pipeline: self.pipes.scene,
            layout: self.pipes.layout,
            set: sets[SET_SCENE],
        }, |device, cmd| {
            if !draws.is_empty() {
                unsafe {
                    device.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, content_pipe);
                    device.cmd_bind_vertex_buffers(cmd, 0, &[inst], &[0]);
                }
                compose::draw_all(device, cmd, draws);
            }
        });
        blur::record_pyramid(device, cmd, &self.pipes, t, sets, self.scene.blur_levels as usize);

        if let Some(timer) = self.timer.as_mut() {
            timer.offscreen_end(device, cmd, slot);
        }
        Ok(())
    }

    fn record_present(&mut self, core: &GpuCore, _sc: &Swapchain, ctx: &PresentCtx) -> GlassResult<()> {
        let device = &core.device;
        let (cmd, slot) = (ctx.cmd, ctx.slot);
        let Some(t) = self.targets.as_ref() else { return Ok(()) };

        if let Some(timer) = self.timer.as_mut() {
            timer.present_begin(device, cmd, slot);
        }
        compose::record(device, cmd, &self.pipes, t, &compose::Compose {
            image_index: ctx.image_index,
            set: self.sets[slot * SETS_PER_SLOT + SET_COMPOSE],
            instances: self.instances[slot].buffer,
            draws: &self.batches[slot],
        });
        if let Some(timer) = self.timer.as_mut() {
            timer.present_end(device, cmd, slot);
        }
        Ok(())
    }
}
