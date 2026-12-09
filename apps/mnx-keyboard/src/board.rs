// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Keyboard logic with no graphics: layer, language, shift, double-space,
//! auto-capital and key repeat. `press` returns nothing; actions go to the sink.

use crate::layout::{Kind, Lang, Layer};
use crate::sink::{Action, Sink};

/// Seconds a finger must stay on Backspace before it repeats, and the repeat gap.
const REPEAT_DELAY: f32 = 0.42;
const REPEAT_GAP: f32 = 0.055;
const REPEAT_FAST_GAP: f32 = 0.03;
/// Two taps on Shift within this many seconds lock capitals.
const DOUBLE_TAP: f32 = 0.35;
/// Two spaces within this many seconds become ". ".
const DOUBLE_SPACE: f32 = 0.6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shift {
    Off,
    Once,
    Caps,
}

/// What the Return key does in the current field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Enter {
    NewLine,
    Go,
    Search,
    Send,
    Next,
    Done,
}

pub struct Board {
    pub lang: Lang,
    pub layer: Layer,
    pub shift: Shift,
    pub enter: Enter,
    /// Capitalise the first letter of a sentence.
    pub auto_caps: bool,
    clock: f32,
    last_shift_tap: f32,
    last_space: f32,
    /// Text typed just before, to decide sentence ends.
    prev_char: Option<char>,
    repeat_at: Option<f32>,
    repeat_count: u32,
    /// Letters typed since the last space or punctuation (shown in the bar above the keys).
    pub word: String,
    /// The emoji panel is open (set by the Emoji key, cleared by the panel).
    pub emoji: bool,
    /// The word typed before it (lower case), for next-word prediction.
    pub prev_word: String,
    /// The one before that (for triples).
    pub prev2_word: String,
    /// The word being finished was picked from the bar.
    picked: bool,
    pub pred: crate::predict::Predictor,
    /// Languages the globe key cycles through.
    pub langs: Vec<Lang>,
    /// The field in front: password-like fields are never learned from.
    pub field: crate::field::Field,
}

impl Default for Board {
    fn default() -> Self {
        Self {
            lang: Lang::En,
            layer: Layer::Letters,
            shift: Shift::Off,
            enter: Enter::NewLine,
            auto_caps: true,
            clock: 0.0,
            last_shift_tap: -10.0,
            last_space: -10.0,
            prev_char: None,
            repeat_at: None,
            repeat_count: 0,
            word: String::new(),
            emoji: false,
            prev_word: String::new(),
            prev2_word: String::new(),
            picked: false,
            pred: crate::predict::Predictor::new(),
            langs: vec![Lang::En, Lang::Ar],
            field: crate::field::Field::default(),
        }
    }
}

impl Board {
    pub fn shifted(&self) -> bool {
        self.shift != Shift::Off
    }

    /// A new text field got the keyboard. `wants_caps`: it asked for a capital first (sentence start).
    pub fn start_input(&mut self, enter: Enter, wants_caps: bool, field: crate::field::Field) {
        use crate::field::Pad;
        self.enter = enter;
        self.field = field;
        self.layer = match field.pad {
            Pad::Text => Layer::Letters,
            Pad::Number => Layer::NumPad,
            Pad::Phone => Layer::PhonePad,
            Pad::Date => Layer::DatePad,
        };
        self.shift = if wants_caps && self.auto_caps && !self.lang.is_arabic() && !field.private { Shift::Once } else { Shift::Off };
        self.emoji = false;
        self.prev_char = None;
        self.repeat_at = None;
        self.word.clear();
        self.prev_word.clear();
        self.prev2_word.clear();
        self.pred.save();
    }

    /// Clipboard / selection command from the bar.
    pub fn menu(&mut self, m: crate::sink::Menu, out: &mut dyn Sink) {
        out.send(Action::Menu(m));
        self.word.clear();
        self.prev_char = None;
    }

    /// The last two finished words, "p2 p1" (or just "p1").
    pub fn ctx(&self) -> String {
        if self.prev2_word.is_empty() {
            self.prev_word.clone()
        } else {
            format!("{} {}", self.prev2_word, self.prev_word)
        }
    }

