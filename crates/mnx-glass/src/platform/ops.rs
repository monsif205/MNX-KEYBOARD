// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! What an app may ask of the platform: keyboard, permissions, haptics, system
//! settings, leaving. Android implements it over JNI; tools and tests use NullPlatform.

use std::path::PathBuf;

/// Kinds of tactile tick an app can ask for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Haptic {
    /// Light key press.
    Tap,
    /// An action finished (like "=").
    Confirm,
    /// Something was refused.
    Reject,
}

pub trait Platform {
    fn show_keyboard(&self, show: bool);
    /// e.g. "android.permission.READ_MEDIA_IMAGES".
    fn has_permission(&self, name: &str) -> bool;
    /// Shows the system prompt; poll has_permission for the answer.
    fn request_permission(&self, name: &str);
    /// Gravity vector in m/s^2 (device x right, y up, z out of screen), if a sensor exists.
    fn gravity(&self) -> Option<[f32; 3]> {
        None
    }
    /// A short vibration tick. Ignored where unsupported.
    fn haptic(&self, _kind: Haptic) {}
    /// Private folder the app may write to (settings), if it has one.
    fn data_dir(&self) -> Option<PathBuf> {
        None
    }
    /// True when the system is in dark mode, None when unknown.
    fn system_dark(&self) -> Option<bool> {
        None
    }
    /// Colour picture of `text` (an emoji) as straight-alpha RGBA, `px` x `px`, drawn by the
    /// system's own text engine so every emoji the device knows works. None where unsupported.
    fn emoji_bitmap(&self, _text: &str, _px: u32) -> Option<Vec<u8>> {
        None
    }
    /// Two-letter system language code such as "ar" or "en", if known.
    fn system_language(&self) -> Option<String> {
        None
    }
}

/// Grants everything, shows nothing.
pub struct NullPlatform;

impl Platform for NullPlatform {
    fn show_keyboard(&self, _show: bool) {}
    fn has_permission(&self, _name: &str) -> bool {
        true
    }
    fn request_permission(&self, _name: &str) {}
}
