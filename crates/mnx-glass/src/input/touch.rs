// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Touch points in physical pixels.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Down,
    Move,
    Up,
}

#[derive(Clone, Copy, Debug)]
pub struct Touch {
    pub id: i32,
    pub x: f32,
    pub y: f32,
    pub phase: Phase,
}
