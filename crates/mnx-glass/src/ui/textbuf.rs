// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! TextBuf: fixed stack buffer for per-frame text, no heap allocation.

use std::fmt;

pub struct TextBuf {
    buf: [u8; 128],
    len: usize,
}

impl Default for TextBuf {
    fn default() -> Self {
        Self { buf: [0; 128], len: 0 }
    }
}

impl TextBuf {
    pub fn clear(&mut self) -> &mut Self {
        self.len = 0;
        self
    }

    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }
}

impl fmt::Write for TextBuf {
    /// Writes as much as fits; silently truncates on a char boundary.
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let room = self.buf.len() - self.len;
        let mut take = s.len().min(room);
        while !s.is_char_boundary(take) {
            take -= 1;
        }
        self.buf[self.len..self.len + take].copy_from_slice(&s.as_bytes()[..take]);
        self.len += take;
        Ok(())
    }
}
