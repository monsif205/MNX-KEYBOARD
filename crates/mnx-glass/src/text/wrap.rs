// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Word wrapping: breaks text into lines that fit a width. Paragraphs split
//! on '\n'; lines break at spaces, and a word longer than the width breaks
//! between characters. Returns byte ranges so callers can map a cursor.

use crate::text::fonts::FontSet;
use crate::text::shape;
use std::ops::Range;

pub fn wrap(fonts: &FontSet, text: &str, px: f32, width: f32) -> Vec<Range<usize>> {
    let mut lines = Vec::new();
    let mut para_start = 0;
    for para in text.split('\n') {
        wrap_para(fonts, text, para_start, para, px, width, &mut lines);
        para_start += para.len() + 1;
    }
    lines
}

fn w(fonts: &FontSet, s: &str, px: f32) -> f32 {
    shape::shape(fonts, s, px).width
}

fn wrap_para(fonts: &FontSet, full: &str, base: usize, para: &str, px: f32, width: f32, out: &mut Vec<Range<usize>>) {
    if para.is_empty() {
        out.push(base..base);
        return;
    }
    let mut line_start = 0;
    let mut last_break: Option<usize> = None;
    let mut i = 0;
    while i < para.len() {
        let c = para[i..].chars().next().unwrap_or(' ');
        let next = i + c.len_utf8();
        if c == ' ' {
            last_break = Some(next);
        }
        if w(fonts, para[line_start..next].trim_end(), px) > width && next - line_start > c.len_utf8() {
            let cut = match last_break {
                Some(b) if b > line_start => b,
                _ => i,
            };
            out.push(base + line_start..base + cut);
            line_start = cut;
            last_break = None;
            i = cut;
            continue;
        }
        i = next;
    }
    out.push(base + line_start..base + para.len());
    let _ = full;
}
