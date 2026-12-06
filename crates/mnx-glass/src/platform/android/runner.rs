// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Lifecycle loop: builds GPU + renderer on window creation, drops both on loss,
//! and drives one app frame per display frame while visible.

use crate::app::{FrameInput, GlassApp};
use crate::error::GlassResult;
use crate::glass::{GlassConfig, GlassRenderer};
use crate::platform::android::{input, platform::{jvm, AndroidPlatform}, window::{require, AndroidWindow}};
use crate::platform::jni_ops;
use crate::stats::{FrameClock, ProcSampler, Stats};
use crate::vk::{Gpu, SurfaceSource};
use android_activity::{AndroidApp, MainEvent, PollEvent};
use std::time::Duration;

/// Wake period while idle: keeps lifecycle events responsive at near-zero cost.
const IDLE_POLL: Duration = Duration::from_millis(250);

/// Renderer is declared first so its resources are released before the device.
struct Live {
    renderer: GlassRenderer,
    window: AndroidWindow,
    gpu: Gpu,
}

impl Live {
    fn new(window: AndroidWindow, cfg: GlassConfig) -> GlassResult<Self> {
        let gpu = Gpu::new(&window)?;
        let renderer = GlassRenderer::with_config(&gpu.core, &gpu.swapchain, cfg)?;
        Ok(Self { renderer, window, gpu })
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        unsafe { self.gpu.core.device.device_wait_idle() }.ok();
        self.renderer.destroy(&self.gpu.core.device);
    }
}

/// Runs `user` with the default (photo-capable) memory configuration.
pub fn run(app: AndroidApp, user: impl GlassApp) {
    run_with(app, user, GlassConfig::default());
}

/// Runs `user` with an explicit memory configuration (see GlassConfig::compact).
pub fn run_with(app: AndroidApp, mut user: impl GlassApp, cfg: GlassConfig) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("mnx-glass"),
    );

    let mut live: Option<Live> = None;
    let mut visible = false;
    let mut quit = false;
    let mut events = input::Drained::default();
    let platform = AndroidPlatform::new(app.clone());
    let mut clock = FrameClock::default();
    let mut sampler = ProcSampler::default();
    let mut stats = Stats::default();
    let mut time = 0.0f32;
    let mut idle = false;

    while !quit {
        let timeout = match (visible && live.is_some(), idle) {
            (true, false) => Some(Duration::ZERO),
            (true, true) => Some(IDLE_POLL),
            _ => None,
        };
        app.poll_events(timeout, |event| {
            if let PollEvent::Main(main) = event {
                match main {
                    MainEvent::InitWindow { .. } => match require(app.native_window()).and_then(|w| Live::new(w, cfg)) {
                        Ok(l) => {
                            stats.gpu_name = l.gpu.core.name.clone();
                            live = Some(l);
                            idle = false;
                        }
                        Err(e) => log::error!("init: {e}"),
                    },
                    MainEvent::TerminateWindow { .. } => live = None,
                    MainEvent::WindowResized { .. } | MainEvent::ConfigChanged { .. } => {
                        if let Some(l) = live.as_mut() {
                            l.gpu.request_rebuild();
                            idle = false;
                        }
                    }
                    MainEvent::Resume { .. } | MainEvent::GainedFocus => {
                        visible = true;
                        idle = false;
                        clock.resume();
                        platform.invalidate();
                    }
                    MainEvent::Pause | MainEvent::LostFocus => visible = false,
                    MainEvent::Destroy => quit = true,
                    _ => {}
                }
            }
        });

        events.clear();
        input::drain(&app, &mut events);
        if events.back && !user.back() {
            jni_ops::finish(jvm(&app));
        }
        let active = !events.touches.is_empty() || !events.keys.is_empty() || events.back;

        let Some(l) = live.as_mut().filter(|_| visible) else { continue };
        if idle {
            if !active {
                continue;
            }
            clock.resume();
        }
        let dt = clock.tick();
        time += dt;
        stats.frame_ms = clock.smoothed_ms();
        stats.fps = 1000.0 / stats.frame_ms.max(0.001);
        stats.gpu_ms = l.renderer.gpu_ms();
        stats.system = sampler.sample();
        stats.width = l.gpu.swapchain.extent.width;
        stats.height = l.gpu.swapchain.extent.height;

        let frame = FrameInput {
            touches: &events.touches,
            dt,
            time,
            width: stats.width,
            height: stats.height,
            stats: &stats,
            keys: &events.keys,
            platform: &platform,
        };
        l.renderer.scene.begin();
        user.frame(&frame, &mut l.renderer.scene);
        idle = !user.animating() && !active;

        let size = l.window.pixel_size();
        let Live { renderer, gpu, .. } = l;
        if let Err(e) = gpu.render(renderer, size) {
            log::error!("frame: {e}");
            live = None;
        }
    }
}
