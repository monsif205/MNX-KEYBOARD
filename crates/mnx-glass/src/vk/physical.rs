// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Picks the GPU and the graphics+present queue family.

use crate::error::{GlassError, GlassResult};
use ash::{khr, vk, Instance};

pub struct GpuChoice {
    pub physical: vk::PhysicalDevice,
    pub queue_family: u32,
    pub timestamp_bits: u32,
    pub props: vk::PhysicalDeviceProperties,
}

pub fn pick(
    instance: &Instance,
    surface_fn: &khr::surface::Instance,
    surface: vk::SurfaceKHR,
) -> GlassResult<GpuChoice> {
    let devices = unsafe { instance.enumerate_physical_devices() }
        .map_err(GlassError::vk("vkEnumeratePhysicalDevices"))?;

    let mut best: Option<(u32, GpuChoice)> = None;
    for physical in devices {
        let props = unsafe { instance.get_physical_device_properties(physical) };
        let families = unsafe { instance.get_physical_device_queue_family_properties(physical) };
        for (i, fam) in families.iter().enumerate() {
            let i = i as u32;
            if !fam.queue_flags.contains(vk::QueueFlags::GRAPHICS) {
                continue;
            }
            let present = unsafe {
                surface_fn.get_physical_device_surface_support(physical, i, surface)
            }
            .unwrap_or(false);
            if !present {
                continue;
            }
            let score = match props.device_type {
                vk::PhysicalDeviceType::DISCRETE_GPU => 3,
                vk::PhysicalDeviceType::INTEGRATED_GPU => 2,
                _ => 1,
            };
            if best.as_ref().is_none_or(|(s, _)| score > *s) {
                best = Some((
                    score,
                    GpuChoice { physical, queue_family: i, timestamp_bits: fam.timestamp_valid_bits, props },
                ));
            }
            break;
        }
    }
    best.map(|(_, c)| c).ok_or(GlassError::NoSuitableGpu)
}
