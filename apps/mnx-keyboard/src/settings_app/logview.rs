// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! The log as a tidy list: time on the left, a small level dot, then the message with the
//! long module path cut to its last name. Errors and warnings get a warm tint, nothing else
//! is coloured. Wrapping is done once per width and kept.

use super::*;
use std::ops::Range;

pub(super) struct Entry {
    /// "HH:MM:SS" (empty for headings).
    time: String,
    /// 0 debug, 1 info, 2 warning, 3 error.
    pub(super) level: u8,
    text: String,
    lines: Vec<Range<usize>>,
}

/// Splits the raw log into entries; lines that do not start with a time belong to the one before.
pub(super) fn parse(raw: &str) -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    for line in raw.lines() {
        let b = line.as_bytes();
        let timed = b.len() > 13 && b[2] == b':' && b[5] == b':' && b[8] == b'.';
        if timed {
            let (time, rest) = (&line[..8], line[12..].trim_start());
            let (lvl, rest) = rest.split_once(' ').unwrap_or((rest, ""));
            let rest = rest.trim_start();
            let (target, msg) = rest.split_once(": ").unwrap_or(("", rest));
            let short = target.rsplit("::").next().unwrap_or(target);
            let level = match lvl {
                "ERROR" => 3,
                "WARN" => 2,
                "DEBUG" | "TRACE" => 0,
                _ => 1,
            };
            let text = if short.is_empty() { msg.to_string() } else { format!("{short}  {msg}") };
            out.push(Entry { time: time.to_string(), level, text, lines: Vec::new() });
        } else if line.starts_with("==") {
            let level = if line.contains("CRASH") { 3 } else { 1 };
            out.push(Entry { time: String::new(), level, text: line.trim_matches('=').trim().to_uppercase(), lines: Vec::new() });
        } else if let Some(last) = out.last_mut() {
            last.text.push('\n');
            last.text.push_str(line);
        }
    }
    out
}

impl SettingsApp {
    /// Draws the entries in one card starting at `y`; returns the y after it.
    pub(super) fn log_list(&mut self, cx: &mut Ctx, pad: f32, cw: f32, y: f32) -> f32 {
        let u = cx.u;
        let text = cx.pal.text;
        let dim = cx.dim();
        let px = 11.0 * u;
        let lh = TextSystem::line_height(px);
        let col_t = 14.0 * u;
        let col_m = 84.0 * u;
        let inner = cw - col_m - 14.0 * u;
        let key = inner as u32;
        if self.log_key != key {
            self.log_key = key;
            for e in &mut self.log_entries {
                e.lines = cx.scene.text.wrap(&e.text, px, inner);
            }
        }
        let vpad = 8.0 * u;
        let total: f32 = self.log_entries.iter().map(|e| e.lines.len().max(1) as f32 * lh + vpad * 2.0).sum::<f32>() + 8.0 * u;
        cx.card_r(Rect::new(pad, y, cw, total), 18.0);
        let hair = (0.6 * u).max(1.0);
        let mut ey = y + 4.0 * u;
        for (i, e) in self.log_entries.iter().enumerate() {
            let h = e.lines.len().max(1) as f32 * lh + vpad * 2.0;
            let sy = ey - cx.off;
            if sy + h >= 0.0 && sy <= cx.view.h {
                let tint = match e.level {
                    3 => [0.93, 0.45, 0.42, 1.0],
                    2 => [0.92, 0.74, 0.42, 1.0],
                    0 => [dim[0], dim[1], dim[2], dim[3] * 0.7],
                    _ => [text[0], text[1], text[2], 0.9],
                };
                cx.text(Rect::new(pad + col_t, ey + vpad, 64.0 * u, lh), 10.0, dim, Align::Left, &e.time);
                if e.level >= 2 {
                    let d = cx.screen(Rect::new(pad + col_m - 12.0 * u, ey + vpad + lh * 0.5 - 2.5 * u, 5.0 * u, 5.0 * u));
                    cx.scene.list.solid(d, 2.5 * u, tint);
                }
                for (j, r) in e.lines.iter().enumerate() {
                    let line = e.text.get(r.clone()).unwrap_or("").trim_end();
                    cx.text(Rect::new(pad + col_m, ey + vpad + j as f32 * lh, inner, lh), 11.0, tint, Align::Left, line);
                }
                if i + 1 < self.log_entries.len() {
                    let l = cx.screen(Rect::new(pad + col_m, ey + h - hair, cw - col_m - 14.0 * u, hair));
                    cx.scene.list.solid(l, 0.0, [text[0], text[1], text[2], 0.07]);
                }
            }
            ey += h;
        }
        y + total
    }
}
