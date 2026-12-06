// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! ImageStore: maps image keys to atlas thumbnail cells and the photo slot.
//! Ask with `thumb(key, src)` every frame you draw it: the first call starts a
//! background decode, later calls return the texture rect once it is ready.

use crate::glass::atlas::{Atlas, Uv, CELL};
use crate::glass::photo::{PhotoSlot, PHOTO_MAX};
use crate::media::loader::{Job, Loader, Source};
use std::collections::HashMap;

enum State {
    Loading,
    Ready(usize),
    Failed,
}

pub struct ImageStore {
    loader: Loader,
    thumbs: HashMap<u64, State>,
    photo_key: Option<u64>,
    photo_ready: bool,
    /// Largest side of the photo texture; 0 when the app runs without one.
    pub photo_max: u32,
}

impl Default for ImageStore {
    fn default() -> Self {
        Self { loader: Loader::default(), thumbs: HashMap::new(), photo_key: None, photo_ready: false, photo_max: PHOTO_MAX }
    }
}

impl ImageStore {
    /// Moves finished decodes into the atlas / photo slot. Call once per frame.
    pub fn pump(&mut self, atlas: &mut Atlas, photo: &mut PhotoSlot) {
        for done in self.loader.poll().collect::<Vec<_>>() {
            if done.full {
                if self.photo_key == Some(done.key) {
                    if let Some(p) = done.pixels {
                        photo.set(p.w, p.h, p.rgba);
                        self.photo_ready = true;
                    }
                }
                continue;
            }
            let Some(p) = done.pixels else {
                self.thumbs.insert(done.key, State::Failed);
                continue;
            };
            let (cell, evicted) = atlas.claim_cell(done.key);
            if let Some(old) = evicted {
                self.thumbs.remove(&old);
            }
            let (x, y) = atlas.cell_origin(cell);
            atlas.queue(x, y, p.w, p.h, p.rgba);
            self.thumbs.insert(done.key, State::Ready(cell));
        }
    }

    /// Thumbnail rect for `key`, starting a decode on first request.
    pub fn thumb(&mut self, atlas: &mut Atlas, key: u64, src: impl FnOnce() -> Source) -> Option<Uv> {
        if atlas.cells() == 0 {
            return None;
        }
        match self.thumbs.get(&key) {
            Some(State::Ready(cell)) if atlas.cell_owner(*cell) == key => {
                atlas.touch_cell(*cell);
                let (x, y) = atlas.cell_origin(*cell);
                Some(atlas.uv(x, y, CELL, CELL))
            }
            Some(State::Loading | State::Failed) => None,
            _ => {
                self.thumbs.insert(key, State::Loading);
                self.loader.submit(Job::Thumb { key, src: src(), side: CELL });
                None
            }
        }
    }

    /// Loads `key` at full size into the photo slot (replacing the previous one).
    pub fn open_photo(&mut self, key: u64, src: Source) {
        if self.photo_max == 0 {
            return;
        }
        if self.photo_key != Some(key) {
            self.photo_key = Some(key);
            self.photo_ready = false;
            self.loader.submit(Job::Full { key, src, max: self.photo_max });
        }
    }

    /// True once the photo slot holds the image last passed to open_photo.
    pub fn photo_ready(&self, key: u64) -> bool {
        self.photo_key == Some(key) && self.photo_ready
    }
}
