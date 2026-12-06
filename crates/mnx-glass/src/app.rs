// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! The contract between mnx-glass and an app built on it.

use crate::glass::SceneInput;
use crate::input::{Key, Touch};
use crate::platform::Platform;
use crate::stats::Stats;

pub struct FrameInput<'a> {
    pub touches: &'a [Touch],
    /// Seconds since the previous frame.
    pub dt: f32,
    /// Seconds since start.
    pub time: f32,
    pub width: u32,
    pub height: u32,
    pub stats: &'a Stats,
    /// Keys typed this frame (soft or hardware keyboard).
    pub keys: &'a [Key],
    pub platform: &'a dyn Platform,
}

pub trait GlassApp {
    /// Fill `scene` (draw list, uniforms, blur depth) for this frame. The list arrives cleared.
    fn frame(&mut self, input: &FrameInput, scene: &mut SceneInput);

    /// False once nothing moves: the loop then sleeps until input arrives,
    /// so a still screen costs no GPU and no battery.
    fn animating(&self) -> bool {
        true
    }

    /// Back was pressed. Return true if the app handled it (closed a sheet,
    /// popped a page); false lets the system leave the app.
    fn back(&mut self) -> bool {
        false
    }
}
