// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Loads libvulkan and creates the instance.

use crate::error::{GlassError, GlassResult};
use ash::{vk, Entry, Instance};
use std::ffi::{c_char, CStr};

const APP_NAME: &CStr = c"mnx-glass";

pub fn load_entry() -> GlassResult<Entry> {
    unsafe { Entry::load() }.map_err(|e| GlassError::LoaderUnavailable(e.to_string()))
}

pub fn create_instance(entry: &Entry, surface_extensions: &[&CStr]) -> GlassResult<Instance> {
    let api = unsafe { entry.try_enumerate_instance_version() }
        .map_err(GlassError::vk("vkEnumerateInstanceVersion"))?
        .unwrap_or(vk::API_VERSION_1_0);
    let api = api.min(vk::API_VERSION_1_1);

    let app = vk::ApplicationInfo::default()
        .application_name(APP_NAME)
        .engine_name(APP_NAME)
        .application_version(1)
        .engine_version(1)
        .api_version(api);

    let mut ext: Vec<*const c_char> = Vec::with_capacity(1 + surface_extensions.len());
    ext.push(ash::khr::surface::NAME.as_ptr());
    ext.extend(surface_extensions.iter().map(|e| e.as_ptr()));

    let info = vk::InstanceCreateInfo::default()
        .application_info(&app)
        .enabled_extension_names(&ext);

    unsafe { entry.create_instance(&info, None) }.map_err(GlassError::vk("vkCreateInstance"))
}
