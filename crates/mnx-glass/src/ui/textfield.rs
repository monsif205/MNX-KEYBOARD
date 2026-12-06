// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Text field: single or multi line, glass background, caret, placeholder.
//! Tap to focus (raises the soft keyboard), tap elsewhere to leave. Typing,
//! backspace, delete, enter (new line when multi line) and arrow keys edit.

use crate::glass::{GlassMaterial, SceneInput};
use crate::input::{Key, Phase, Touch};
use crate::platform::Platform;
use crate::text::{Align, TextStyle, TextSystem};
use crate::ui::rect::Rect;
use crate::ui::theme::Theme;

pub struct TextField {
    pub text: String,
    pub placeholder: &'static str,
    pub multiline: bool,
    cursor: usize,
    focused: bool,
    down: Option<i32>,
    blink: f32,
}

pub enum FieldEvent {
    None,
    Changed,
    /// Enter on a single line field.
    Submit,
}

impl TextField {
    pub fn new(placeholder: &'static str, multiline: bool) -> Self {
        Self { text: String::new(), placeholder, multiline, cursor: 0, focused: false, down: None, blink: 0.0 }
    }

    pub fn is_focused(&self) -> bool {
        self.focused
    }

    pub fn blur(&mut self, platform: &dyn Platform) {
        self.focused = false;
        platform.show_keyboard(false);
    }

    pub fn update(&mut self, touches: &[Touch], keys: &[Key], rect: Rect, platform: &dyn Platform, dt: f32) -> FieldEvent {
        self.blink += dt;
        for t in touches {
            match t.phase {
                Phase::Down if rect.contains(t.x, t.y) => self.down = Some(t.id),
                Phase::Down => {}
                Phase::Up => {
                    if self.down == Some(t.id) && rect.contains(t.x, t.y) {
                        self.focused = true;
                        self.cursor = self.text.len();
                        self.blink = 0.0;
                        platform.show_keyboard(true);
                    } else if self.focused && !rect.contains(t.x, t.y) {
                        self.blur(platform);
                    }
                    self.down = None;
                }
                Phase::Move => {}
            }
        }
        if !self.focused {
            return FieldEvent::None;
        }
        let mut ev = FieldEvent::None;
        for k in keys {
            self.blink = 0.0;
            match *k {
                Key::Char(c) if !c.is_control() => {
                    self.text.insert(self.cursor, c);
                    self.cursor += c.len_utf8();
                    ev = FieldEvent::Changed;
                }
                Key::Backspace => {
                    if let Some(c) = self.text[..self.cursor].chars().next_back() {
                        self.cursor -= c.len_utf8();
                        self.text.remove(self.cursor);
                        ev = FieldEvent::Changed;
                    }
                }
                Key::Delete if self.cursor < self.text.len() => {
                    self.text.remove(self.cursor);
                    ev = FieldEvent::Changed;
                }
                Key::Enter if self.multiline => {
                    self.text.insert(self.cursor, '\n');
                    self.cursor += 1;
                    ev = FieldEvent::Changed;
                }
                Key::Enter => {
                    ev = FieldEvent::Submit;
                    self.blur(platform);
                }
                Key::Left => self.cursor = self.text[..self.cursor].char_indices().next_back().map_or(0, |(i, _)| i),
                Key::Right => self.cursor = self.text[self.cursor..].chars().next().map_or(self.cursor, |c| self.cursor + c.len_utf8()),
                Key::Home => self.cursor = 0,
                Key::End => self.cursor = self.text.len(),
                _ => {}
            }
        }
        ev
    }

    pub fn draw(&self, scene: &mut SceneInput, rect: Rect, theme: &Theme) {
        let u = theme.u;
        let radius = if self.multiline { 18.0 * u } else { rect.h * 0.5 };
        let m = GlassMaterial { radius, band: radius.min(22.0 * u), border: if self.focused { 0.55 } else { 0.18 }, ..theme.chrome };
        scene.draw().glass(rect, &m);
        let px = 16.0 * u;
        let inner = Rect::new(rect.x + 16.0 * u, rect.y + if self.multiline { 10.0 * u } else { 0.0 }, rect.w - 32.0 * u, rect.h - if self.multiline { 20.0 * u } else { 0.0 });
        let style = TextStyle::new(px, theme.text);
        if self.text.is_empty() {
            let ph = TextStyle { color: theme.text_dim, ..style };
            if self.multiline {
                scene.paragraph(inner, ph, self.placeholder);
            } else {
                scene.label(inner, ph, self.placeholder);
            }
        } else if self.multiline {
            scene.paragraph(inner, style, &self.text);
        } else {
            scene.label(inner, style.align(Align::Start), &self.text);
        }
        if self.focused && (self.blink % 1.0) < 0.55 {
            let (x, y, h) = self.caret(scene, inner, px);
            let w = 2.0 * u;
            scene.draw().solid(Rect::new(x - w * 0.5, y, w, h), w * 0.5, theme.accent);
        }
    }

    /// Caret position (x, top, height) for the current cursor.
    fn caret(&self, scene: &mut SceneInput, inner: Rect, px: f32) -> (f32, f32, f32) {
        let lh = TextSystem::line_height(px);
        let (line_text, row, row_y) = if self.multiline {
            let lines = scene.text.wrap(&self.text, px, inner.w);
            let row = lines.iter().rposition(|r| r.start <= self.cursor).unwrap_or(0);
            let r = lines.get(row).cloned().unwrap_or(0..0);
            (r.start..self.cursor.max(r.start), row, inner.y + row as f32 * lh)
        } else {
            (0..self.cursor, 0, inner.y + (inner.h - lh) * 0.5)
        };
        let _ = row;
        let full_line = if self.multiline {
            let lines = scene.text.wrap(&self.text, px, inner.w);
            lines.iter().rfind(|r| r.start <= self.cursor).cloned().unwrap_or(0..0)
        } else {
            0..self.text.len()
        };
        let rtl = scene.text.is_rtl(&self.text[full_line.clone()]);
        let before = scene.measure(&self.text[line_text], px);
        let x = if rtl {
            let total = scene.measure(self.text[full_line].trim_end(), px);
            inner.x + inner.w - total + (total - before).max(0.0)
        } else {
            inner.x + before
        };
        let x = if rtl && !self.multiline { inner.x + inner.w - before } else { x };
        (x, row_y + lh * 0.12, lh * 0.76)
    }
}
