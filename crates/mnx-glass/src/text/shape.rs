// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Shaping: bidi reordering into visual runs (Arabic right to left, Latin left
//! to right), font fallback per character, then rustybuzz for joining forms,
//! ligatures and kerning.

use crate::text::fonts::FontSet;
use unicode_bidi::BidiInfo;

#[derive(Clone, Copy)]
pub struct Placed {
    pub face: u8,
    pub glyph: u16,
    /// Pen position in pixels from the line start, baseline-relative y.
    pub x: f32,
    pub y: f32,
}

pub struct Line {
    pub glyphs: Vec<Placed>,
    pub width: f32,
    pub rtl: bool,
}

pub fn shape(fonts: &FontSet, text: &str, px: f32) -> Line {
    let mut glyphs = Vec::new();
    let mut pen = 0.0f32;
    let info = BidiInfo::new(text, None);
    let rtl = info.paragraphs.first().is_some_and(|p| p.level.is_rtl());
    for para in &info.paragraphs {
        let line = para.range.clone();
        let (levels, runs) = info.visual_runs(para, line);
        for run in runs {
            let run_rtl = levels[run.start].is_rtl();
            let s = &text[run.clone()];
            for (face, piece) in split_by_face(fonts, s) {
                pen = shape_piece(fonts, face, piece, run_rtl, px, pen, &mut glyphs);
            }
        }
    }
    Line { glyphs, width: pen, rtl }
}

fn split_by_face<'a>(fonts: &FontSet, s: &'a str) -> Vec<(usize, &'a str)> {
    let mut out: Vec<(usize, &'a str)> = Vec::new();
    let mut start = 0;
    let mut cur: Option<usize> = None;
    for (i, c) in s.char_indices() {
        let f = if c.is_whitespace() { cur.unwrap_or(0) } else { fonts.face_for(c) };
        match cur {
            Some(cf) if cf != f => {
                out.push((cf, &s[start..i]));
                start = i;
                cur = Some(f);
            }
            None => cur = Some(f),
            _ => {}
        }
    }
    if start < s.len() {
        out.push((cur.unwrap_or(0), &s[start..]));
    }
    out
}

fn shape_piece(fonts: &FontSet, face: usize, s: &str, rtl: bool, px: f32, mut pen: f32, out: &mut Vec<Placed>) -> f32 {
    let f = &fonts.faces[face];
    let scale = px / f.units_per_em;
    let mut buf = rustybuzz::UnicodeBuffer::new();
    buf.push_str(s);
    buf.set_direction(if rtl { rustybuzz::Direction::RightToLeft } else { rustybuzz::Direction::LeftToRight });
    buf.guess_segment_properties();
    let shaped = rustybuzz::shape(&f.shaper, &[], buf);
    for (gi, gp) in shaped.glyph_infos().iter().zip(shaped.glyph_positions()) {
        out.push(Placed {
            face: face as u8,
            glyph: gi.glyph_id as u16,
            x: pen + gp.x_offset as f32 * scale,
            y: -(gp.y_offset as f32) * scale,
        });
        pen += gp.x_advance as f32 * scale;
    }
    pen
}
