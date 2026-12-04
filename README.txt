MNX-GLASS
Full-Rust Vulkan liquid glass UI library for the MNX Android ecosystem.
Target: Android 15+ (API 35), arm64. No Java, no Play Services, no WebView.

BUILD
  Push to GitHub: the "android" workflow builds the demo APK and uploads it
  as the artifact "mnx-glass-demo".

LOCAL (needs Android SDK + NDK)
  rustup target add aarch64-linux-android
  cargo install cargo-apk
  cargo apk build --release -p glass-demo

LAYOUT
  crates/mnx-glass   the library
  apps/glass-demo    on-device test app
  journal/decisions  design decisions, one file per step
