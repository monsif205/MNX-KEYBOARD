// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! User settings, kept as plain `key=value` lines in `settings.txt`.
//! The keyboard service and the settings screen live in one process, so both
//! read the same in-memory copy; every change is written to disk at once.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

const FILE: &str = "settings.txt";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Theme {
    /// Follow the system.
    Auto,
    Dark,
    Light,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Settings {
    pub theme: Theme,
    pub haptics: bool,
    /// Write the app log to a file.
    pub logs: bool,
    /// Keep the compiled Vulkan pipelines on disk for a faster start.
    pub cache: bool,
    /// See the app behind the keyboard, blurred by the system (needs Android 12+ and a device that allows it).
    pub blur: bool,
    /// Glass look, 0..=100: how frosted, how much it bends light, how shiny.
    /// Let the backdrop of the app drift (costs GPU time while the app is open).
    pub motion: bool,
    /// Keyboard background: 0 black (AMOLED), 1 aurora colours, 2 the chosen photo.
    pub bg: u8,
    /// Colour theme: 0 Mint, 1 Apple blue, 2 Midnight neon, 3 Glacier, 4 Aqua.
    pub accent: u8,
    /// How much the photo is darkened, 0..=100.
    pub wall_dim: u8,
    pub frost: u8,
    pub bend: u8,
    pub shine: u8,
    /// 0 = clear liquid glass, 1 = frosted glass (strong blur, almost no bending).
    pub style: u8,
    /// Key corner roundness, 0..=100.
    pub round: u8,
    /// Face tone of the glass, 0 = clear water-like (default) .. 100 = full light/dark face.
    pub tone: u8,
    /// Greet the person by name on Home.
    pub greet: bool,
    /// Scene shown behind the demo glass on the Look page.
    pub demo: u8,
}

impl Default for Settings {
    fn default() -> Self {
        Self { theme: Theme::Auto, haptics: true, logs: true, cache: true, blur: true, motion: true, bg: 0, accent: 1, wall_dim: 30, frost: 35, bend: 50, shine: 50, style: 0, round: 50, tone: 0, greet: true, demo: 0 }
    }
}

struct State {
    dir: Option<PathBuf>,
    value: Settings,
}

static STATE: Mutex<State> = Mutex::new(State { dir: None, value: Settings { theme: Theme::Auto, haptics: true, logs: true, cache: true, blur: true, motion: true, bg: 0, accent: 1, wall_dim: 30, frost: 35, bend: 50, shine: 50, style: 0, round: 50, tone: 0, greet: true, demo: 0 } });

fn parse(text: &str) -> Settings {
    let mut s = Settings::default();
    for line in text.lines() {
        let Some((k, v)) = line.split_once('=') else { continue };
        let on = v.trim() == "1";
        match k.trim() {
            "theme" => {
                s.theme = match v.trim() {
                    "dark" => Theme::Dark,
                    "light" => Theme::Light,
                    _ => Theme::Auto,
                }
            }
            "haptics" => s.haptics = on,
            "logs" => s.logs = on,
            "cache" => s.cache = on,
            "blur" => s.blur = on,
            "motion" => s.motion = on,
            "accent" => s.accent = v.trim().parse().unwrap_or(0).min(4),
            "bg" => s.bg = v.trim().parse().unwrap_or(0).min(2),
            "wall_dim" => s.wall_dim = v.trim().parse().unwrap_or(30).min(100),
            "frost" => s.frost = v.trim().parse().unwrap_or(35).min(100),
            "bend" => s.bend = v.trim().parse().unwrap_or(50).min(100),
            "shine" => s.shine = v.trim().parse().unwrap_or(50).min(100),
            "style" => s.style = v.trim().parse().unwrap_or(0).min(1),
            "round" => s.round = v.trim().parse().unwrap_or(50).min(100),
            "tone" => s.tone = v.trim().parse().unwrap_or(0).min(100),
            "greet" => s.greet = v.trim() != "0",
            "demo" => s.demo = v.trim().parse().unwrap_or(0).min(3),
            _ => {}
        }
    }
    s
}

fn render(s: &Settings) -> String {
    let theme = match s.theme {
        Theme::Auto => "auto",
        Theme::Dark => "dark",
        Theme::Light => "light",
    };
    format!("theme={theme}\nhaptics={}\nlogs={}\ncache={}\nblur={}\nmotion={}\nbg={}\naccent={}\nwall_dim={}\nfrost={}\nbend={}\nshine={}\nstyle={}\nround={}\ntone={}\ngreet={}\ndemo={}\n", s.haptics as u8, s.logs as u8, s.cache as u8, s.blur as u8, s.motion as u8, s.bg, s.accent, s.wall_dim, s.frost, s.bend, s.shine, s.style, s.round, s.tone, s.greet as u8, s.demo)
}

/// Loads the settings from `dir` (defaults when absent) and remembers the folder.
pub fn load(dir: &Path) -> Settings {
    let value = std::fs::read_to_string(dir.join(FILE)).map(|t| parse(&t)).unwrap_or_default();
    if let Ok(mut st) = STATE.lock() {
        st.dir = Some(dir.to_path_buf());
        st.value = value;
    }
    value
}

/// True once the system window blur is working (set by the keyboard service at start).
pub static SEE_THROUGH: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Why see-through is on or off: 0 not known yet (the keyboard has not opened), 1 active,
/// 2 switched off in the settings, 3 needs Android 12, 4 blocked by the phone.
pub static SEE_REASON: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

pub fn see_through() -> bool {
    SEE_THROUGH.load(std::sync::atomic::Ordering::Relaxed)
}

/// Current settings.
pub fn get() -> Settings {
    STATE.lock().map(|s| s.value).unwrap_or_default()
}

/// Changes the settings and writes them to disk.
pub fn update(f: impl FnOnce(&mut Settings)) -> Settings {
    let Ok(mut st) = STATE.lock() else { return Settings::default() };
    f(&mut st.value);
    if let Some(dir) = &st.dir {
        let _ = std::fs::write(dir.join(FILE), render(&st.value));
    }
    st.value
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let s = Settings { theme: Theme::Dark, haptics: false, logs: true, cache: false, blur: false, motion: false, bg: 2, accent: 0, wall_dim: 55, frost: 70, bend: 20, shine: 90, style: 1, round: 80, tone: 40, greet: false, demo: 2 };
        assert_eq!(parse(&render(&s)), s);
    }

    #[test]
    fn junk_falls_back_to_defaults() {
        assert_eq!(parse("???\nfoo=bar\n"), Settings::default());
    }
}

/// The name the person gave (file `name.txt`, written by the app's name dialog). Empty if none.
pub fn name() -> String {
    // read the file at most once a second, the frame loop calls this every frame
    static CACHE: Mutex<(u64, String)> = Mutex::new((0, String::new()));
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let Ok(mut c) = CACHE.lock() else { return String::new() };
    if c.0 != now {
        let dir = STATE.lock().ok().and_then(|s| s.dir.clone());
        c.1 = dir.and_then(|d| std::fs::read_to_string(d.join("name.txt")).ok()).map(|t| t.trim().chars().take(24).collect()).unwrap_or_default();
        c.0 = now;
    }
    c.1.clone()
}

/// True once the name dialog was shown (file `name_asked`); it is asked only one time.
pub fn name_asked(dir: &std::path::Path) -> bool {
    dir.join("name_asked").exists()
}

/// Remembers that the dialog was shown.
pub fn mark_name_asked(dir: &std::path::Path) {
    let _ = std::fs::write(dir.join("name_asked"), b"1");
}
