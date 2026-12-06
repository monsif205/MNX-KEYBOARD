// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Button: reports a tap when a touch goes down and up inside the same rect.

use crate::input::{Phase, Touch};
use crate::ui::rect::Rect;

#[derive(Default)]
pub struct Button {
    pressed: Option<i32>,
}

impl Button {
    pub fn is_pressed(&self) -> bool {
        self.pressed.is_some()
    }

    /// Returns true on the frame the tap completes.
    pub fn update(&mut self, touches: &[Touch], rect: Rect) -> bool {
        let mut tapped = false;
        for t in touches {
            match t.phase {
                Phase::Down if self.pressed.is_none() && rect.contains(t.x, t.y) => self.pressed = Some(t.id),
                Phase::Up if self.pressed == Some(t.id) => {
                    tapped = rect.contains(t.x, t.y);
                    self.pressed = None;
                }
                _ => {}
            }
        }
        tapped
    }
}
