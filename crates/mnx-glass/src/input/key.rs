// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Keyboard input, platform neutral.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Backspace,
    Delete,
    Enter,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
}
