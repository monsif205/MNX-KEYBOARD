//! Android NativeActivity backend.

pub mod input;
pub mod platform;
pub mod runner;
pub mod sensors;
pub mod window;

pub use android_activity::AndroidApp;
pub use runner::{run, run_with};
pub use window::AndroidWindow;
