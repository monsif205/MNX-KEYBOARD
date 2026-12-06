// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! App log: a text file in the app's private folder, plus logcat on Android.
//! The file part can be switched on and off at any time. Panics are always
//! written to `crash.txt` (even with logs off) so the next start can show them.

use log::{Level, LevelFilter, Log, Metadata, Record};
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

const LOG: &str = "mnx.log";
const OLD: &str = "mnx.log.old";
const CRASH: &str = "crash.txt";
/// The log file is rotated when it passes this size.
const MAX_BYTES: u64 = 192 * 1024;

struct FileLog {
    dir: PathBuf,
    on: AtomicBool,
    file: Mutex<Option<(File, u64)>>,
    #[cfg(target_os = "android")]
    logcat: android_logger::AndroidLogger,
}

static LOGGER: OnceLock<FileLog> = OnceLock::new();

fn stamp() -> String {
    let d = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let s = d.as_secs() % 86_400;
    format!("{:02}:{:02}:{:02}.{:03}", s / 3600, s / 60 % 60, s % 60, d.subsec_millis())
}

impl FileLog {
    fn write_line(&self, line: &str) {
        let Ok(mut g) = self.file.lock() else { return };
        if g.as_ref().is_some_and(|(_, n)| *n > MAX_BYTES) {
            *g = None;
            let _ = std::fs::rename(self.dir.join(LOG), self.dir.join(OLD));
        }
        if g.is_none() {
            if let Ok(f) = OpenOptions::new().create(true).append(true).open(self.dir.join(LOG)) {
                let n = f.metadata().map_or(0, |m| m.len());
                *g = Some((f, n));
            }
        }
        if let Some((f, n)) = g.as_mut() {
            if f.write_all(line.as_bytes()).is_ok() {
                *n += line.len() as u64;
            }
        }
    }
}

impl Log for FileLog {
    fn enabled(&self, m: &Metadata) -> bool {
        m.level() <= Level::Debug
    }

    fn log(&self, r: &Record) {
        #[cfg(target_os = "android")]
        self.logcat.log(r);
        if self.on.load(Ordering::Relaxed) && self.enabled(r.metadata()) {
            self.write_line(&format!("{} {:5} {}: {}\n", stamp(), r.level(), r.target(), r.args()));
        }
    }

    fn flush(&self) {}
}

/// Starts logging into `dir`. Safe to call again; only the first call counts.
pub fn init(dir: &Path, on: bool) {
    let logger = LOGGER.get_or_init(|| FileLog {
        dir: dir.to_path_buf(),
        on: AtomicBool::new(on),
        file: Mutex::new(None),
        #[cfg(target_os = "android")]
        logcat: android_logger::AndroidLogger::new(android_logger::Config::default().with_max_level(LevelFilter::Debug).with_tag("mnx-keyboard")),
    });
    if log::set_logger(logger).is_ok() {
        log::set_max_level(LevelFilter::Debug);
        install_panic_hook();
        log::info!("log started, file logging {}", if on { "on" } else { "off" });
    }
}

/// Switches the file log on or off.
pub fn set_enabled(on: bool) {
    if let Some(l) = LOGGER.get() {
        l.on.store(on, Ordering::Relaxed);
        if on {
            log::info!("file logging switched on");
        }
    }
}

fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let thread = std::thread::current();
        let text = format!(
            "{} PANIC in thread '{}'\n{}\n{}\n",
            stamp(),
            thread.name().unwrap_or("?"),
            info,
            std::backtrace::Backtrace::force_capture()
        );
        if let Some(l) = LOGGER.get() {
            let _ = std::fs::write(l.dir.join(CRASH), &text);
            l.write_line(&text);
            #[cfg(target_os = "android")]
            log::error!("{text}");
        }
    }));
}

/// Last `max` bytes of the log, whole lines only. Empty when there is none.
pub fn tail(max: u64) -> String {
    let Some(l) = LOGGER.get() else { return String::new() };
    let Ok(mut f) = File::open(l.dir.join(LOG)) else { return String::new() };
    let len = f.metadata().map_or(0, |m| m.len());
    let start = len.saturating_sub(max);
    if f.seek(SeekFrom::Start(start)).is_err() {
        return String::new();
    }
    let mut bytes = Vec::new();
    let _ = f.read_to_end(&mut bytes);
    let text = String::from_utf8_lossy(&bytes).into_owned();
    if start > 0 {
        text.split_once('\n').map_or(String::new(), |(_, rest)| rest.to_string())
    } else {
        text
    }
}

/// Deletes the log files (not the crash report).
pub fn clear() {
    if let Some(l) = LOGGER.get() {
        if let Ok(mut g) = l.file.lock() {
            *g = None;
        }
        let _ = std::fs::remove_file(l.dir.join(LOG));
        let _ = std::fs::remove_file(l.dir.join(OLD));
    }
}

/// The report of the last crash, if one was recorded.
pub fn crash_report() -> Option<String> {
    let l = LOGGER.get()?;
    std::fs::read_to_string(l.dir.join(CRASH)).ok()
}

/// Forgets the last crash report.
pub fn clear_crash() {
    if let Some(l) = LOGGER.get() {
        let _ = std::fs::remove_file(l.dir.join(CRASH));
    }
}

/// Size of the log file in bytes.
pub fn size() -> u64 {
    LOGGER.get().and_then(|l| std::fs::metadata(l.dir.join(LOG)).ok()).map_or(0, |m| m.len())
}
