// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! The keyboard photo or video. The app saves one file, `wallpaper.rgba`, already cropped to
//! the keyboard's shape: either a single 512x398 picture (raw RGBA) or a short looping video
//! as frames: "MNXV", width, height, frame count, frames per second (u16 each, little
//! endian), then the raw RGBA frames. Frames are read one at a time, so a video costs the
//! memory of one picture, not of the whole clip.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// Size of a saved picture.
pub const W: u32 = 512;
pub const H: u32 = 398;
const FILE: &str = "wallpaper.rgba";
const HEAD: u64 = 12;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Meta {
    pub w: u32,
    pub h: u32,
    pub frames: u32,
    pub fps: u32,
}

pub fn path(dir: &Path) -> PathBuf {
    dir.join(FILE)
}

/// Seconds since 1970 of the last change (0 when there is no photo).
pub fn stamp(dir: &Path) -> u64 {
    std::fs::metadata(path(dir)).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs())
}

/// What the saved file holds, or `None` when it is missing or damaged.
pub fn meta(dir: &Path) -> Option<Meta> {
    let mut f = File::open(path(dir)).ok()?;
    let len = f.metadata().ok()?.len();
    let mut head = [0u8; 12];
    if len >= HEAD && f.read_exact(&mut head).is_ok() && &head[..4] == b"MNXV" {
        let u = |i: usize| u16::from_le_bytes([head[i], head[i + 1]]) as u32;
        let m = Meta { w: u(4), h: u(6), frames: u(8), fps: u(10).max(1) };
        let ok = m.w >= 16 && m.h >= 16 && m.w <= 512 && m.h <= 512 && m.frames >= 1 && len == HEAD + (m.w * m.h * 4 * m.frames) as u64;
        return ok.then_some(m);
    }
    (len == (W * H * 4) as u64).then_some(Meta { w: W, h: H, frames: 1, fps: 1 })
}

/// One frame of the file as raw RGBA.
pub fn frame(dir: &Path, m: &Meta, index: u32) -> Option<Vec<u8>> {
    let size = (m.w * m.h * 4) as usize;
    let mut f = File::open(path(dir)).ok()?;
    let start = if m.frames > 1 { HEAD } else { 0 } + size as u64 * (index % m.frames) as u64;
    f.seek(SeekFrom::Start(start)).ok()?;
    let mut buf = vec![0u8; size];
    f.read_exact(&mut buf).ok()?;
    Some(buf)
}

pub fn remove(dir: &Path) {
    let _ = std::fs::remove_file(path(dir));
}

/// Fraction of the width and height of the picture that covers a `w` x `h` area (the longer side is cropped).
pub fn cover(m: &Meta, w: f32, h: f32) -> (f32, f32) {
    let ia = m.w as f32 / m.h as f32;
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

    const M: Meta = Meta { w: W, h: H, frames: 1, fps: 1 };

    #[test]
    fn cover_keeps_one_side_whole() {
        let (a, b) = cover(&M, 1000.0, 200.0);
        assert!(a == 1.0 && b < 1.0);
        let (a, b) = cover(&M, 200.0, 1000.0);
        assert!(a < 1.0 && b == 1.0);
    }

    #[test]
    fn reads_video_frames() {
        let dir = std::env::temp_dir().join(format!("mnx-wall-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut data = b"MNXV".to_vec();
        for v in [16u16, 16, 2, 10] {
            data.extend_from_slice(&v.to_le_bytes());
        }
        data.extend(std::iter::repeat(1u8).take(16 * 16 * 4));
        data.extend(std::iter::repeat(2u8).take(16 * 16 * 4));
        std::fs::write(path(&dir), &data).unwrap();
        let m = meta(&dir).unwrap();
        assert_eq!((m.w, m.frames, m.fps), (16, 2, 10));
        assert_eq!(frame(&dir, &m, 1).unwrap()[0], 2);
        assert_eq!(frame(&dir, &m, 2).unwrap()[0], 1);
        std::fs::write(path(&dir), &data[..100]).unwrap();
        assert!(meta(&dir).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
