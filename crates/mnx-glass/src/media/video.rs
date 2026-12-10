// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
pub trait FrameSource {
    fn size(&self) -> (u32, u32);
    fn duration(&self) -> f32;
    fn frame_at(&mut self, t: f32, out: &mut Vec<u8>);
}

pub struct TestPattern {
    w: u32,
    h: u32,
}

impl TestPattern {
    pub fn new(w: u32, h: u32) -> Self {
        Self { w, h }
    }
}

impl FrameSource for TestPattern {
    fn size(&self) -> (u32, u32) {
        (self.w, self.h)
    }

    fn duration(&self) -> f32 {
        24.0
    }

    fn frame_at(&mut self, t: f32, out: &mut Vec<u8>) {
        out.clear();
        for y in 0..self.h {
            for x in 0..self.w {
                let fx = x as f32 / self.w as f32;
                let fy = y as f32 / self.h as f32;
                let a = (fx * 5.0 + t * 0.9).sin() + (fy * 4.0 - t * 0.6).cos();
                let r = 0.5 + 0.5 * (a + 0.0).sin();
                let g = 0.5 + 0.5 * (a + 2.1).sin();
                let b = 0.5 + 0.5 * (a + 4.2).sin();
                out.extend_from_slice(&[(r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8, 255]);
            }
        }
    }
}
