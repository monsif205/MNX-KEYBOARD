// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! The emoji panel: a horizontally scrolling grid (4 rows) with a category bar below.
//! Pictures come from the system (Platform::emoji_bitmap), are put in the atlas on first
//! use and forgotten when the atlas band restarts, so memory stays flat: only emoji that
//! were on screen are ever drawn. Recents are kept in a small file.

use crate::board::Board;
use crate::emoji_data::CATEGORIES;
use crate::geometry::Geo;
use crate::palette::Palette;
use crate::sink::Sink;
use mnx_glass::glass::atlas::Uv;
use mnx_glass::glass::SceneInput;
use mnx_glass::input::Phase;
use mnx_glass::platform::{Haptic, Platform};
use mnx_glass::text::{Align, TextStyle};
use mnx_glass::ui::{Icon, Rect};
use std::collections::HashMap;
use std::path::PathBuf;

const ROWS: usize = 4;
const RECENT_MAX: usize = 32;

struct Drag {
    id: i32,
    start: (f32, f32),
    last_x: f32,
    moved: bool,
}

#[derive(Default)]
pub struct EmojiPanel {
    pub scroll: f32,
    vel: f32,
    target: Option<f32>,
    drag: Option<Drag>,
    /// Pointer id holding the delete key.
    bs: Option<i32>,
    recents: Vec<String>,
    cache: HashMap<String, Option<Uv>>,
    epoch: (u64, u32),
    loaded: bool,
    path: Option<PathBuf>,
}

/// Columns each category takes and the x where it starts, for cell size `cell`.
/// Every category starts on a fresh page (`page` wide), so Recent and the others never share a screen.
fn layout(recents: usize, cell: f32, page: f32) -> Vec<(usize, f32, usize)> {
    // (category index (usize::MAX = recents), start x, items)
    let mut v = Vec::new();
    let mut x = 0.0;
    if recents > 0 {
        v.push((usize::MAX, x, recents));
        x = ((x + recents.div_ceil(ROWS) as f32 * cell) / page).ceil() * page;
    }
    for (i, c) in CATEGORIES.iter().enumerate() {
        let n = c.items.split_whitespace().count();
        v.push((i, x, n));
        x = ((x + n.div_ceil(ROWS) as f32 * cell) / page).ceil() * page;
    }
    v
}

