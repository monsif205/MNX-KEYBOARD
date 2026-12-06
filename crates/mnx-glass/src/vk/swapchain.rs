// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Swapchain creation and recreation, with pre-rotation.

use crate::error::{GlassError, GlassResult};
use ash::{khr, vk, Device};

pub struct Swapchain {
    pub handle: vk::SwapchainKHR,
    pub format: vk::Format,
    pub extent: vk::Extent2D,
    pub transform: vk::SurfaceTransformFlagsKHR,
    pub images: Vec<vk::Image>,
    pub views: Vec<vk::ImageView>,
}

impl Swapchain {
    pub fn empty() -> Self {
        Self {
            handle: vk::SwapchainKHR::null(),
            format: vk::Format::UNDEFINED,
            extent: vk::Extent2D::default(),
            transform: vk::SurfaceTransformFlagsKHR::IDENTITY,
            images: Vec::new(),
            views: Vec::new(),
        }
    }
}

pub struct SwapchainParams<'a> {
    pub surface_fn: &'a khr::surface::Instance,
    pub swap_fn: &'a khr::swapchain::Device,
    pub device: &'a Device,
    pub physical: vk::PhysicalDevice,
    pub surface: vk::SurfaceKHR,
    pub fallback_size: (u32, u32),
    pub old: vk::SwapchainKHR,
}

pub fn create(p: &SwapchainParams) -> GlassResult<Swapchain> {
    let caps = unsafe {
        p.surface_fn.get_physical_device_surface_capabilities(p.physical, p.surface)
    }
    .map_err(GlassError::vk("vkGetPhysicalDeviceSurfaceCapabilitiesKHR"))?;
    let formats = unsafe { p.surface_fn.get_physical_device_surface_formats(p.physical, p.surface) }
        .map_err(GlassError::vk("vkGetPhysicalDeviceSurfaceFormatsKHR"))?;

    let chosen = pick_format(&formats).ok_or(GlassError::NoSurfaceFormat)?;
    let extent = pick_extent(&caps, p.fallback_size);

    let mut count = caps.min_image_count + 1;
    if caps.max_image_count != 0 {
        count = count.min(caps.max_image_count);
    }

    // see-through windows want premultiplied alpha first; everything else wants opaque
    let order = if TRANSPARENT.load(std::sync::atomic::Ordering::Relaxed) {
        [vk::CompositeAlphaFlagsKHR::PRE_MULTIPLIED, vk::CompositeAlphaFlagsKHR::INHERIT, vk::CompositeAlphaFlagsKHR::OPAQUE]
    } else {
        [vk::CompositeAlphaFlagsKHR::OPAQUE, vk::CompositeAlphaFlagsKHR::INHERIT, vk::CompositeAlphaFlagsKHR::PRE_MULTIPLIED]
    };
    let alpha = order
    .into_iter()
    .find(|a| caps.supported_composite_alpha.contains(*a))
    .unwrap_or(vk::CompositeAlphaFlagsKHR::INHERIT);

    let info = vk::SwapchainCreateInfoKHR::default()
        .surface(p.surface)
        .min_image_count(count)
        .image_format(chosen.format)
        .image_color_space(chosen.color_space)
        .image_extent(extent)
        .image_array_layers(1)
        .image_usage(vk::ImageUsageFlags::COLOR_ATTACHMENT)
        .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
        .pre_transform(caps.current_transform)
        .composite_alpha(alpha)
        .present_mode(vk::PresentModeKHR::FIFO)
        .clipped(true)
        .old_swapchain(p.old);

    let handle = unsafe { p.swap_fn.create_swapchain(&info, None) }
        .map_err(GlassError::vk("vkCreateSwapchainKHR"))?;
    let images = unsafe { p.swap_fn.get_swapchain_images(handle) }
        .map_err(GlassError::vk("vkGetSwapchainImagesKHR"))?;
    let views = images
        .iter()
        .map(|&img| create_view(p.device, img, chosen.format))
        .collect::<GlassResult<Vec<_>>>()?;

    Ok(Swapchain {
        handle,
        format: chosen.format,
        extent,
        transform: caps.current_transform,
        images,
        views,
    })
}

pub fn destroy(device: &Device, swap_fn: &khr::swapchain::Device, sc: &mut Swapchain) {
    unsafe {
        for v in sc.views.drain(..) {
            device.destroy_image_view(v, None);
        }
        swap_fn.destroy_swapchain(sc.handle, None);
    }
    sc.handle = vk::SwapchainKHR::null();
    sc.images.clear();
}

fn pick_format(formats: &[vk::SurfaceFormatKHR]) -> Option<vk::SurfaceFormatKHR> {
    let preferred = [vk::Format::R8G8B8A8_SRGB, vk::Format::B8G8R8A8_SRGB];
    preferred
        .iter()
        .find_map(|want| {
            formats.iter().copied().find(|f| {
                f.format == *want && f.color_space == vk::ColorSpaceKHR::SRGB_NONLINEAR
            })
        })
        .or_else(|| formats.first().copied())
}

fn pick_extent(caps: &vk::SurfaceCapabilitiesKHR, fallback: (u32, u32)) -> vk::Extent2D {
    if caps.current_extent.width != u32::MAX {
        return caps.current_extent;
    }
    vk::Extent2D {
        width: fallback.0.clamp(caps.min_image_extent.width, caps.max_image_extent.width),
        height: fallback.1.clamp(caps.min_image_extent.height, caps.max_image_extent.height),
    }
}

fn create_view(device: &Device, image: vk::Image, format: vk::Format) -> GlassResult<vk::ImageView> {
    let info = vk::ImageViewCreateInfo::default()
        .image(image)
        .view_type(vk::ImageViewType::TYPE_2D)
        .format(format)
        .subresource_range(color_range());
    unsafe { device.create_image_view(&info, None) }.map_err(GlassError::vk("vkCreateImageView"))
}

pub fn color_range() -> vk::ImageSubresourceRange {
    vk::ImageSubresourceRange {
        aspect_mask: vk::ImageAspectFlags::COLOR,
        base_mip_level: 0,
        level_count: 1,
        base_array_layer: 0,
        layer_count: 1,
    }
}

/// Ask for a swapchain that blends with what is behind the window (set before the surface is created).
pub static TRANSPARENT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
