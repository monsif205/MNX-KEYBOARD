// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Image decoding: JPEG, PNG and WebP bytes (or raw pixels) to RGBA8, sized for the atlas
//! (square centre-cropped thumbnail) or for the photo slot (fit inside a box).

use image::imageops::FilterType;
use image::{DynamicImage, GenericImageView};

pub struct Pixels {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

pub enum Input {
    Encoded(Vec<u8>),
    Raw(u32, u32, Vec<u8>),
}

fn open(input: Input) -> Option<DynamicImage> {
    match input {
        Input::Encoded(b) => image::load_from_memory(&b).map_err(|e| log::warn!("decode: {e}")).ok(),
        Input::Raw(w, h, px) => image::RgbaImage::from_raw(w, h, px).map(DynamicImage::ImageRgba8),
    }
}

/// Square thumbnail of `side` pixels, cropped from the centre like a photo grid.
pub fn thumbnail(input: Input, side: u32) -> Option<Pixels> {
    let img = open(input)?;
    let (w, h) = img.dimensions();
    let s = w.min(h);
    let crop = img.crop_imm((w - s) / 2, (h - s) / 2, s, s);
    let out = crop.resize_exact(side, side, FilterType::Triangle).to_rgba8();
    Some(Pixels { w: side, h: side, rgba: out.into_raw() })
}

/// Whole image scaled down (never up) to fit inside `max` x `max`.
pub fn fit(input: Input, max: u32) -> Option<Pixels> {
    let img = open(input)?;
    let (w, h) = img.dimensions();
    let img = if w > max || h > max { img.resize(max, max, FilterType::Triangle) } else { img };
    let (w, h) = img.dimensions();
    Some(Pixels { w, h, rgba: img.to_rgba8().into_raw() })
}
