// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Platform glue. Android is the only target; `ops` is the neutral contract.

pub mod jni_ops;
pub mod ops;

#[cfg(target_os = "android")]
pub mod android;

pub use ops::{Haptic, NullPlatform, Platform};
