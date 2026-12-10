// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Renders the keyboard offscreen under the validation layer, simulates touches,
//! saves the last frame as PPM and fails on any validation error.
//! Usage: cargo run -p glass-headless -- out.ppm [width height frames]

use mnx_glass::ash::vk;
use mnx_keyboard::board::Shift;
use mnx_keyboard::layout::{Kind, Lang, Layer};
use mnx_keyboard::sink::Recorder;
use mnx_keyboard::host::NoHost;
use mnx_keyboard::settings_app::SettingsApp;
use mnx_keyboard::KeyboardApp;
use mnx_glass::platform::Platform;
use mnx_glass::app::{FrameInput, GlassApp};
use mnx_glass::glass::GlassRenderer;
use mnx_glass::input::{Phase, Touch};
use mnx_glass::stats::{Stats, SystemStats};
use mnx_glass::vk::buffer::MappedBuffer;
use mnx_glass::vk::headless::Headless;
use mnx_glass::vk::image::Texture;
use mnx_glass::vk::swapchain::color_range;
use mnx_glass::vk::{FrameRecorder, OffscreenCtx, PresentCtx, Swapchain, FRAMES_IN_FLIGHT};
use std::io::Write;

const IMAGES: usize = 3;

/// Pretends to be a phone with a chosen theme and language (env MNX_THEME, MNX_LANG).
struct ScriptPlatform {
    dark: Option<bool>,
    lang: Option<String>,
}

impl Platform for ScriptPlatform {
    fn show_keyboard(&self, _show: bool) {}
    fn has_permission(&self, _name: &str) -> bool {
        true
    }
    fn request_permission(&self, _name: &str) {}
    fn system_dark(&self) -> Option<bool> {
        self.dark
    }
    /// Stand-in for the system emoji font: a coloured disc per code point.
    fn emoji_bitmap(&self, text: &str, px: u32) -> Option<Vec<u8>> {
        let h = text.chars().fold(7u32, |a, c| a.wrapping_mul(31).wrapping_add(c as u32));
        let col = [90 + (h & 0x7f) as u8, 90 + ((h >> 7) & 0x7f) as u8, 90 + ((h >> 14) & 0x7f) as u8];
        let n = px as f32;
        let mut out = vec![0u8; (px * px * 4) as usize];
        for y in 0..px {
            for x in 0..px {
                let (dx, dy) = (x as f32 + 0.5 - n * 0.5, y as f32 + 0.5 - n * 0.5);
                let d = (dx * dx + dy * dy).sqrt();
                let a = ((n * 0.45 - d).clamp(0.0, 1.0) * 255.0) as u8;
                let i = ((y * px + x) * 4) as usize;
                out[i..i + 4].copy_from_slice(&[col[0], col[1], col[2], a]);
            }
        }
        Some(out)
    }
    fn system_language(&self) -> Option<String> {
        self.lang.clone()
    }
}

fn env_is(name: &str, value: &str) -> bool {
    std::env::var(name).is_ok_and(|v| v == value)
}

