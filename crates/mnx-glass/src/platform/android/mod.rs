// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Android backend. `window` (a Surface as a Vulkan target) is always built.
//! The NativeActivity runner, input and sensors need the `native-activity`
//! feature: it pulls in android-activity, whose glue requires an `android_main`.

#[cfg(feature = "native-activity")]
pub mod input;
#[cfg(feature = "native-activity")]
pub mod platform;
#[cfg(feature = "native-activity")]
pub mod runner;
#[cfg(feature = "native-activity")]
pub mod sensors;
pub mod window;

#[cfg(feature = "native-activity")]
pub use android_activity::AndroidApp;
#[cfg(feature = "native-activity")]
pub use runner::{run, run_with};
pub use window::AndroidWindow;
