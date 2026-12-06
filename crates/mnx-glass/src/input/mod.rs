// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Platform-neutral input.

pub mod gesture;
pub mod key;
pub mod touch;

pub use gesture::{Gestures, Motion, Tap};
pub use key::Key;
pub use touch::{Phase, Touch};
