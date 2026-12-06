// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! JNI entry points of `com.mnx.keyboard.MnxIme`, the only Kotlin class.
//! That class holds no logic: it forwards every Android callback here, and
//! Rust builds the view, reads the editor info and the touch events itself.

use crate::android::ime::{ImePlatform, ImeSink, Service};
use crate::android::runner::{self, Handle, Msg};
use crate::board::Enter;
use crate::KeyboardApp;
use jni::objects::{JObject, JString, JValue};
use jni::refs::Reference;
use jni::sys::jint;
use jni::{jni_sig, jni_str, Env, EnvUnowned};
use mnx_glass::input::{Phase, Touch};
use ndk::native_window::NativeWindow;
use std::path::PathBuf;
use std::sync::atomic::{AtomicI32, AtomicU8, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub(crate) type JResult<T> = Result<T, jni::errors::Error>;

struct Host {
    tx: Handle,
    dark: Arc<AtomicU8>,
    /// Editor action to perform on Return (-1: plain new line).
    enter: Arc<AtomicI32>,
}

static HOST: Mutex<Option<Host>> = Mutex::new(None);

fn send(msg: Msg) {
    if let Ok(g) = HOST.lock() {
        if let Some(h) = g.as_ref() {
            let _ = h.tx.send(msg);
        }
    }
}

pub(crate) fn int_field(env: &mut Env, obj: &JObject, name: &'static str) -> JResult<jint> {
    let v = match name {
        "imeOptions" => env.get_field(obj, jni_str!("imeOptions"), jni_sig!("I"))?,
        "inputType" => env.get_field(obj, jni_str!("inputType"), jni_sig!("I"))?,
        "uiMode" => env.get_field(obj, jni_str!("uiMode"), jni_sig!("I"))?,
        "widthPixels" => env.get_field(obj, jni_str!("widthPixels"), jni_sig!("I"))?,
        _ => env.get_field(obj, jni_str!("heightPixels"), jni_sig!("I"))?,
    };
    v.i()
}

pub(crate) fn resources<'l>(env: &mut Env<'l>, service: &JObject) -> JResult<JObject<'l>> {
    env.call_method(service, jni_str!("getResources"), jni_sig!("()Landroid/content/res/Resources;"), &[])?.l()
}

/// 1 dark, 2 light, from the system configuration.
pub(crate) fn dark_flag(env: &mut Env, service: &JObject) -> JResult<u8> {
    let res = resources(env, service)?;
    let conf = env.call_method(&res, jni_str!("getConfiguration"), jni_sig!("()Landroid/content/res/Configuration;"), &[])?.l()?;
    let night = int_field(env, &conf, "uiMode")? & 0x30;
    Ok(if night == 0x20 { 1 } else { 2 })
}

pub(crate) fn files_dir(env: &mut Env, service: &JObject) -> JResult<PathBuf> {
    let dir = env.call_method(service, jni_str!("getFilesDir"), jni_sig!("()Ljava/io/File;"), &[])?.l()?;
    let path = env.call_method(&dir, jni_str!("getAbsolutePath"), jni_sig!("()Ljava/lang/String;"), &[])?.l()?;
    let path = env.cast_local::<JString>(path)?;
    Ok(PathBuf::from(path.try_to_string(env)?))
}

/// Starts the render thread (once per process).
#[no_mangle]
pub extern "system" fn Java_com_mnx_keyboard_MnxIme_nativeCreate<'a>(mut env: EnvUnowned<'a>, service: JObject<'a>) {
    let outcome = env.with_env(|env| -> JResult<()> {
        let mut host = HOST.lock().map_err(|_| jni::errors::Error::NullPtr("host lock"))?;
        if host.is_some() {
            return Ok(());
        }
        let data = files_dir(env, &service)?;
        let cfg = crate::settings::load(&data);
        crate::applog::init(&data, cfg.logs);
        mnx_glass::vk::cache::set_dir(cfg.cache.then(|| data.clone()));
        log::info!("nativeCreate: v{}.{}, files {}", crate::VERSION, crate::BUILD, data.display());
        let dark = dark_flag(env, &service)?;
        let svc = Arc::new(Service::new(env, service)?);
        let dark_flag = Arc::new(AtomicU8::new(dark));
        let enter = Arc::new(AtomicI32::new(-1));
        let (tx, rx) = channel();
        let (svc2, dark2, enter2) = (svc.clone(), dark_flag.clone(), enter.clone());
        std::thread::Builder::new()
            .name("mnx-render".into())
            .spawn(move || {
                let app = KeyboardApp::new(Box::new(ImeSink(svc2.clone(), enter2)));
                let platform = Box::new(ImePlatform { service: svc2, dark: dark2, data });
                runner::run(rx, Box::new(app), platform, mnx_glass::glass::GlassConfig { atlas_size: 1024, glyph_band: 512, max_instances: 1024, ..mnx_glass::glass::GlassConfig::compact() });
            })
            .map_err(|_| jni::errors::Error::NullPtr("thread"))?;
        *host = Some(Host { tx, dark: dark_flag, enter });
        log::info!("render thread started");
        Ok(())
    });
    outcome.resolve::<jni::errors::ThrowRuntimeExAndDefault>()
}

