// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! System fonts: the device already ships Latin and Arabic faces, so the app
//! carries none. Faces are tried in order; the first that has a glyph wins.
//! Each file is read once for the life of the process; the Arabic face is only
//! loaded when an app asks for it, so a Latin-only app never pays for it.

const CANDIDATES: &[&[&str]] = &[
    &[
        "/system/fonts/Roboto-Regular.ttf",
        "/system/fonts/GoogleSans-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ],
    &[
        "/system/fonts/NotoNaskhArabicUI-Regular.ttf",
        "/system/fonts/NotoNaskhArabic-Regular.ttf",
        "/system/fonts/NotoSansArabic-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoSansArabic-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ],
];

/// Index of the Arabic group in CANDIDATES.
const ARABIC: usize = 1;

pub struct Face {
    /// Font bytes live for the life of the process (shaping borrows them).
    pub shaper: rustybuzz::Face<'static>,
    pub units_per_em: f32,
    pub ascent: f32,
    pub descent: f32,
}

pub struct FontSet {
    pub faces: Vec<&'static Face>,
}

/// Faces already read from disk, one slot per script group.
#[derive(Default)]
pub struct FontStore {
    loaded: [Option<Option<&'static Face>>; 2],
}

fn load(path: &str) -> Option<&'static Face> {
    let bytes: &'static [u8] = Box::leak(std::fs::read(path).ok()?.into_boxed_slice());
    let shaper = rustybuzz::Face::from_slice(bytes, 0)?;
    let units_per_em = shaper.units_per_em() as f32;
    let (ascent, descent) = (shaper.ascender() as f32, shaper.descender() as f32);
    log::info!("font {path} ({} KB)", bytes.len() / 1024);
    Some(Box::leak(Box::new(Face { shaper, units_per_em, ascent, descent })))
}

impl FontStore {
    fn group(&mut self, index: usize) -> Option<&'static Face> {
        *self.loaded[index].get_or_insert_with(|| CANDIDATES[index].iter().find_map(|p| load(p)))
    }

    /// Latin always; Arabic only when `arabic`. None when no face could be read.
    pub fn set(&mut self, arabic: bool) -> Option<FontSet> {
        let mut faces: Vec<&'static Face> = Vec::with_capacity(2);
        faces.extend(self.group(0));
        if arabic {
            faces.extend(self.group(ARABIC));
        }
        (!faces.is_empty()).then_some(FontSet { faces })
    }
}

impl FontSet {
    /// Every group, for tools and tests.
    pub fn system() -> Option<Self> {
        FontStore::default().set(true)
    }

    /// First face that can draw `c`, falling back to the first face.
    pub fn face_for(&self, c: char) -> usize {
        self.faces.iter().position(|f| f.shaper.glyph_index(c).is_some()).unwrap_or(0)
    }
}
