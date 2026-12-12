// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Render thread. Messages from the Kotlin side arrive on a channel; the
//! thread sleeps on it whenever nothing moves, so an idle keyboard uses no CPU
//! and no GPU. It owns the Vulkan objects, created when a surface arrives and
//! dropped when it goes away (keyboard hidden).

use crate::board::Enter;
use crate::settings_app::SettingsApp;
use crate::KeyboardApp;
use mnx_glass::app::{FrameInput, GlassApp};
use mnx_glass::error::GlassResult;
use mnx_glass::glass::{GlassConfig, GlassRenderer};
use mnx_glass::input::Touch;
use mnx_glass::platform::android::AndroidWindow;
use mnx_glass::platform::Platform;
use mnx_glass::stats::{FrameClock, Stats};
use mnx_glass::vk::{Gpu, SurfaceSource};
use ndk::native_window::NativeWindow;
use std::sync::mpsc::{Receiver, Sender};

/// An app the render thread can run: a GlassApp that also hears about the editor and the activity.
pub trait Hosted: GlassApp {
    /// A text field took the keyboard.
    fn start(&mut self, _enter: Enter, _caps: bool, _field: crate::field::Field) {}
    /// The activity came back to the front.
    fn resume(&mut self) {}
}

impl Hosted for KeyboardApp {
    fn start(&mut self, enter: Enter, caps: bool, field: crate::field::Field) {
        self.board.start_input(enter, caps, field);
    }
}

impl Hosted for SettingsApp {
    fn resume(&mut self) {
        self.on_resume();
    }
}

/// How long the keyboard stays hidden before its GPU resources are released.
const HIDE_RELEASE: std::time::Duration = std::time::Duration::from_secs(4);

pub enum Msg {
    /// A new drawing surface.
    Surface(NativeWindow),
    /// The surface is being destroyed: drop everything that uses it, then answer on the channel.
    /// Android requires the surface to be free when `surfaceDestroyed` returns.
    SurfaceGone(Sender<()>),
    Touch(Touch),
    Visible(bool),
    /// A text field took the keyboard.
    Start { enter: Enter, caps: bool, field: crate::field::Field },
    /// Theme or something else changed: draw once more.
    Wake,
    /// The activity is in front again.
    Resume,
    /// Back pressed: answer whether the app used it.
    Back(Sender<bool>),
    Stop,
}

/// Renderer is declared first so its resources are released before the device.
struct Live {
    renderer: GlassRenderer,
    window: AndroidWindow,
    gpu: Gpu,
}

impl Live {
    fn new(window: AndroidWindow, cfg: GlassConfig) -> GlassResult<Self> {
        log::info!("gpu: creating device");
        let gpu = Gpu::new(&window)?;
        log::info!("gpu: {} ready, building renderer", gpu.core.name);
        let renderer = GlassRenderer::with_config(&gpu.core, &gpu.swapchain, cfg)?;
        log::info!("gpu: renderer ready");
        Ok(Self { renderer, window, gpu })
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        unsafe { self.gpu.core.device.device_wait_idle() }.ok();
        self.renderer.destroy(&self.gpu.core.device);
    }
}

extern "C" {
    fn mallopt(param: i32, value: i32) -> i32;
}

/// Gives freed heap pages back to the system (bionic: M_PURGE) after the GPU was released.
fn purge_heap() {
    // SAFETY: plain libc call with constant arguments.
    unsafe {
        mallopt(-101, 0);
    }
}

/// One log line with the process memory split (anonymous heap, mapped files, shared/GPU buffers).
fn mem_line(tag: &str) {
    let t = std::fs::read_to_string("/proc/self/smaps_rollup").unwrap_or_default();
    let get = |k: &str| t.lines().find_map(|l| l.strip_prefix(k)).and_then(|v| v.split_whitespace().next()).and_then(|n| n.parse::<u64>().ok()).unwrap_or(0) / 1024;
    log::info!("mem {tag}: rss {} MB (anon {} MB, file {} MB, shmem {} MB), pss {} MB", get("Rss:"), get("Pss_Anon:"), get("Pss_File:"), get("Pss_Shmem:"), get("Pss:"));
}