/// Builds the SurfaceView the keyboard is drawn on and wires the service as its listener.
#[no_mangle]
pub extern "system" fn Java_com_mnx_keyboard_MnxIme_nativeView<'a>(mut env: EnvUnowned<'a>, service: JObject<'a>) -> JObject<'a> {
    let outcome = env.with_env(|env| -> JResult<JObject<'a>> {
        log::info!("nativeView");
        let view = env.new_object(jni_str!("android/view/SurfaceView"), jni_sig!("(Landroid/content/Context;)V"), &[JValue::Object(&service)])?;
        let holder = env.call_method(&view, jni_str!("getHolder"), jni_sig!("()Landroid/view/SurfaceHolder;"), &[])?.l()?;
        // Window blur (Android 12+): the service asks the system for it, and only then do we make
        // the surface translucent and the swapchain premultiplied; otherwise the old opaque path.
        let want = crate::settings::get().blur;
        let state = env.call_method(&service, jni_str!("blurState"), jni_sig!("()I"), &[]).and_then(|v| v.i()).unwrap_or(2);
        let ok = want && state == 0;
        // 1 active, 2 switched off here, 3 needs Android 12, 4 blocked by the phone
        let reason = if !want { 2 } else { match state { 0 => 1, 1 => 3, _ => 4 } };
        crate::settings::SEE_REASON.store(reason, Ordering::Relaxed);
        crate::settings::SEE_THROUGH.store(ok, Ordering::Relaxed);
        mnx_glass::vk::swapchain::TRANSPARENT.store(ok, Ordering::Relaxed);
        // PixelFormat.TRANSLUCENT -3, OPAQUE -1
        env.call_method(&holder, jni_str!("setFormat"), jni_sig!("(I)V"), &[JValue::Int(if ok { -3 } else { -1 })])?;
        log::info!("see-through keyboard: wanted {want}, system allows {ok}");
        env.call_method(&holder, jni_str!("addCallback"), jni_sig!("(Landroid/view/SurfaceHolder$Callback;)V"), &[JValue::Object(&service)])?;
        env.call_method(&view, jni_str!("setOnTouchListener"), jni_sig!("(Landroid/view/View$OnTouchListener;)V"), &[JValue::Object(&service)])?;
        // same proportions as the layout (360 x 280) in portrait, about half the screen in landscape
        let res = resources(env, &service)?;
        let dm = env.call_method(&res, jni_str!("getDisplayMetrics"), jni_sig!("()Landroid/util/DisplayMetrics;"), &[])?.l()?;
        let (w, h) = (int_field(env, &dm, "widthPixels")?, int_field(env, &dm, "heightPixels")?);
        let height = if w > h { (h as f32 * 0.52) as jint } else { (w as f32 * 0.778) as jint };
        // The service re-adds the returned view with WRAP_CONTENT height, which turns a bare SurfaceView
        // into a full-screen one. A FrameLayout root wraps its child, so the child's fixed height survives.
        let root = env.new_object(jni_str!("android/widget/FrameLayout"), jni_sig!("(Landroid/content/Context;)V"), &[JValue::Object(&service)])?;
        let params = env.new_object(jni_str!("android/widget/FrameLayout$LayoutParams"), jni_sig!("(II)V"), &[JValue::Int(-1), JValue::Int(height)])?;
        env.call_method(&root, jni_str!("addView"), jni_sig!("(Landroid/view/View;Landroid/view/ViewGroup$LayoutParams;)V"), &[JValue::Object(&view), JValue::Object(&params)])?;
        log::info!("keyboard view height {height}px (screen {w}x{h})");
        let _ = env.call_method(&service, jni_str!("applyBlur"), jni_sig!("(Z)V"), &[JValue::Bool(ok)]);
        let view = root;
        Ok(view)
    });
    outcome.resolve::<jni::errors::ThrowRuntimeExAndDefault>()
}

/// A text field took the keyboard: read what it asks for and show.
#[no_mangle]
pub extern "system" fn Java_com_mnx_keyboard_MnxIme_nativeStart<'a>(mut env: EnvUnowned<'a>, service: JObject<'a>, info: JObject<'a>) {
    let outcome = env.with_env(|env| -> JResult<()> {
        log::info!("nativeStart");
        let options = int_field(env, &info, "imeOptions")?;
        let input = int_field(env, &info, "inputType")?;
        // EditorInfo: IME_MASK_ACTION 0xff; NONE 1, PREVIOUS 7, UNSPECIFIED 0 mean "new line"
        let action = options & 0xff;
        let no_action = options & 0x4000_0000 != 0 || matches!(action, 0 | 1 | 7);
        let (kind, code) = match (no_action, action) {
            (true, _) => (Enter::NewLine, -1),
            (false, 2) => (Enter::Go, 2),
            (false, 3) => (Enter::Search, 3),
            (false, 4) => (Enter::Send, 4),
            (false, 5) => (Enter::Next, 5),
            (false, _) => (Enter::Done, action),
        };
        let ic = env.call_method(&service, jni_str!("getCurrentInputConnection"), jni_sig!("()Landroid/view/inputmethod/InputConnection;"), &[])?.l()?;
        let caps = if ic.is_null() { 0 } else { env.call_method(&ic, jni_str!("getCursorCapsMode"), jni_sig!("(I)I"), &[JValue::Int(input)])?.i()? };
        let class = input & 0xf; // TYPE_CLASS_NUMBER 2, TYPE_CLASS_PHONE 3
        let dark = dark_flag(env, &service)?;
        if let Ok(g) = HOST.lock() {
            if let Some(h) = g.as_ref() {
                h.enter.store(code, Ordering::Relaxed);
                h.dark.store(dark, Ordering::Relaxed);
            }
        }
        send(Msg::Start { enter: kind, caps: caps != 0, numeric: class == 2 || class == 3 });
        send(Msg::Visible(true));
        Ok(())
    });
    outcome.resolve::<jni::errors::ThrowRuntimeExAndDefault>()
}

