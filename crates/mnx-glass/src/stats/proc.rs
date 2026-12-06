// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! ProcSampler: process CPU load and memory from /proc, sampled twice a second.

use std::fs;
use std::time::{Duration, Instant};

/// Kernel USER_HZ; fixed at 100 on Android/Linux arm64 kernels.
const CLOCK_TICKS: f32 = 100.0;
const INTERVAL: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, Debug, Default)]
pub struct SystemStats {
    /// Share of total CPU capacity used by this process, 0..100.
    pub cpu_pct: f32,
    pub app_rss_mb: f32,
    pub mem_used_mb: f32,
    pub mem_total_mb: f32,
    pub cores: u32,
}

pub struct ProcSampler {
    last_at: Instant,
    last_ticks: Option<u64>,
    current: SystemStats,
}

impl Default for ProcSampler {
    fn default() -> Self {
        let cores = std::thread::available_parallelism().map(|n| n.get() as u32).unwrap_or(1);
        Self {
            last_at: Instant::now() - INTERVAL,
            last_ticks: None,
            current: SystemStats { cores, ..Default::default() },
        }
    }
}

impl ProcSampler {
    pub fn sample(&mut self) -> SystemStats {
        let now = Instant::now();
        let elapsed = now.duration_since(self.last_at);
        if elapsed < INTERVAL {
            return self.current;
        }
        if let Some(ticks) = cpu_ticks() {
            if let Some(prev) = self.last_ticks {
                let busy = ticks.saturating_sub(prev) as f32 / CLOCK_TICKS;
                let capacity = elapsed.as_secs_f32() * self.current.cores as f32;
                self.current.cpu_pct = (busy / capacity * 100.0).clamp(0.0, 100.0);
            }
            self.last_ticks = Some(ticks);
        }
        if let Some(kb) = status_kb("VmRSS:") {
            self.current.app_rss_mb = kb / 1024.0;
        }
        if let Some((total, available)) = meminfo() {
            self.current.mem_total_mb = total / 1024.0;
            self.current.mem_used_mb = (total - available) / 1024.0;
        }
        self.last_at = now;
        self.current
    }
}

/// utime + stime of this process, fields 14 and 15 of /proc/self/stat.
fn cpu_ticks() -> Option<u64> {
    let stat = fs::read_to_string("/proc/self/stat").ok()?;
    let after_name = &stat[stat.rfind(')')? + 2..];
    let mut fields = after_name.split_whitespace();
    let utime: u64 = fields.nth(11)?.parse().ok()?;
    let stime: u64 = fields.next()?.parse().ok()?;
    Some(utime + stime)
}

fn status_kb(key: &str) -> Option<f32> {
    let status = fs::read_to_string("/proc/self/status").ok()?;
    kb_field(&status, key)
}

fn meminfo() -> Option<(f32, f32)> {
    let info = fs::read_to_string("/proc/meminfo").ok()?;
    Some((kb_field(&info, "MemTotal:")?, kb_field(&info, "MemAvailable:")?))
}

fn kb_field(text: &str, key: &str) -> Option<f32> {
    let line = text.lines().find(|l| l.starts_with(key))?;
    line[key.len()..].split_whitespace().next()?.parse().ok()
}
