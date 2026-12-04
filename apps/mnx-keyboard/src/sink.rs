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