/// Keyboard with the state asked for by env: MNX_KB_LANG=ar, MNX_KB_LAYER=sym|more, MNX_KB_SHIFT=once|caps, MNX_THEME.
fn kb_app() -> KeyboardApp {
    let mut app = KeyboardApp::new(Box::new(Recorder::default()));
    if std::env::var("MNX_SEE").is_ok() {
        mnx_keyboard::settings::SEE_THROUGH.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    if std::env::var("MNX_KB_EMOJI").is_ok() {
        app.board.emoji = true;
    }
    if env_is("MNX_KB_LANG", "ar") {
        app.board.lang = Lang::Ar;
    }
    if env_is("MNX_KB_LAYER", "sym") {
        app.board.layer = Layer::Symbols;
    }
    if env_is("MNX_KB_LAYER", "more") {
        app.board.layer = Layer::MoreSymbols;
    }
    for (name, layer) in [("num", Layer::NumPad), ("phone", Layer::PhonePad), ("date", Layer::DatePad)] {
        if env_is("MNX_KB_LAYER", name) {
            app.board.layer = layer;
        }
    }
    if env_is("MNX_KB_SHIFT", "once") {
        app.board.shift = Shift::Once;
    }
    if env_is("MNX_KB_SHIFT", "caps") {
        app.board.shift = Shift::Caps;
    }
    app.force_dark = match std::env::var("MNX_THEME").as_deref() {
        Ok("light") => Some(false),
        Ok("dark") => Some(true),
        _ => None,
    };
    app
}

/// Holds a finger on the key whose normal text is MNX_HOLD_KEY during the last frames.
fn kb_touches(frame: u32, frames: u32, w: f32, h: f32) -> Vec<Touch> {
    let Ok(label) = std::env::var("MNX_HOLD_KEY") else { return Vec::new() };
    let lang = if env_is("MNX_KB_LANG", "ar") { Lang::Ar } else { Lang::En };
    let layer = match std::env::var("MNX_KB_LAYER").as_deref() {
        Ok("sym") => Layer::Symbols,
        Ok("more") => Layer::MoreSymbols,
        Ok("num") => Layer::NumPad,
        Ok("phone") => Layer::PhonePad,
        Ok("date") => Layer::DatePad,
        _ => Layer::Letters,
    };
    let geo = mnx_keyboard::geometry::Geo::new(w, h, lang, layer);
    let Some(slot) = geo.slots[..geo.count].iter().find(|s| matches!(s.kind, Kind::Char(n, _) if n == label)) else { return Vec::new() };
    let start = frames.saturating_sub(12);
    if frame < start {
        return Vec::new();
    }
    let phase = if frame == start { Phase::Down } else { Phase::Move };
    vec![Touch { id: 3, x: slot.rect.x + slot.rect.w * 0.5, y: slot.rect.y + slot.rect.h * 0.5, phase }]
}

const FORMAT: vk::Format = vk::Format::R8G8B8A8_SRGB;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out_path = args.get(1).cloned().unwrap_or_else(|| "headless.ppm".into());
    let width: u32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(720);
    let height: u32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(1600);
    let frames: u32 = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(40);

    let hl = Headless::new(true).expect("headless device");
    let core = &hl.core;
    let device = &core.device;
    println!("device: {}", core.name);

    let mut targets: Vec<Texture> = (0..IMAGES)
        .map(|_| {
            Texture::new(core, width, height, FORMAT, vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_SRC)
                .expect("target")
        })
        .collect();
    let sc = Swapchain {
        handle: vk::SwapchainKHR::null(),
        format: FORMAT,
        extent: vk::Extent2D { width, height },
        transform: vk::SurfaceTransformFlagsKHR::IDENTITY,
        images: targets.iter().map(|t| t.image).collect(),
        views: targets.iter().map(|t| t.view).collect(),
    };
    let mut renderer = GlassRenderer::with_config(core, &sc, mnx_glass::glass::GlassConfig { atlas_size: 1024, glyph_band: 512, max_instances: 2048, ..mnx_glass::glass::GlassConfig::compact() }).expect("renderer");

    let pool_info = vk::CommandPoolCreateInfo::default()
        .queue_family_index(core.queue_family)
        .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER);
    let pool = unsafe { device.create_command_pool(&pool_info, None) }.unwrap();
    let alloc = vk::CommandBufferAllocateInfo::default()
        .command_pool(pool)
        .level(vk::CommandBufferLevel::PRIMARY)
        .command_buffer_count(2 * FRAMES_IN_FLIGHT as u32);
    let cmds = unsafe { device.allocate_command_buffers(&alloc) }.unwrap();
    let fence_info = vk::FenceCreateInfo::default().flags(vk::FenceCreateFlags::SIGNALED);
    let fences: Vec<vk::Fence> = (0..FRAMES_IN_FLIGHT).map(|_| unsafe { device.create_fence(&fence_info, None) }.unwrap()).collect();

    let mut demo: Box<dyn GlassApp> = if env_is("MNX_APP", "settings") {
        let dir = std::env::temp_dir().join("mnx-headless");
        let _ = std::fs::create_dir_all(&dir);
        mnx_keyboard::settings::load(&dir);
        mnx_keyboard::applog::init(&dir, true);
        log::info!("headless settings render");
        let mut a = SettingsApp::new(std::sync::Arc::new(NoHost { enabled: true, selected: env_is("MNX_SELECTED", "1"), dir }));
        if let Some(i) = ["home", "look", "system", "log"].iter().position(|p| env_is("MNX_PAGE", p)) {
            a.select_tab(i);
            if i == 3 {
                a.open_log();
            }
        }
        if let Some(px) = std::env::var("MNX_SCROLL").ok().and_then(|v| v.parse::<f32>().ok()) {
            a.scroll_to(px);
        }
        Box::new(a)
    } else {
        Box::new(kb_app())
    };
    let script_platform = ScriptPlatform {
        dark: match std::env::var("MNX_THEME").as_deref() {
            Ok("light") => Some(false),
            Ok("dark") => Some(true),
            _ => None,
        },
        lang: std::env::var("MNX_LANG").ok(),
    };
    let mut stats = Stats {
        fps: 60.0,
        frame_ms: 16.7,
        gpu_name: core.name.clone(),
        width,
        height,
        system: SystemStats { cpu_pct: 12.0, app_rss_mb: 48.0, mem_used_mb: 2100.0, mem_total_mb: 3700.0, cores: 8 },
        ..Default::default()
    };
    let dt = 1.0 / 60.0;
    let mut last_image = 0;

    for frame in 0..frames {
        let slot = frame as usize % FRAMES_IN_FLIGHT;
        let image_index = frame % IMAGES as u32;
        let (off, pre) = (cmds[2 * slot], cmds[2 * slot + 1]);
        unsafe {
            device.wait_for_fences(&[fences[slot]], true, u64::MAX).unwrap();
            device.reset_fences(&[fences[slot]]).unwrap();
            for c in [off, pre] {
                device.reset_command_buffer(c, vk::CommandBufferResetFlags::empty()).unwrap();
                device.begin_command_buffer(c, &vk::CommandBufferBeginInfo::default()).unwrap();
            }
        }
        stats.gpu_ms = renderer.gpu_ms();
        let touches = if env_is("MNX_APP", "settings") { Vec::new() } else { kb_touches(frame, frames, width as f32, height as f32) };
        let keys: Vec<mnx_glass::input::Key> = Vec::new();
        let platform: &dyn Platform = &script_platform;
        let input = FrameInput { touches: &touches, dt, time: frame as f32 * dt, width, height, stats: &stats, keys: &keys, platform };
        renderer.scene.begin();
        demo.frame(&input, &mut renderer.scene);
        renderer.record_offscreen(core, &sc, &OffscreenCtx { cmd: off, slot }).expect("offscreen");
        renderer.record_present(core, &sc, &PresentCtx { cmd: pre, slot, image_index }).expect("present");
        unsafe {
            device.end_command_buffer(off).unwrap();
            device.end_command_buffer(pre).unwrap();
            let c = [off, pre];
            let submit = vk::SubmitInfo::default().command_buffers(&c);
            device.queue_submit(core.queue, &[submit], fences[slot]).unwrap();
        }
        last_image = image_index as usize;
    }
    unsafe { device.device_wait_idle().unwrap() };
    println!("instances last frame: {}, gpu ms: {:?}", renderer.scene.list.items.len(), renderer.gpu_ms());

    let mut readback = MappedBuffer::new(core, (width * height * 4) as u64, vk::BufferUsageFlags::TRANSFER_DST).unwrap();
    unsafe {
        let cmd = cmds[0];
        device.reset_command_buffer(cmd, vk::CommandBufferResetFlags::empty()).unwrap();
        device.begin_command_buffer(cmd, &vk::CommandBufferBeginInfo::default()).unwrap();
        let barrier = vk::ImageMemoryBarrier::default()
            .old_layout(vk::ImageLayout::PRESENT_SRC_KHR)
            .new_layout(vk::ImageLayout::TRANSFER_SRC_OPTIMAL)
            .src_access_mask(vk::AccessFlags::COLOR_ATTACHMENT_WRITE)
            .dst_access_mask(vk::AccessFlags::TRANSFER_READ)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .image(targets[last_image].image)
            .subresource_range(color_range());
        device.cmd_pipeline_barrier(cmd, vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT, vk::PipelineStageFlags::TRANSFER,
            vk::DependencyFlags::empty(), &[], &[], &[barrier]);
        let region = vk::BufferImageCopy::default()
            .image_subresource(vk::ImageSubresourceLayers { aspect_mask: vk::ImageAspectFlags::COLOR, mip_level: 0, base_array_layer: 0, layer_count: 1 })
            .image_extent(vk::Extent3D { width, height, depth: 1 });
        device.cmd_copy_image_to_buffer(cmd, targets[last_image].image, vk::ImageLayout::TRANSFER_SRC_OPTIMAL, readback.buffer, &[region]);
        device.end_command_buffer(cmd).unwrap();
        let c = [cmd];
        device.queue_submit(core.queue, &[vk::SubmitInfo::default().command_buffers(&c)], vk::Fence::null()).unwrap();
        device.queue_wait_idle(core.queue).unwrap();
    }

    let mut file = std::io::BufWriter::new(std::fs::File::create(&out_path).unwrap());
    write!(file, "P6\n{width} {height}\n255\n").unwrap();
    for px in readback.bytes().chunks_exact(4) {
        file.write_all(&px[..3]).unwrap();
    }
    drop(file);
    println!("wrote {out_path}");

    readback.destroy(device);
    renderer.destroy(device);
    unsafe {
        for f in fences {
            device.destroy_fence(f, None);
        }
        device.destroy_command_pool(pool, None);
    }
    for t in &mut targets {
        t.destroy(device);
    }

    let errors = hl.validation_errors();
    println!("validation errors: {errors}");
    if errors > 0 {
        std::process::exit(1);
    }
}
