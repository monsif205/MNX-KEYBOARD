//! MNX Keyboard: iOS-style liquid-glass system keyboard on mnx-glass.

pub mod app;
pub mod board;
pub mod geometry;
pub mod layout;
pub mod palette;
pub mod sink;

pub use app::KeyboardApp;

#[cfg(target_os = "android")]
pub mod android;
