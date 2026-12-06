// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Converts NativeActivity input into platform-neutral touches, keys and back.

use crate::input::{Key, Phase, Touch};
use android_activity::input::{InputEvent, KeyAction, KeyEvent, KeyMapChar, Keycode, MotionAction, MotionEvent};
use android_activity::{AndroidApp, InputStatus};

#[derive(Default)]
pub struct Drained {
    pub touches: Vec<Touch>,
    pub keys: Vec<Key>,
    pub back: bool,
}

impl Drained {
    pub fn clear(&mut self) {
        self.touches.clear();
        self.keys.clear();
        self.back = false;
    }
}

pub fn drain(app: &AndroidApp, out: &mut Drained) {
    let Ok(mut iter) = app.input_events_iter() else { return };
    while iter.next(|event| match event {
        InputEvent::MotionEvent(m) => {
            push_motion(m, &mut out.touches);
            InputStatus::Handled
        }
        InputEvent::KeyEvent(k) => key(app, k, out),
        _ => InputStatus::Unhandled,
    }) {}
}

fn key(app: &AndroidApp, k: &KeyEvent, out: &mut Drained) -> InputStatus {
    let down = k.action() == KeyAction::Down;
    let named = match k.key_code() {
        Keycode::Back => {
            if k.action() == KeyAction::Up {
                out.back = true;
            }
            return InputStatus::Handled;
        }
        Keycode::Del => Some(Key::Backspace),
        Keycode::ForwardDel => Some(Key::Delete),
        Keycode::Enter | Keycode::NumpadEnter => Some(Key::Enter),
        Keycode::DpadLeft => Some(Key::Left),
        Keycode::DpadRight => Some(Key::Right),
        Keycode::DpadUp => Some(Key::Up),
        Keycode::DpadDown => Some(Key::Down),
        Keycode::MoveHome => Some(Key::Home),
        Keycode::MoveEnd => Some(Key::End),
        _ => None,
    };
    if !down {
        return InputStatus::Handled;
    }
    if let Some(n) = named {
        out.keys.push(n);
        return InputStatus::Handled;
    }
    match app.device_key_character_map(k.device_id()).ok().and_then(|m| m.get(k.key_code(), k.meta_state()).ok()) {
        Some(KeyMapChar::Unicode(c)) | Some(KeyMapChar::CombiningAccent(c)) => {
            out.keys.push(Key::Char(c));
            InputStatus::Handled
        }
        _ => InputStatus::Unhandled,
    }
}

fn push_motion(m: &MotionEvent, out: &mut Vec<Touch>) {
    match m.action() {
        MotionAction::Down | MotionAction::PointerDown => push(m, m.pointer_index(), Phase::Down, out),
        MotionAction::Up | MotionAction::PointerUp => push(m, m.pointer_index(), Phase::Up, out),
        MotionAction::Move => (0..m.pointer_count()).for_each(|i| push(m, i, Phase::Move, out)),
        MotionAction::Cancel => (0..m.pointer_count()).for_each(|i| push(m, i, Phase::Up, out)),
        _ => {}
    }
}

fn push(m: &MotionEvent, index: usize, phase: Phase, out: &mut Vec<Touch>) {
    let p = m.pointer_at_index(index);
    out.push(Touch { id: p.pointer_id(), x: p.x(), y: p.y(), phase });
}
