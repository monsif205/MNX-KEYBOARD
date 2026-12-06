// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! The keyboard photo: the app saves a picture (cropped to the keyboard's shape and scaled to
//! W x H, raw RGBA) as `wallpaper.rgba`; the keyboard draws it behind the glass.

use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

pub const W: u32 = 512;
pub const H: u32 = 398;
const FILE: &str = "wallpaper.rgba";

pub fn path(dir: &Path) -> PathBuf {
    dir.join(FILE)
}

/// Seconds since 1970 of the last change (0 when there is no photo).
pub fn stamp(dir: &Path) -> u64 {
    std::fs::metadata(path(dir)).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs())
}

pub fn load(dir: &Path) -> Option<Vec<u8>> {
    let bytes = std::fs::read(path(dir)).ok()?;
    (bytes.len() == (W * H * 4) as usize).then_some(bytes)
}

pub fn remove(dir: &Path) {
    let _ = std::fs::remove_file(path(dir));
}

/// Texture rectangle that covers a `w` x `h` area with the photo, cropping the longer side.
pub fn cover(w: f32, h: f32) -> (f32, f32) {
    // (fraction of the width used, fraction of the height used)
    let ia = W as f32 / H as f32;
    let ka = w / h.max(1.0);
    if ka > ia {
        (1.0, ia / ka)
    } else {
        (ka / ia, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cover_keeps_one_side_whole() {
        let (a, b) = cover(1000.0, 200.0);
        assert!(a == 1.0 && b < 1.0);
        let (a, b) = cover(200.0, 1000.0);
        assert!(a < 1.0 && b == 1.0);
    }
}
