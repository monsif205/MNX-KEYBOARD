// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Physical motion for UI: springs, jelly deformation, shape morphs, press
//! ripples and tilt-driven light.

pub mod jelly;
pub mod morph;
pub mod ripple;
pub mod spring;
pub mod tilt;

pub use jelly::Jelly;
pub use morph::ShapeMorph;
pub use ripple::Ripple;
pub use spring::Spring;
pub use tilt::Tilt;
