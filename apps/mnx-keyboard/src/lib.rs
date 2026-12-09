// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! MNX Keyboard: iOS-style liquid-glass system keyboard on mnx-glass.

pub mod app;
pub mod applog;
pub mod host;
pub mod board;
pub mod field;
pub mod geometry;
pub mod layout;
pub mod lexicon;
pub mod personal;
pub mod predict;
pub mod emoji_data;
pub mod emoji;
pub mod wallpaper;
pub mod palette;
pub mod settings;
pub mod settings_app;
pub mod sink;
pub mod update;

pub use app::KeyboardApp;

/// Build number from CI (`MNX_BUILD`), 0 for local builds.
pub const BUILD: u32 = match option_env!("MNX_BUILD") {
    Some(s) => parse_build(s),
    None => 0,
};

/// Version text shown in the app.
pub const VERSION: &str = "0.1";

const fn parse_build(s: &str) -> u32 {
    let b = s.as_bytes();
    let mut i = 0;
    let mut n = 0u32;
    while i < b.len() {
        if b[i] >= b'0' && b[i] <= b'9' {
            n = n * 10 + (b[i] - b'0') as u32;
        }
        i += 1;
    }
    n
}

#[cfg(target_os = "android")]
pub mod android;