    /// A word ended (space, enter, punctuation): learn it and remember it as the previous word.
    fn finish_word(&mut self) {
        if self.field.no_predict() {
            self.word.clear();
            return;
        }
        if !self.word.is_empty() {
            let ctx = self.ctx();
            if self.picked {
                self.pred.accepted(&ctx, &self.word);
            } else {
                self.pred.learn(&ctx, &self.word);
            }
            self.picked = false;
            self.prev2_word = std::mem::take(&mut self.prev_word);
            self.prev_word = self.word.to_lowercase();
            self.word.clear();
        }
    }

    /// A suggestion from the bar replaces the word being typed and adds a space.
    pub fn accept(&mut self, suggestion: &str, out: &mut dyn Sink) {
        let typed = self.word.chars().count();
        for _ in 0..typed {
            out.send(Action::Backspace);
        }
        let mut text = suggestion.to_string();
        if self.word.chars().next().is_some_and(|c| c.is_uppercase()) {
            let mut cs = text.chars();
            if let Some(f) = cs.next() {
                text = f.to_uppercase().chain(cs).collect();
            }
        }
        out.send(Action::Commit(format!("{text} ")));
        self.word = text;
        self.picked = true;
        self.finish_word();
        self.prev_char = Some(' ');
    }

    /// An alternate character picked from the long-press popup.
    pub fn commit_alt(&mut self, text: &str, out: &mut dyn Sink) {
        out.send(Action::Commit(text.to_string()));
        self.after_text(text);
        if self.shift == Shift::Once {
            self.shift = Shift::Off;
        }
    }

    /// Advances the clock; returns true if a repeat fired (the caller wants a redraw).
    pub fn tick(&mut self, dt: f32, backspace_held: bool, out: &mut dyn Sink) -> bool {
        self.clock += dt;
        if !backspace_held {
            self.repeat_at = None;
            self.repeat_count = 0;
            return false;
        }
        let due = *self.repeat_at.get_or_insert(self.clock + REPEAT_DELAY);
        let mut fired = false;
        let mut at = due;
        while self.clock >= at {
            out.send(Action::Backspace);
            self.word.pop();
            self.repeat_count += 1;
            at += if self.repeat_count > 12 { REPEAT_FAST_GAP } else { REPEAT_GAP };
            fired = true;
        }
        self.repeat_at = Some(at);
        fired
    }

    /// A key went down that acts at once (Backspace starts its repeat clock).
    pub fn down(&mut self, kind: Kind, out: &mut dyn Sink) {
        if kind == Kind::Backspace {
            out.send(Action::Backspace);
            self.prev_char = None;
            self.word.pop();
            self.repeat_at = Some(self.clock + REPEAT_DELAY);
            self.repeat_count = 0;
        }
    }

    /// Kinds that act when touched, not when lifted.
    pub fn acts_on_down(kind: Kind) -> bool {
        matches!(kind, Kind::Backspace | Kind::Shift | Kind::Symbols | Kind::MoreSymbols)
    }