/// Runs until `Stop` arrives or every sender is dropped.
pub fn run(rx: Receiver<Msg>, mut app: Box<dyn Hosted>, platform: Box<dyn Platform>, cfg: GlassConfig) {
    let mut live: Option<Live> = None;
    let mut visible = false;
    let mut touches: Vec<Touch> = Vec::new();
    let mut clock = FrameClock::default();
    let mut stats = Stats::default();
    let mut time = 0.0f32;
    let mut sleeping = true;
    // The surface is kept while hidden so the GPU side can be rebuilt without Android's help.
    let mut win: Option<NativeWindow> = None;
    let mut hidden_since: Option<std::time::Instant> = None;

    loop {
        let block = live.is_none() || !visible || sleeping;
        let mut woke = false;
        // hidden for a while: give the GPU memory back (about the size of the whole renderer)
        if !visible && live.is_some() && hidden_since.is_some_and(|t| t.elapsed() >= HIDE_RELEASE) {
            live = None;
            hidden_since = None;
            purge_heap();
            mem_line("keyboard hidden, gpu released");
        }
        let first = if block && !visible && live.is_some() {
            match rx.recv_timeout(HIDE_RELEASE) {
                Ok(m) => Some(m),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => None,
                Err(_) => return,
            }
        } else if block {
            rx.recv().ok()
        } else {
            rx.try_recv().ok()
        };
        if block && first.is_none() && live.is_none() {
            return;
        }
        for msg in first.into_iter().chain(std::iter::from_fn(|| rx.try_recv().ok())) {
            woke = true;
            match msg {
                Msg::Surface(w) => {
                    live = None;
                    win = Some(w.clone());
                    match Live::new(AndroidWindow::new(w), cfg) {
                        Ok(l) => {
                            stats.gpu_name = l.gpu.core.name.clone();
                            live = Some(l);
                            mem_line("gpu ready");
                        }
                        Err(e) => log::error!("gpu init: {e}"),
                    }
                }
                Msg::SurfaceGone(ack) => {
                    live = None;
                    win = None;
                    let _ = ack.send(());
                }
                Msg::Touch(t) => touches.push(t),
                Msg::Visible(v) => {
                    visible = v;
                    hidden_since = if v { None } else { Some(std::time::Instant::now()) };
                    if v && live.is_none() {
                        if let Some(w) = win.clone() {
                            match Live::new(AndroidWindow::new(w), cfg) {
                                Ok(l) => {
                                    stats.gpu_name = l.gpu.core.name.clone();
                                    live = Some(l);
                                    sleeping = false;
                                }
                                Err(e) => log::error!("gpu init: {e}"),
                            }
                        }
                    }
                }
                Msg::Start { enter, caps, field } => app.start(enter, caps, field),
                Msg::Resume => app.resume(),
                Msg::Back(ack) => {
                    let _ = ack.send(app.back());
                }
                Msg::Wake => {}
                Msg::Stop => return,
            }
        }
        let Some(l) = live.as_mut().filter(|_| visible) else {
            touches.clear();
            continue;
        };
        if sleeping && !woke {
            continue;
        }
        if sleeping {
            clock.resume();
        }
        let dt = clock.tick();
        time += dt;
        let size = l.window.pixel_size();
        stats.width = size.0;
        stats.height = size.1;
        let frame = FrameInput { touches: &touches, dt, time, width: size.0, height: size.1, stats: &stats, keys: &[], platform: platform.as_ref() };
        l.renderer.scene.begin();
        app.frame(&frame, &mut l.renderer.scene);
        let active = !touches.is_empty();
        touches.clear();
        sleeping = !app.animating() && !active;
        let Live { renderer, gpu, .. } = l;
        if let Err(e) = gpu.render(renderer, size) {
            log::error!("frame: {e}");
            live = None;
        }
    }
}

pub type Handle = Sender<Msg>;
