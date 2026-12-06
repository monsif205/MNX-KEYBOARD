// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! What the keyboard asks of the host app (the text field's owner).
//! Android implements `Sink` over the InputConnection; tests record the calls.

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Insert text at the cursor.
    Commit(String),
    /// Delete the character before the cursor (or the selection).
    Backspace,
    /// The Return key: the field's editor action, or a new line.
    Enter,
    /// Hand over to the next installed keyboard (globe held / only one language).
    SwitchIme,
    /// Clipboard / selection command of the text field.
    Menu(Menu),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Menu {
    Copy,
    Paste,
    Cut,
    SelectAll,
}

impl Menu {
    /// android.R.id.* value understood by InputConnection.performContextMenuAction.
    pub fn android_id(self) -> i32 {
        match self {
            Menu::SelectAll => 0x0102_001f,
            Menu::Cut => 0x0102_0020,
            Menu::Copy => 0x0102_0021,
            Menu::Paste => 0x0102_0022,
        }
    }
}

pub trait Sink {
    fn send(&mut self, action: Action);
}

/// Collects actions; used by tests and the headless tool.
#[derive(Default)]
pub struct Recorder {
    pub actions: Vec<Action>,
}

impl Sink for Recorder {
    fn send(&mut self, action: Action) {
        self.actions.push(action);
    }
}
