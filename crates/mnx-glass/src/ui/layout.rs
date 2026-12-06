// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Layout: Row / Column / Stack / Padding without manual arithmetic.
//! Immediate mode: describe the children's sizes, get their rects back.
//!
//!   let [header, body, bar] = Flex::column(screen).pad(16.0).gap(8.0)
//!       .split([Size::Fixed(52.0), Size::Fill(1.0), Size::Fixed(62.0)]);

use crate::ui::rect::Rect;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Size {
    /// Exact pixels along the main axis.
    Fixed(f32),
    /// Share of the space left after fixed children, by weight.
    Fill(f32),
    /// Fraction of the whole main axis (0..1).
    Percent(f32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cross {
    Stretch,
    Start,
    Center,
    End,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Main {
    Start,
    Center,
    End,
    /// Equal space between children.
    SpaceBetween,
}

#[derive(Clone, Copy, Debug)]
pub struct Flex {
    area: Rect,
    vertical: bool,
    gap: f32,
    cross: Cross,
    main: Main,
    cross_size: Option<f32>,
}

/// Insets on each side.
#[derive(Clone, Copy, Debug, Default)]
pub struct Insets {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Insets {
    pub fn all(v: f32) -> Self {
        Self { left: v, top: v, right: v, bottom: v }
    }

    pub fn xy(x: f32, y: f32) -> Self {
        Self { left: x, top: y, right: x, bottom: y }
    }

    pub fn apply(self, r: Rect) -> Rect {
        Rect::new(r.x + self.left, r.y + self.top, (r.w - self.left - self.right).max(0.0), (r.h - self.top - self.bottom).max(0.0))
    }
}

impl Flex {
    pub fn column(area: Rect) -> Self {
        Self { area, vertical: true, gap: 0.0, cross: Cross::Stretch, main: Main::Start, cross_size: None }
    }

    pub fn row(area: Rect) -> Self {
        Self { vertical: false, ..Self::column(area) }
    }

    pub fn pad(mut self, v: f32) -> Self {
        self.area = Insets::all(v).apply(self.area);
        self
    }

    pub fn insets(mut self, i: Insets) -> Self {
        self.area = i.apply(self.area);
        self
    }

    pub fn gap(mut self, g: f32) -> Self {
        self.gap = g;
        self
    }

    /// Cross-axis placement; `size` sets children's cross extent when not stretching.
    pub fn cross(mut self, c: Cross, size: Option<f32>) -> Self {
        self.cross = c;
        self.cross_size = size;
        self
    }

    pub fn main(mut self, m: Main) -> Self {
        self.main = m;
        self
    }

    pub fn area(&self) -> Rect {
        self.area
    }

    /// Rects for children of the given sizes, in order.
    pub fn split<const N: usize>(&self, sizes: [Size; N]) -> [Rect; N] {
        let mut out = [Rect::new(0.0, 0.0, 0.0, 0.0); N];
        self.split_into(&sizes, &mut out);
        out
    }

    /// Same as split for a runtime number of children.
    pub fn split_vec(&self, sizes: &[Size]) -> Vec<Rect> {
        let mut out = vec![Rect::new(0.0, 0.0, 0.0, 0.0); sizes.len()];
        self.split_into(sizes, &mut out);
        out
    }

    /// `n` equal children.
    pub fn even(&self, n: usize) -> Vec<Rect> {
        self.split_vec(&vec![Size::Fill(1.0); n])
    }

    fn split_into(&self, sizes: &[Size], out: &mut [Rect]) {
        let a = self.area;
        let (main_len, cross_len) = if self.vertical { (a.h, a.w) } else { (a.w, a.h) };
        let gaps = self.gap * sizes.len().saturating_sub(1) as f32;
        let fixed: f32 = sizes
            .iter()
            .map(|s| match *s {
                Size::Fixed(v) => v,
                Size::Percent(p) => p * main_len,
                Size::Fill(_) => 0.0,
            })
            .sum();
        let weights: f32 = sizes.iter().map(|s| if let Size::Fill(w) = *s { w } else { 0.0 }).sum();
        let free = (main_len - fixed - gaps).max(0.0);
        let lens: Vec<f32> = sizes
            .iter()
            .map(|s| match *s {
                Size::Fixed(v) => v,
                Size::Percent(p) => p * main_len,
                Size::Fill(w) => if weights > 0.0 { free * w / weights } else { 0.0 },
            })
            .collect();
        let used: f32 = lens.iter().sum::<f32>() + gaps;
        let slack = (main_len - used).max(0.0);
        let (mut pos, extra_gap) = match self.main {
            Main::Start => (0.0, 0.0),
            Main::Center => (slack * 0.5, 0.0),
            Main::End => (slack, 0.0),
            Main::SpaceBetween => (0.0, if sizes.len() > 1 { slack / (sizes.len() - 1) as f32 } else { 0.0 }),
        };
        let cs = match self.cross {
            Cross::Stretch => cross_len,
            _ => self.cross_size.unwrap_or(cross_len).min(cross_len),
        };
        let co = match self.cross {
            Cross::Stretch | Cross::Start => 0.0,
            Cross::Center => (cross_len - cs) * 0.5,
            Cross::End => cross_len - cs,
        };
        for (r, len) in out.iter_mut().zip(lens) {
            *r = if self.vertical { Rect::new(a.x + co, a.y + pos, cs, len) } else { Rect::new(a.x + pos, a.y + co, len, cs) };
            pos += len + self.gap + extra_gap;
        }
    }
}

/// Stack: places a child of size (w, h) inside `area` by alignment (0 start .. 1 end).
pub fn stack(area: Rect, w: f32, h: f32, ax: f32, ay: f32) -> Rect {
    Rect::new(area.x + (area.w - w) * ax, area.y + (area.h - h) * ay, w, h)
}

/// Grid of equal cells: `cols` across, square-ish rows of `row_h`, with `gap`.
pub fn grid(area: Rect, cols: usize, row_h: f32, gap: f32, index: usize) -> Rect {
    let w = (area.w - gap * (cols as f32 - 1.0)) / cols as f32;
    let (c, r) = (index % cols, index / cols);
    Rect::new(area.x + c as f32 * (w + gap), area.y + r as f32 * (row_h + gap), w, row_h)
}
