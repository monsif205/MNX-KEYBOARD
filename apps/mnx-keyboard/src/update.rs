// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! In-app update: asks GitHub for the latest release, downloads the APK,
//! checks its SHA-256 and leaves the file ready for the system installer.
//! Work runs on its own thread; the screen polls the shared `State`.

use serde_json::Value;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

pub const REPO: &str = "monsif205/MNX-KEYBOARD";
const APK: &str = "MNX-KEYBOARD.apk";
/// Release tags look like `keyboard-v0.2.1.<build>`.
const TAG_PREFIX: &str = "keyboard-v0.2.1.";
pub const FILE_NAME: &str = "update.apk";

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub build: u32,
    pub tag: String,
    pub apk_url: String,
    pub size: u64,
    pub sha_url: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Idle,
    Checking,
    UpToDate,
    Available(Release),
    Downloading { done: u64, total: u64 },
    Ready(PathBuf),
    Failed(String),
}

pub type Shared = Arc<Mutex<State>>;

pub fn shared() -> Shared {
    Arc::new(Mutex::new(State::Idle))
}

fn set(s: &Shared, v: State) {
    if let Ok(mut g) = s.lock() {
        *g = v;
    }
}

pub fn build_of_tag(tag: &str) -> Option<u32> {
    tag.strip_prefix(TAG_PREFIX)?.parse().ok()
}

/// Reads the GitHub "latest release" answer.
pub fn parse_latest(json: &str) -> Option<Release> {
    let v: Value = serde_json::from_str(json).ok()?;
    let tag = v.get("tag_name")?.as_str()?.to_string();
    let build = build_of_tag(&tag)?;
    let mut apk = None;
    let mut sha = None;
    for a in v.get("assets")?.as_array()? {
        let name = a.get("name").and_then(Value::as_str).unwrap_or("");
        let url = a.get("browser_download_url").and_then(Value::as_str).map(str::to_string);
        if name == APK {
            apk = url.map(|u| (u, a.get("size").and_then(Value::as_u64).unwrap_or(0)));
        } else if name == format!("{APK}.sha256") {
            sha = url;
        }
    }
    let (apk_url, size) = apk?;
    Some(Release { build, tag, apk_url, size, sha_url: sha })
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .user_agent("MNX-Keyboard-Updater")
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_per_read(Some(Duration::from_secs(30)))
        .https_only(true)
        .build()
        .new_agent()
}

fn fetch_latest() -> Result<Release, String> {
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let mut resp = agent().get(&url).header("Accept", "application/vnd.github+json").call().map_err(|e| e.to_string())?;
    let body = resp.body_mut().read_to_string().map_err(|e| e.to_string())?;
    parse_latest(&body).ok_or_else(|| "release has no APK".to_string())
}

/// Looks for a newer release than `current` (the running build number).
pub fn check(state: Shared, current: u32) {
    set(&state, State::Checking);
    thread::spawn(move || {
        log::info!("update: checking (current build {current})");
        match fetch_latest() {
            Ok(r) if r.build > current => {
                log::info!("update: build {} available", r.build);
                set(&state, State::Available(r));
            }
            Ok(r) => {
                log::info!("update: up to date (latest {})", r.build);
                set(&state, State::UpToDate);
            }
            Err(e) => {
                log::warn!("update: check failed: {e}");
                set(&state, State::Failed(e));
            }
        }
    });
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn download_to(state: &Shared, rel: &Release, dest: &Path) -> Result<(), String> {
    let ag = agent();
    let expected = match &rel.sha_url {
        Some(u) => {
            let mut r = ag.get(u).call().map_err(|e| e.to_string())?;
            let t = r.body_mut().read_to_string().map_err(|e| e.to_string())?;
            Some(t.split_whitespace().next().unwrap_or("").to_ascii_lowercase())
        }
        None => None,
    };
    let mut resp = ag.get(&rel.apk_url).call().map_err(|e| e.to_string())?;
    let total = resp.body().content_length().unwrap_or(rel.size);
    let mut reader = resp.body_mut().as_reader();
    let part = dest.with_extension("part");
    let mut file = std::fs::File::create(&part).map_err(|e| e.to_string())?;
    let mut hash = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    let mut done = 0u64;
    loop {
        let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        hash.update(&buf[..n]);
        done += n as u64;
        set(state, State::Downloading { done, total });
    }
    file.flush().map_err(|e| e.to_string())?;
    drop(file);
    if total > 0 && done != total {
        let _ = std::fs::remove_file(&part);
        return Err("download incomplete".into());
    }
    if let Some(want) = expected {
        let got = hex(&hash.finalize());
        if got != want {
            let _ = std::fs::remove_file(&part);
            return Err("checksum does not match".into());
        }
    }
    std::fs::rename(&part, dest).map_err(|e| e.to_string())
}

/// Downloads the release into `dir/update.apk`.
pub fn download(state: Shared, rel: Release, dir: PathBuf) {
    set(&state, State::Downloading { done: 0, total: rel.size });
    thread::spawn(move || {
        let dest = dir.join(FILE_NAME);
        log::info!("update: downloading build {}", rel.build);
        match download_to(&state, &rel, &dest) {
            Ok(()) => {
                log::info!("update: download verified");
                set(&state, State::Ready(dest));
            }
            Err(e) => {
                log::warn!("update: download failed: {e}");
                set(&state, State::Failed(e));
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{"tag_name":"keyboard-v0.2.1.17","assets":[
        {"name":"MNX-KEYBOARD.apk","browser_download_url":"https://github.com/x/y/releases/download/t/MNX-KEYBOARD.apk","size":4200000},
        {"name":"MNX-KEYBOARD.apk.sha256","browser_download_url":"https://github.com/x/y/releases/download/t/MNX-KEYBOARD.apk.sha256","size":90}]}"#;

    #[test]
    fn reads_release() {
        let r = parse_latest(SAMPLE).unwrap();
        assert_eq!(r.build, 17);
        assert_eq!(r.size, 4_200_000);
        assert!(r.sha_url.is_some());
    }

    #[test]
    fn rejects_foreign_tags_and_missing_apk() {
        assert!(parse_latest(r#"{"tag_name":"v2","assets":[]}"#).is_none());
        assert!(parse_latest(r#"{"tag_name":"keyboard-v0.2.1.3","assets":[]}"#).is_none());
        assert_eq!(build_of_tag("keyboard-v0.2.1.9"), Some(9));
    }
}