impl EmojiPanel {
    pub fn load(&mut self, dir: Option<PathBuf>) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        if let Some(d) = dir {
            let p = d.join("recent_emoji.txt");
            if let Ok(t) = std::fs::read_to_string(&p) {
                self.recents = t.split_whitespace().take(RECENT_MAX).map(str::to_string).collect();
            }
            self.path = Some(p);
        }
    }

    pub fn open(&mut self) {
        self.scroll = 0.0;
        self.vel = 0.0;
        self.target = None;
        self.drag = None;
        self.bs = None;
    }

    pub fn animating(&self) -> bool {
        self.drag.is_some() || self.vel.abs() > 1.0 || self.target.is_some() || self.bs.is_some()
    }

    /// Atlas rectangle of the picture of `text`, made on first use.
    fn uv(&mut self, scene: &mut SceneInput, platform: &dyn Platform, text: &str, px: u32) -> Option<Uv> {
        // pictures stay valid only for the atlas that holds them and until its glyph band restarts
        if self.epoch != (scene.atlas.id, scene.atlas.epoch) {
            self.epoch = (scene.atlas.id, scene.atlas.epoch);
            self.cache.clear();
        }
        if let Some(u) = self.cache.get(text) {
            return *u;
        }
        let uv = (|| {
            let rgba = platform.emoji_bitmap(text, px)?;
            if rgba.len() != (px * px * 4) as usize {
                return None;
            }
            // one transparent pixel all round: the atlas may hold older pictures or text there,
            // and linear sampling at the edge would draw them as thin lines between emoji
            let n = px as usize;
            let side = n + 2;
            let (x, y) = scene.atlas.alloc_glyph(side as u32, side as u32)?;
            let mut padded = vec![0u8; side * side * 4];
            for row in 0..n {
                let from = row * n * 4;
                let to = ((row + 1) * side + 1) * 4;
                padded[to..to + n * 4].copy_from_slice(&rgba[from..from + n * 4]);
            }
            scene.atlas.queue(x, y, side as u32, side as u32, padded);
            let mut uv = scene.atlas.uv(x + 1, y + 1, px, px);
            // stay half a texel inside the picture
            let half = 0.5 / scene.atlas.size() as f32;
            uv = [uv[0] + half, uv[1] + half, uv[2] - half, uv[3] - half];
            Some(uv)
        })();
        // a full band is retried after the text cache restarts it
        if uv.is_some() || !scene.atlas.glyphs_full {
            self.cache.insert(text.to_string(), uv);
        }
        uv
    }

    /// One emoji drawn into `r` (used by the key on the letter layer too).
    pub fn draw_one(&mut self, scene: &mut SceneInput, platform: &dyn Platform, text: &str, r: Rect, px: u32) {
        if let Some(uv) = self.uv(scene, platform, text, px) {
            scene.list.image(r, 0.0, uv, false, [1.0, 1.0, 1.0, 1.0]);
        }
    }

    fn items(&self, cat: usize) -> Vec<&str> {
        if cat == usize::MAX {
            self.recents.iter().map(String::as_str).collect()
        } else {
            CATEGORIES[cat].items.split_whitespace().collect()
        }
    }

    fn remember(&mut self, e: &str) {
        self.recents.retain(|r| r != e);
        self.recents.insert(0, e.to_string());
        self.recents.truncate(RECENT_MAX);
        if let Some(p) = &self.path {
            let _ = std::fs::write(p, self.recents.join(" "));
        }
    }

    fn bar_slots(geo: &Geo, w: f32) -> (Rect, Vec<Rect>, Rect) {
        let side = 3.0 * geo.u;
        let weights: Vec<f32> = std::iter::once(1.6).chain(CATEGORIES.iter().map(|_| 1.0)).chain(std::iter::once(1.6)).collect();
        let total: f32 = weights.iter().sum();
        let unit = (w - 2.0 * side) / total;
        let mut x = side;
        let mut rects = Vec::new();
        for wt in &weights {
            rects.push(Rect::new(x, geo.bar_y, wt * unit, geo.key_h));
            x += wt * unit;
        }
        let abc = rects[0];
        let back = *rects.last().unwrap_or(&abc);
        let cats = rects[1..rects.len() - 1].to_vec();
        (abc, cats, back)
    }

    fn grid(geo: &Geo) -> (f32, f32, f32) {
        // (top, height, cell)
        let top = geo.strip;
        let h = (geo.bar_y - 6.0 * geo.u) - top;
        (top, h, h / ROWS as f32)
    }

    /// Touches while the panel is open. Returns true when the panel should close.
    pub fn touches(&mut self, input: &mnx_glass::app::FrameInput, geo: &Geo, board: &mut Board, sink: &mut dyn Sink) -> bool {
        let (gtop, gh, cell) = Self::grid(geo);
        let (abc, cats, back) = Self::bar_slots(geo, input.width as f32);
        let mut close = false;
        for t in input.touches {
            match t.phase {
                Phase::Down => {
                    let (x, y) = (t.x, t.y);
                    if y >= geo.bar_y - 4.0 * geo.u {
                        input.platform.haptic(Haptic::Tap);
                        if x >= back.x {
                            board.down(crate::layout::Kind::Backspace, sink);
                            self.bs = Some(t.id);
                        } else if x < abc.x + abc.w {
                            close = true;
                        } else if let Some(i) = cats.iter().position(|c| x < c.x + c.w) {
                            let lay = layout(self.recents.len(), cell, input.width as f32);
                            let want = if self.recents.is_empty() { i } else { i + 1 };
                            if let Some(e) = lay.get(want) {
                                self.target = Some(e.1);
                                self.vel = 0.0;
                            }
                        }
                    } else if y >= gtop && y <= gtop + gh {
                        self.drag = Some(Drag { id: t.id, start: (x, y), last_x: x, moved: false });
                        self.target = None;
                        self.vel = 0.0;
                    }
                }
                Phase::Move => {
                    if let Some(d) = &mut self.drag {
                        if d.id == t.id {
                            let dx = t.x - d.last_x;
                            d.last_x = t.x;
                            self.scroll -= dx;
                            self.vel = -dx / input.dt.max(0.004);
                            if (t.x - d.start.0).abs() > 8.0 * geo.u {
                                d.moved = true;
                            }
                        }
                    }
                }
                Phase::Up => {
                    if self.bs == Some(t.id) {
                        self.bs = None;
                    }
                    if let Some(d) = self.drag.take() {
                        if d.id == t.id {
                            if d.moved {
                                // settle on the nearest page
                                let w = input.width as f32;
                                self.target = Some(((self.scroll + self.vel * 0.15) / w).round() * w);
                                self.vel = 0.0;
                            }
                            if !d.moved {
                                self.vel = 0.0;
                                if let Some(e) = self.hit(d.start, gtop, cell, input.width as f32) {
                                    input.platform.haptic(Haptic::Tap);
                                    board.commit_alt(&e, sink);
                                    self.remember(&e);
                                }
                            }
                        } else {
                            self.drag = Some(d);
                        }
                    }
                }
            }
        }
        board.tick(input.dt, self.bs.is_some(), sink);
        close
    }

    fn hit(&self, at: (f32, f32), gtop: f32, cell: f32, page: f32) -> Option<String> {
        let wx = at.0 + self.scroll;
        let row = (((at.1 - gtop) / cell).floor() as i32).clamp(0, ROWS as i32 - 1) as usize;
        for (cat, x0, n) in layout(self.recents.len(), cell, page) {
            let col = ((wx - x0) / cell).floor();
            if col >= 0.0 && (col as usize) < n.div_ceil(ROWS) {
                let idx = col as usize * ROWS + row;
                return self.items(cat).get(idx).map(|s| s.to_string());
            }
        }
        None
    }

    pub fn draw(&mut self, scene: &mut SceneInput, platform: &dyn Platform, pal: &Palette, geo: &Geo, w: f32, dt: f32, ar: bool) {
        let u = geo.u;
        let (gtop, gh, cell) = Self::grid(geo);
        let lay = layout(self.recents.len(), cell, w);
        let end = lay.last().map(|l| ((l.1 + l.2.div_ceil(ROWS) as f32 * cell) / w).ceil() * w).unwrap_or(0.0);
        let max_scroll = (end - w).max(0.0);
        // momentum and jumps
        if self.drag.is_none() {
            if let Some(t) = self.target {
                let t = t.clamp(0.0, max_scroll);
                self.scroll += (t - self.scroll) * (1.0 - (-14.0 * dt).exp());
                if (t - self.scroll).abs() < 0.5 {
                    self.scroll = t;
                    self.target = None;
                }
            } else {
                self.scroll += self.vel * dt;
                self.vel *= (-4.0 * dt).exp();
                if self.vel.abs() < 1.0 {
                    self.vel = 0.0;
                }
            }
        }
        self.scroll = self.scroll.clamp(0.0, max_scroll);

        let px = ((cell * 0.78) as u32).clamp(24, 64);
        let size = cell * 0.82;
        // current category = last one that started before the middle of the screen
        let mid = self.scroll + w * 0.35;
        let cur = lay.iter().rposition(|l| l.1 <= mid).unwrap_or(0);

        // title in the strip
        if let Some(&(cat, _, _)) = lay.get(cur) {
            let name = if cat == usize::MAX { if ar { "الأخيرة" } else { "Recent" } } else if ar { CATEGORIES[cat].name_ar } else { CATEGORIES[cat].name };
            let ink = [pal.text[0], pal.text[1], pal.text[2], 0.7];
            scene.label(Rect::new(0.0, 3.0 * u, w, geo.strip - 6.0 * u), TextStyle::new(14.0 * u, ink).align(Align::Center), name);
        }

        // grid, only the columns that are on screen
        scene.list.push_clip(Rect::new(0.0, gtop, w, gh));
        for &(cat, x0, n) in &lay {
            let cols = n.div_ceil(ROWS);
            let first = (((self.scroll - x0) / cell).floor() as i32 - 1).max(0) as usize;
            let last = ((((self.scroll + w) - x0) / cell).ceil() as i32 + 1).max(0) as usize;
            if x0 + cols as f32 * cell < self.scroll || x0 > self.scroll + w {
                continue;
            }
            let items: Vec<String> = self.items(cat).iter().map(|s| s.to_string()).collect();
            for col in first..last.min(cols) {
                for row in 0..ROWS {
                    let Some(e) = items.get(col * ROWS + row) else { continue };
                    let x = x0 + col as f32 * cell - self.scroll + (cell - size) * 0.5;
                    let y = gtop + row as f32 * cell + (cell - size) * 0.5;
                    self.draw_one(scene, platform, e, Rect::new(x, y, size, size), px);
                }
            }
        }
        scene.list.pop_clip();

        // bar
        let (abc, cats, back) = Self::bar_slots(geo, w);
        let key = |scene: &mut SceneInput, r: Rect| scene.list.glass(r, &pal.key_glass(r.h, pal.function));
        key(scene, abc);
        scene.label(abc, TextStyle::new(15.0 * u, pal.text).align(Align::Center), if ar { "أبج" } else { "ABC" });
        key(scene, back);
        let s = back.h * 0.46;
        scene.list.icon(Rect::new(back.x + (back.w - s) * 0.5, back.y + (back.h - s) * 0.5, s, s), Icon::Backspace, pal.text);
        let shown = cats.len();
        for (i, r) in cats.iter().enumerate().take(shown) {
            let idx = if self.recents.is_empty() { i } else { i + 1 };
            if idx == cur {
                let pad = 2.0 * u;
                scene.list.glass(Rect::new(r.x + pad, r.y + pad, r.w - 2.0 * pad, r.h - 2.0 * pad), &pal.key_glass(r.h, pal.letter));
            }
            let first = CATEGORIES[i].items.split_whitespace().next().unwrap_or("🙂");
            let s = (r.h * 0.5).min(r.w * 0.8);
            self.draw_one(scene, platform, first, Rect::new(r.x + (r.w - s) * 0.5, r.y + (r.h - s) * 0.5, s, s), px.min(48));
        }
    }
}
