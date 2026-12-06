// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Headless device for validation runs (CI, lavapipe): no surface, optional
//! Khronos validation layer with an error counter.

use crate::error::{GlassError, GlassResult};
use crate::vk::{device, loader, GpuCore};
use ash::{ext, vk, Entry, Instance};
use std::ffi::{c_char, c_void, CStr};
use std::sync::atomic::{AtomicU32, Ordering};

const VALIDATION: &CStr = c"VK_LAYER_KHRONOS_validation";

pub struct Headless {
    pub core: GpuCore,
    debug: Option<(ext::debug_utils::Instance, vk::DebugUtilsMessengerEXT)>,
    errors: Box<AtomicU32>,
}

unsafe extern "system" fn on_message(
    severity: vk::DebugUtilsMessageSeverityFlagsEXT,
    _types: vk::DebugUtilsMessageTypeFlagsEXT,
    data: *const vk::DebugUtilsMessengerCallbackDataEXT<'_>,
    user: *mut c_void,
) -> vk::Bool32 {
    let msg = unsafe { (*data).message_as_c_str() }.map(|m| m.to_string_lossy()).unwrap_or_default();
    if severity.contains(vk::DebugUtilsMessageSeverityFlagsEXT::ERROR) {
        unsafe { (*(user as *const AtomicU32)).fetch_add(1, Ordering::Relaxed) };
        eprintln!("[vk error] {msg}");
    } else {
        eprintln!("[vk warn] {msg}");
    }
    vk::FALSE
}

fn has_layer(entry: &Entry) -> bool {
    unsafe { entry.enumerate_instance_layer_properties() }
        .unwrap_or_default()
        .iter()
        .any(|l| l.layer_name_as_c_str().is_ok_and(|n| n == VALIDATION))
}

fn create_instance(entry: &Entry, validate: bool) -> GlassResult<Instance> {
    if !validate {
        return loader::create_instance(entry, &[]);
    }
    let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_1);
    let layers: [*const c_char; 1] = [VALIDATION.as_ptr()];
    let exts: [*const c_char; 2] = [ext::debug_utils::NAME.as_ptr(), ash::khr::surface::NAME.as_ptr()];
    let info = vk::InstanceCreateInfo::default()
        .application_info(&app)
        .enabled_layer_names(&layers)
        .enabled_extension_names(&exts);
    unsafe { entry.create_instance(&info, None) }.map_err(GlassError::vk("vkCreateInstance"))
}

impl Headless {
    pub fn new(want_validation: bool) -> GlassResult<Self> {
        let entry = loader::load_entry()?;
        let validate = want_validation && has_layer(&entry);
        if want_validation && !validate {
            eprintln!("validation layer not installed; running without it");
        }
        let instance = create_instance(&entry, validate)?;
        let errors = Box::new(AtomicU32::new(0));

        let debug = if validate {
            let f = ext::debug_utils::Instance::new(&entry, &instance);
            let info = vk::DebugUtilsMessengerCreateInfoEXT::default()
                .message_severity(vk::DebugUtilsMessageSeverityFlagsEXT::ERROR | vk::DebugUtilsMessageSeverityFlagsEXT::WARNING)
                .message_type(vk::DebugUtilsMessageTypeFlagsEXT::VALIDATION | vk::DebugUtilsMessageTypeFlagsEXT::PERFORMANCE)
                .pfn_user_callback(Some(on_message))
                .user_data(&*errors as *const AtomicU32 as *mut c_void);
            let m = unsafe { f.create_debug_utils_messenger(&info, None) }
                .map_err(GlassError::vk("vkCreateDebugUtilsMessengerEXT"))?;
            Some((f, m))
        } else {
            None
        };

        let physical = unsafe { instance.enumerate_physical_devices() }
            .map_err(GlassError::vk("vkEnumeratePhysicalDevices"))?
            .into_iter()
            .next()
            .ok_or(GlassError::NoSuitableGpu)?;
        let families = unsafe { instance.get_physical_device_queue_family_properties(physical) };
        let (qf, fam) = families
            .iter()
            .enumerate()
            .find(|(_, f)| f.queue_flags.contains(vk::QueueFlags::GRAPHICS))
            .ok_or(GlassError::NoSuitableGpu)?;
        let props = unsafe { instance.get_physical_device_properties(physical) };
        let (dev, queue) = device::create(&instance, physical, qf as u32)?;
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        let name = props.device_name_as_c_str().map(|c| c.to_string_lossy().into_owned()).unwrap_or_default();
        let bits = fam.timestamp_valid_bits;

        Ok(Self {
            core: GpuCore {
                _entry: entry,
                instance,
                physical,
                device: dev,
                queue,
                queue_family: qf as u32,
                memory,
                timestamp_period: if bits > 0 { props.limits.timestamp_period } else { 0.0 },
                timestamp_mask: match bits {
                    0 => 0,
                    64.. => u64::MAX,
                    b => (1u64 << b) - 1,
                },
                name,
            },
            debug,
            errors,
        })
    }

    pub fn validation_errors(&self) -> u32 {
        self.errors.load(Ordering::Relaxed)
    }
}

impl Drop for Headless {
    fn drop(&mut self) {
        unsafe {
            self.core.device.device_wait_idle().ok();
            self.core.device.destroy_device(None);
            if let Some((f, m)) = self.debug.take() {
                f.destroy_debug_utils_messenger(m, None);
            }
            self.core.instance.destroy_instance(None);
        }
    }
}
