// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! On-disk Vulkan pipeline cache. The directory is set once by the app; the
//! driver itself rejects data from another GPU or driver version, so a stale
//! file is harmless. Saved after the pipelines are built, written atomically.

use ash::{vk, Device};
use std::path::PathBuf;
use std::sync::Mutex;

static DIR: Mutex<Option<PathBuf>> = Mutex::new(None);
const FILE: &str = "pipeline.cache";

/// Where the cache file lives; `None` turns the cache off.
pub fn set_dir(dir: Option<PathBuf>) {
    if let Ok(mut d) = DIR.lock() {
        *d = dir;
    }
}

fn path() -> Option<PathBuf> {
    DIR.lock().ok()?.as_ref().map(|d| d.join(FILE))
}

/// Size of the cache file in bytes (0 when absent).
pub fn size() -> u64 {
    path().and_then(|p| std::fs::metadata(p).ok()).map_or(0, |m| m.len())
}

/// Deletes the cache file.
pub fn clear() {
    if let Some(p) = path() {
        let _ = std::fs::remove_file(p);
    }
}

/// Creates a cache object seeded from disk. Null handle when it cannot be created.
pub fn load(device: &Device) -> vk::PipelineCache {
    let data = path().and_then(|p| std::fs::read(p).ok()).unwrap_or_default();
    let info = vk::PipelineCacheCreateInfo::default().initial_data(&data);
    match unsafe { device.create_pipeline_cache(&info, None) } {
        Ok(c) => c,
        Err(_) => {
            // seed rejected: start empty
            let empty = vk::PipelineCacheCreateInfo::default();
            unsafe { device.create_pipeline_cache(&empty, None) }.unwrap_or(vk::PipelineCache::null())
        }
    }
}

/// Writes the cache to disk when it grew, then destroys it.
pub fn save_and_destroy(device: &Device, cache: vk::PipelineCache) {
    if cache == vk::PipelineCache::null() {
        return;
    }
    if let (Some(p), Ok(data)) = (path(), unsafe { device.get_pipeline_cache_data(cache) }) {
        if !data.is_empty() && data.len() as u64 != size() {
            let tmp = p.with_extension("tmp");
            if std::fs::write(&tmp, &data).is_ok() {
                let _ = std::fs::rename(&tmp, &p);
            }
        }
    }
    unsafe { device.destroy_pipeline_cache(cache, None) };
}
