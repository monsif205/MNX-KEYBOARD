// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Built-in vector icons, drawn as SDF strokes by the UI shader.

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Home = 0,
    Grid = 1,
    Search = 2,
    Sliders = 3,
    Person = 4,
    Plus = 5,
    Drop = 6,
    Dot = 7,
    Shift = 8,
    Backspace = 9,
    Globe = 10,
    ShiftOn = 11,
    CapsLock = 12,
    Smile = 13,
    Clipboard = 14,
    Arrow = 15,
    Play = 16,
    Pause = 17,
    Bell = 18,
    Bars = 19,
    Video = 20,
}
