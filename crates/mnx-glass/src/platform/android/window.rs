// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! ANativeWindow as a Vulkan surface source.

use crate::error::{GlassError, GlassResult};
use crate::vk::SurfaceSource;
use ash::{khr, vk, Entry, Instance};
use ndk::native_window::NativeWindow;
use std::ffi::CStr;

pub struct AndroidWindow {
    window: NativeWindow,
}

impl AndroidWindow {
    pub fn new(window: NativeWindow) -> Self {
        Self { window }
    }
}

impl SurfaceSource for AndroidWindow {
    fn required_extensions(&self) -> &'static [&'static CStr] {
        const EXT: [&CStr; 1] = [khr::android_surface::NAME];
        &EXT
    }

    fn create_surface(&self, entry: &Entry, instance: &Instance) -> GlassResult<vk::SurfaceKHR> {
        let loader = khr::android_surface::Instance::new(entry, instance);
        let info = vk::AndroidSurfaceCreateInfoKHR::default().window(self.window.ptr().as_ptr().cast());
        unsafe { loader.create_android_surface(&info, None) }
            .map_err(GlassError::vk("vkCreateAndroidSurfaceKHR"))
    }

    fn pixel_size(&self) -> (u32, u32) {
        (self.window.width().max(1) as u32, self.window.height().max(1) as u32)
    }
}

pub(crate) fn require(window: Option<NativeWindow>) -> GlassResult<AndroidWindow> {
    window.map(AndroidWindow::new).ok_or(GlassError::WindowMissing)
}