    /// The finger lifted on `kind` (or touched it, for `acts_on_down` kinds).
    pub fn press(&mut self, kind: Kind, out: &mut dyn Sink) {
        match kind {
            Kind::Char(normal, shifted) => {
                let text = if self.shifted() && self.layer == Layer::Letters { shifted } else { normal };
                out.send(Action::Commit(text.to_string()));
                self.after_text(text);
                if self.shift == Shift::Once {
                    self.shift = Shift::Off;
                }
            }
            Kind::Space => {
                self.finish_word();
                if self.clock - self.last_space < DOUBLE_SPACE && self.prev_char == Some(' ') && !self.lang.is_arabic() && !self.field.no_predict() {
                    // ". " replaces the two spaces
                    out.send(Action::Backspace);
                    out.send(Action::Commit(". ".into()));
                    self.last_space = -10.0;
                    self.prev_char = Some(' ');
                    if self.auto_caps && self.shift == Shift::Off {
                        self.shift = Shift::Once;
                    }
                } else {
                    out.send(Action::Commit(" ".into()));
                    self.last_space = self.clock;
                    self.prev_char = Some(' ');
                }
            }
            Kind::Enter => {
                self.finish_word();
                self.prev_word.clear();
        self.prev2_word.clear();
                out.send(Action::Enter);
                self.prev_char = None;
                if self.enter == Enter::NewLine && self.auto_caps && !self.lang.is_arabic() {
                    self.shift = Shift::Once;
                }
            }
            Kind::Backspace => {}
            Kind::Shift => {
                if self.layer != Layer::Letters {
                    return;
                }
                self.shift = match self.shift {
                    Shift::Off => Shift::Once,
                    Shift::Once if self.clock - self.last_shift_tap < DOUBLE_TAP => Shift::Caps,
                    Shift::Once | Shift::Caps => Shift::Off,
                };
                self.last_shift_tap = self.clock;
            }
            Kind::Symbols => {
                if matches!(self.layer, Layer::NumPad | Layer::PhonePad | Layer::DatePad) {
                    return;
                }
                self.layer = if self.layer == Layer::Letters { Layer::Symbols } else { Layer::Letters };
            }
            Kind::MoreSymbols => {
                self.layer = if self.layer == Layer::Symbols { Layer::MoreSymbols } else { Layer::Symbols };
            }
            Kind::Emoji => {
                self.emoji = true;
            }
            Kind::Globe => {
                self.word.clear();
                if matches!(self.layer, Layer::NumPad | Layer::PhonePad | Layer::DatePad) {
                    return;
                }
                if self.langs.len() > 1 {
                    let i = self.langs.iter().position(|&l| l == self.lang).unwrap_or(0);
                    self.lang = self.langs[(i + 1) % self.langs.len()];
                    self.layer = Layer::Letters;
                    self.shift = Shift::Off;
                } else {
                    out.send(Action::SwitchIme);
                }
            }
        }
    }

    fn after_text(&mut self, text: &str) {
        let last = text.chars().last();
        // a capital after a sentence end is set when the space follows
        if self.auto_caps && !self.lang.is_arabic() && last == Some(' ') {
            if matches!(self.prev_char, Some('.' | '!' | '?')) && self.shift == Shift::Off {
                self.shift = Shift::Once;
            }
        }
        self.prev_char = last;
        if !self.field.no_predict() && text.chars().all(|c| c.is_alphabetic() || ('\u{064B}'..='\u{0652}').contains(&c)) && self.layer == Layer::Letters {
            self.word.push_str(text);
        } else {
            self.finish_word();
        }
        // symbols layers return to letters after a letter-like key, like iOS after a space
        if self.layer == Layer::Symbols && last == Some(' ') {
            self.layer = Layer::Letters;
        }
    }

    /// Label shown on a key.
    pub fn label(&self, kind: Kind) -> String {
        match kind {
            Kind::Char(n, s) => {
                let t = if self.shifted() && self.layer == Layer::Letters { s } else { n };
                // a lone combining mark needs a tatweel to be seen
                if t.chars().count() == 1 && t.chars().next().is_some_and(|c| ('\u{064B}'..='\u{0652}').contains(&c) || c == '\u{0670}') {
                    format!("\u{0640}{t}")
                } else {
                    t.to_string()
                }
            }
            Kind::Symbols => if self.layer == Layer::Letters { if self.lang.is_arabic() { "١٢٣" } else { "123" } } else if self.lang.is_arabic() { "أبج" } else { "ABC" }.into(),
            Kind::MoreSymbols => if self.layer == Layer::Symbols { if self.lang.is_arabic() { "#+=" } else { "#+=" } } else if self.lang.is_arabic() { "١٢٣" } else { "123" }.into(),
            Kind::Space => if self.lang.is_arabic() { "العربية" } else { "English" }.into(),
            Kind::Enter => self.enter_label().into(),
            Kind::Shift | Kind::Backspace | Kind::Globe | Kind::Emoji => String::new(),
        }
    }

    fn enter_label(&self) -> &'static str {
        let ar = self.lang.is_arabic();
        match (self.enter, ar) {
            (Enter::NewLine, false) => "return",
            (Enter::NewLine, true) => "إدخال",
            (Enter::Go, false) => "go",
            (Enter::Go, true) => "اذهب",
            (Enter::Search, false) => "search",
            (Enter::Search, true) => "بحث",
            (Enter::Send, false) => "send",
            (Enter::Send, true) => "إرسال",
            (Enter::Next, false) => "next",
            (Enter::Next, true) => "التالي",
            (Enter::Done, false) => "done",
            (Enter::Done, true) => "تم",
        }
    }
}
