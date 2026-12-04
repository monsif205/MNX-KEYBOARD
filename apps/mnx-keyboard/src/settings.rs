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
}

impl Default for Settings {
    fn default() -> Self {
        Self { theme: Theme::Auto, haptics: true, logs: true, cache: true }
    }
}

struct State {
    dir: Option<PathBuf>,
    value: Settings,
}

static STATE: Mutex<State> = Mutex::new(State { dir: None, value: Settings { theme: Theme::Auto, haptics: true, logs: true, cache: true } });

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
    format!("theme={theme}\nhaptics={}\nlogs={}\ncache={}\n", s.haptics as u8, s.logs as u8, s.cache as u8)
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
        let s = Settings { theme: Theme::Dark, haptics: false, logs: true, cache: false };
        assert_eq!(parse(&render(&s)), s);
    }

    #[test]
    fn junk_falls_back_to_defaults() {
        assert_eq!(parse("???\nfoo=bar\n"), Settings::default());
    }
}
