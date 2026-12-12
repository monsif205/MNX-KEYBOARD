// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! What the settings screen needs from the phone. Android implements this
//! over JNI; tests and the headless renderer use `NoHost`.

use std::path::{Path, PathBuf};

pub trait Host: Send + Sync {
    /// The keyboard is switched on in the system settings.
    fn ime_enabled(&self) -> bool;
    /// The keyboard is the one currently in use.
    fn ime_selected(&self) -> bool;
    fn open_ime_settings(&self);
    fn show_ime_picker(&self);
    /// This app may install packages.
    fn can_install(&self) -> bool;
    fn open_install_permission(&self);
    /// Hands the APK to the system installer.
    fn install(&self, apk: &Path);
    /// Dark icons in the status and navigation bars (for a light screen) or white ones.
    fn bars(&self, _light: bool) {}
    /// Puts text on the clipboard.
    fn copy_text(&self, _text: &str) {}
    /// Opens a web address in the browser.
    fn open_url(&self, _url: &str) {}
    /// Lets the person choose a picture; the app saves it as the keyboard photo.
    fn pick_wallpaper(&self) {}
    /// Asks for the person's name (system dialog); the answer lands in `name.txt`.
    fn ask_name(&self) {}
    /// Private folder (settings, logs, downloads).
    fn data_dir(&self) -> PathBuf;
}

/// A phone that does nothing; both setup steps read as done only when asked to.
pub struct NoHost {
    pub enabled: bool,
    pub selected: bool,
    pub dir: PathBuf,
}

impl Host for NoHost {
    fn ime_enabled(&self) -> bool {
        self.enabled
    }
    fn ime_selected(&self) -> bool {
        self.selected
    }
    fn open_ime_settings(&self) {}
    fn show_ime_picker(&self) {}
    fn can_install(&self) -> bool {
        true
    }
    fn open_install_permission(&self) {}
    fn install(&self, _apk: &Path) {}
    fn data_dir(&self) -> PathBuf {
        self.dir.clone()
    }
}
