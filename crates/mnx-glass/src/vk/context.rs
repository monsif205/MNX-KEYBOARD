// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! GpuCore: device-level objects shared with renderers.
//! Gpu: core plus the window surface, swapchain and frame pacing.

use crate::error::GlassResult;
use crate::vk::{commands::Commands, device, loader, physical, swapchain, sync::FrameSync};
use crate::vk::{Swapchain, SurfaceSource};
use ash::{khr, vk, Device, Entry, Instance};

pub struct GpuCore {
    pub(crate) _entry: Entry,
    pub instance: Instance,
    pub physical: vk::PhysicalDevice,
    pub device: Device,
    pub queue: vk::Queue,
    pub queue_family: u32,
    pub memory: vk::PhysicalDeviceMemoryProperties,
    /// Nanoseconds per timestamp tick; 0 when timestamps are unsupported.
    pub timestamp_period: f32,
    pub timestamp_mask: u64,
    pub name: String,
}

pub struct Gpu {
    pub core: GpuCore,
    pub(crate) surface_fn: khr::surface::Instance,
    pub(crate) surface: vk::SurfaceKHR,
    pub(crate) swap_fn: khr::swapchain::Device,
    pub swapchain: Swapchain,
    pub(crate) commands: Commands,
    pub(crate) sync: FrameSync,
    pub(crate) frame: usize,
    pub(crate) needs_rebuild: bool,
    /// Window size of the last frame: a change (rotation, split screen) rebuilds the swapchain even when the driver says nothing.
    pub(crate) seen_size: (u32, u32),
}

impl Gpu {
    pub fn new(window: &dyn SurfaceSource) -> GlassResult<Self> {
        let entry = loader::load_entry()?;
        let instance = loader::create_instance(&entry, window.required_extensions())?;
        let surface_fn = khr::surface::Instance::new(&entry, &instance);
        let surface = window.create_surface(&entry, &instance)?;
        let choice = physical::pick(&instance, &surface_fn, surface)?;
        let (device, queue) = device::create(&instance, choice.physical, choice.queue_family)?;
        let swap_fn = khr::swapchain::Device::new(&instance, &device);
        let memory = unsafe { instance.get_physical_device_memory_properties(choice.physical) };

        let swapchain = swapchain::create(&swapchain::SwapchainParams {
            surface_fn: &surface_fn,
            swap_fn: &swap_fn,
            device: &device,
            physical: choice.physical,
            surface,
            fallback_size: window.pixel_size(),
            old: vk::SwapchainKHR::null(),
        })?;
        let commands = Commands::new(&device, choice.queue_family)?;
        let sync = FrameSync::new(&device, swapchain.images.len())?;

        let name = choice
            .props
            .device_name_as_c_str()
            .map(|c| c.to_string_lossy().into_owned())
            .unwrap_or_default();
        let ts_ok = choice.timestamp_bits > 0 && choice.props.limits.timestamp_period > 0.0;
        let timestamp_mask = match choice.timestamp_bits {
            0 => 0,
            64.. => u64::MAX,
            b => (1u64 << b) - 1,
        };
        log::info!("mnx-glass gpu: {name}, {:?}, timestamps {ts_ok}", swapchain.extent);

        Ok(Self {
            core: GpuCore {
                _entry: entry,
                instance,
                physical: choice.physical,
                device,
                queue,
                queue_family: choice.queue_family,
                memory,
                timestamp_period: if ts_ok { choice.props.limits.timestamp_period } else { 0.0 },
                timestamp_mask,
                name,
            },
            surface_fn,
            surface,
            swap_fn,
            swapchain,
            commands,
            sync,
            frame: 0,
            needs_rebuild: false,
            seen_size: (0, 0),
        })
    }

    pub fn request_rebuild(&mut self) {
        self.needs_rebuild = true;
    }

    pub(crate) fn rebuild_swapchain(&mut self, fallback_size: (u32, u32)) -> GlassResult<()> {
        let device = &self.core.device;
        unsafe { device.device_wait_idle() }.ok();
        let mut old = std::mem::replace(&mut self.swapchain, Swapchain::empty());
        let fresh = swapchain::create(&swapchain::SwapchainParams {
            surface_fn: &self.surface_fn,
            swap_fn: &self.swap_fn,
            device,
            physical: self.core.physical,
            surface: self.surface,
            fallback_size,
            old: old.handle,
        });
        swapchain::destroy(device, &self.swap_fn, &mut old);
        self.swapchain = fresh?;
        self.sync.resize_rendered(device, self.swapchain.images.len())?;
        self.needs_rebuild = false;
        Ok(())
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        let device = &self.core.device;
        unsafe {
            device.device_wait_idle().ok();
            self.sync.destroy(device);
            self.commands.destroy(device);
            swapchain::destroy(device, &self.swap_fn, &mut self.swapchain);
            device.destroy_device(None);
            self.surface_fn.destroy_surface(self.surface, None);
            self.core.instance.destroy_instance(None);
        }
    }
}