#[no_mangle]
pub extern "system" fn Java_com_mnx_keyboard_MnxIme_nativeStop<'a>(_env: EnvUnowned<'a>, _service: JObject<'a>) {
    send(Msg::Visible(false));
}

/// The system theme may have changed.
#[no_mangle]
pub extern "system" fn Java_com_mnx_keyboard_MnxIme_nativeConfig<'a>(mut env: EnvUnowned<'a>, service: JObject<'a>) {
    let outcome = env.with_env(|env| -> JResult<()> {
        let dark = dark_flag(env, &service)?;
        if let Ok(g) = HOST.lock() {
            if let Some(h) = g.as_ref() {
                h.dark.store(dark, Ordering::Relaxed);
            }
        }
        send(Msg::Wake);
        Ok(())
    });
    outcome.resolve::<jni::errors::ThrowRuntimeExAndDefault>()
}

/// A new surface (or null when it was destroyed).
#[no_mangle]
pub extern "system" fn Java_com_mnx_keyboard_MnxIme_nativeSurface<'a>(mut env: EnvUnowned<'a>, _service: JObject<'a>, surface: JObject<'a>) {
    let outcome = env.with_env(|env| -> JResult<()> {
        log::info!("nativeSurface null={}", surface.is_null());
        if surface.is_null() {
            // wait until the render thread let go of the old surface (it may be mid-frame)
            let (ack, done) = channel();
            send(Msg::SurfaceGone(ack));
            let _ = done.recv_timeout(Duration::from_millis(700));
            return Ok(());
        }
        // SAFETY: both pointers are valid for this call; the window takes its own reference.
        if let Some(window) = unsafe { NativeWindow::from_surface(env.get_raw() as *mut _, surface.as_raw() as *mut _) } {
            send(Msg::Surface(window));
        }
        Ok(())
    });
    outcome.resolve::<jni::errors::ThrowRuntimeExAndDefault>()
}

/// Reads a MotionEvent and forwards one touch per pointer that changed.
#[no_mangle]
pub extern "system" fn Java_com_mnx_keyboard_MnxIme_nativeTouch<'a>(mut env: EnvUnowned<'a>, _service: JObject<'a>, event: JObject<'a>) {
    let outcome = env.with_env(|env| -> JResult<()> {
        let action = env.call_method(&event, jni_str!("getActionMasked"), jni_sig!("()I"), &[])?.i()?;
        let index = env.call_method(&event, jni_str!("getActionIndex"), jni_sig!("()I"), &[])?.i()?;
        let count = env.call_method(&event, jni_str!("getPointerCount"), jni_sig!("()I"), &[])?.i()?;
        // MotionEvent: DOWN 0, UP 1, MOVE 2, CANCEL 3, POINTER_DOWN 5, POINTER_UP 6
        let (phase, all) = match action {
            0 | 5 => (Phase::Down, false),
            2 => (Phase::Move, true),
            1 | 6 => (Phase::Up, false),
            3 => (Phase::Up, true),
            _ => return Ok(()),
        };
        let range = if all { 0..count } else { index..index + 1 };
        for i in range {
            let id = env.call_method(&event, jni_str!("getPointerId"), jni_sig!("(I)I"), &[JValue::Int(i)])?.i()?;
            let x = env.call_method(&event, jni_str!("getX"), jni_sig!("(I)F"), &[JValue::Int(i)])?.f()?;
            let y = env.call_method(&event, jni_str!("getY"), jni_sig!("(I)F"), &[JValue::Int(i)])?.f()?;
            send(Msg::Touch(Touch { id, x, y, phase }));
        }
        Ok(())
    });
    outcome.resolve::<jni::errors::ThrowRuntimeExAndDefault>()
}

#[no_mangle]
pub extern "system" fn Java_com_mnx_keyboard_MnxIme_nativeDestroy<'a>(_env: EnvUnowned<'a>, _service: JObject<'a>) {
    if let Ok(mut g) = HOST.lock() {
        if let Some(h) = g.take() {
            let _ = h.tx.send(Msg::Stop);
        }
    }
}
