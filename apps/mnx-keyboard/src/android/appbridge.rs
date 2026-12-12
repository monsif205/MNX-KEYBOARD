// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! JNI entry points of `com.mnx.keyboard.MnxApp`, the settings activity.
//! Same idea as the keyboard bridge: the Kotlin class only forwards; Rust
//! builds the view, draws the screen and talks to the phone through `AndroidHost`.

use crate::android::bridge::{dark_flag, files_dir, JResult};
use crate::android::runner::{self, Handle, Msg};
use crate::host::Host;
use crate::settings_app::SettingsApp;
use jni::objects::{JObject, JString, JValue};
use jni::refs::{Global, Reference};
use jni::{jni_sig, jni_str, Env, EnvUnowned, JavaVM};
use mnx_glass::input::{Phase, Touch};
use mnx_glass::platform::Platform;
use ndk::native_window::NativeWindow;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const PACKAGE: &str = "com.mnx.keyboard";

/// The phone, seen from the settings screen. Every call attaches the calling thread.
pub struct AndroidHost {
    vm: JavaVM,
    act: Arc<Global<JObject<'static>>>,
    data: PathBuf,
}

impl AndroidHost {
    fn run<R>(&self, default: R, what: &str, f: impl FnOnce(&mut Env, &JObject) -> JResult<R>) -> R {
        match self.vm.attach_current_thread(|env| f(env, &self.act)) {
            Ok(v) => v,
            Err(e) => {
                log::warn!("host {what} failed: {e}");
                default
            }
        }
    }
}

fn secure(env: &mut Env, act: &JObject, key: &str) -> JResult<String> {
    let cr = env.call_method(act, jni_str!("getContentResolver"), jni_sig!("()Landroid/content/ContentResolver;"), &[])?.l()?;
    let k = env.new_string(key)?;
    let v = env
        .call_static_method(
            jni_str!("android/provider/Settings$Secure"),
            jni_str!("getString"),
            jni_sig!("(Landroid/content/ContentResolver;Ljava/lang/String;)Ljava/lang/String;"),
            &[JValue::Object(&cr), JValue::Object(&k)],
        )?
        .l()?;
    if v.is_null() {
        return Ok(String::new());
    }
    let v = env.cast_local::<JString>(v)?;
    v.try_to_string(env)
}

fn start_action(env: &mut Env, act: &JObject, action: &str, uri: Option<&str>) -> JResult<()> {
    let a = env.new_string(action)?;
    let intent = env.new_object(jni_str!("android/content/Intent"), jni_sig!("(Ljava/lang/String;)V"), &[JValue::Object(&a)])?;
    if let Some(u) = uri {
        let us = env.new_string(u)?;
        let uri = env
            .call_static_method(jni_str!("android/net/Uri"), jni_str!("parse"), jni_sig!("(Ljava/lang/String;)Landroid/net/Uri;"), &[JValue::Object(&us)])?
            .l()?;
        env.call_method(&intent, jni_str!("setData"), jni_sig!("(Landroid/net/Uri;)Landroid/content/Intent;"), &[JValue::Object(&uri)])?;
    }
    env.call_method(act, jni_str!("startActivity"), jni_sig!("(Landroid/content/Intent;)V"), &[JValue::Object(&intent)])?;
    Ok(())
}

fn package_manager<'l>(env: &mut Env<'l>, act: &JObject) -> JResult<JObject<'l>> {
    env.call_method(act, jni_str!("getPackageManager"), jni_sig!("()Landroid/content/pm/PackageManager;"), &[])?.l()
}

/// Streams the APK into a package-installer session and commits it. The system
/// then answers on the activity (see `handle_intent`).
fn install_apk(env: &mut Env, act: &JObject, apk: &Path) -> JResult<()> {
    let pm = package_manager(env, act)?;
    let installer = env.call_method(&pm, jni_str!("getPackageInstaller"), jni_sig!("()Landroid/content/pm/PackageInstaller;"), &[])?.l()?;
    // SessionParams(MODE_FULL_INSTALL)
    let params = env.new_object(jni_str!("android/content/pm/PackageInstaller$SessionParams"), jni_sig!("(I)V"), &[JValue::Int(1)])?;
    let id = env
        .call_method(&installer, jni_str!("createSession"), jni_sig!("(Landroid/content/pm/PackageInstaller$SessionParams;)I"), &[JValue::Object(&params)])?
        .i()?;
    let session = env
        .call_method(&installer, jni_str!("openSession"), jni_sig!("(I)Landroid/content/pm/PackageInstaller$Session;"), &[JValue::Int(id)])?
        .l()?;
    let name = env.new_string("mnx")?;
    let out = env
        .call_method(
            &session,
            jni_str!("openWrite"),
            jni_sig!("(Ljava/lang/String;JJ)Ljava/io/OutputStream;"),
            &[JValue::Object(&name), JValue::Long(0), JValue::Long(-1)],
        )?
        .l()?;
    let mut file = std::fs::File::open(apk).map_err(|_| jni::errors::Error::NullPtr("apk open"))?;
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).map_err(|_| jni::errors::Error::NullPtr("apk read"))?;
        if n == 0 {
            break;
        }
        let arr = env.byte_array_from_slice(&buf[..n])?;
        env.call_method(&out, jni_str!("write"), jni_sig!("([BII)V"), &[JValue::Object(&arr), JValue::Int(0), JValue::Int(n as i32)])?;
    }
    env.call_method(&session, jni_str!("fsync"), jni_sig!("(Ljava/io/OutputStream;)V"), &[JValue::Object(&out)])?;
    env.call_method(&out, jni_str!("close"), jni_sig!("()V"), &[])?;

    // the result comes back to this activity (singleTop) as a new intent
    let class = env.call_method(act, jni_str!("getClass"), jni_sig!("()Ljava/lang/Class;"), &[])?.l()?;
    let intent = env.new_object(
        jni_str!("android/content/Intent"),
        jni_sig!("(Landroid/content/Context;Ljava/lang/Class;)V"),
        &[JValue::Object(act), JValue::Object(&class)],
    )?;
    let action = env.new_string("com.mnx.keyboard.INSTALL_RESULT")?;
    env.call_method(&intent, jni_str!("setAction"), jni_sig!("(Ljava/lang/String;)Landroid/content/Intent;"), &[JValue::Object(&action)])?;
    // FLAG_MUTABLE (the system adds extras) | FLAG_UPDATE_CURRENT
    let pending = env
        .call_static_method(
            jni_str!("android/app/PendingIntent"),
            jni_str!("getActivity"),
            jni_sig!("(Landroid/content/Context;ILandroid/content/Intent;I)Landroid/app/PendingIntent;"),
            &[JValue::Object(act), JValue::Int(id), JValue::Object(&intent), JValue::Int(0x0200_0000 | 0x0800_0000)],
        )?
        .l()?;
    let sender = env.call_method(&pending, jni_str!("getIntentSender"), jni_sig!("()Landroid/content/IntentSender;"), &[])?.l()?;
    env.call_method(&session, jni_str!("commit"), jni_sig!("(Landroid/content/IntentSender;)V"), &[JValue::Object(&sender)])?;
    log::info!("update: install session {id} committed");
    Ok(())
}

impl Host for AndroidHost {
    fn ime_enabled(&self) -> bool {
        // the settings key "enabled_input_methods" is closed to apps targeting Android 14+, so ask the manager
        self.run(false, "ime_enabled", |env, act| {
            let name = env.new_string("input_method")?;
            let imm = env.call_method(act, jni_str!("getSystemService"), jni_sig!("(Ljava/lang/String;)Ljava/lang/Object;"), &[JValue::Object(&name)])?.l()?;
            let list = env.call_method(&imm, jni_str!("getEnabledInputMethodList"), jni_sig!("()Ljava/util/List;"), &[])?.l()?;
            let n = env.call_method(&list, jni_str!("size"), jni_sig!("()I"), &[])?.i()?;
            for i in 0..n {
                let info = env.call_method(&list, jni_str!("get"), jni_sig!("(I)Ljava/lang/Object;"), &[JValue::Int(i)])?.l()?;
                let pkg = env.call_method(&info, jni_str!("getPackageName"), jni_sig!("()Ljava/lang/String;"), &[])?.l()?;
                let pkg = env.cast_local::<JString>(pkg)?;
                if pkg.try_to_string(env)? == PACKAGE {
                    return Ok(true);
                }
            }
            Ok(false)
        })
    }

    fn ime_selected(&self) -> bool {
        self.run(false, "ime_selected", |env, act| Ok(secure(env, act, "default_input_method")?.starts_with(&format!("{PACKAGE}/"))))
    }

    fn open_ime_settings(&self) {
        self.run((), "open_ime_settings", |env, act| start_action(env, act, "android.settings.INPUT_METHOD_SETTINGS", None));
    }

    fn show_ime_picker(&self) {
        self.run((), "show_ime_picker", |env, act| {
            let name = env.new_string("input_method")?;
            let imm = env.call_method(act, jni_str!("getSystemService"), jni_sig!("(Ljava/lang/String;)Ljava/lang/Object;"), &[JValue::Object(&name)])?.l()?;
            env.call_method(&imm, jni_str!("showInputMethodPicker"), jni_sig!("()V"), &[])?;
            Ok(())
        });
    }

    fn can_install(&self) -> bool {
        self.run(false, "can_install", |env, act| {
            let pm = package_manager(env, act)?;
            env.call_method(&pm, jni_str!("canRequestPackageInstalls"), jni_sig!("()Z"), &[])?.z()
        })
    }

    fn open_install_permission(&self) {
        self.run((), "open_install_permission", |env, act| {
            start_action(env, act, "android.settings.MANAGE_UNKNOWN_APP_SOURCES", Some(&format!("package:{PACKAGE}")))
        });
    }

    fn install(&self, apk: &Path) {
        let apk = apk.to_path_buf();
        let vm = self.vm.clone();
        let act = Arc::clone(&self.act);
        // copying a few MB through JNI should not stall the render thread
        let _ = std::thread::Builder::new().name("mnx-install".into()).spawn(move || {
            let r = vm.attach_current_thread(|env| install_apk(env, &act, &apk));
            if let Err(e) = r {
                log::error!("update: install failed: {e}");
            }
        });
    }

    fn bars(&self, light: bool) {
        // MnxApp.bars hops to the main thread
        self.run((), "bars", |env, act| {
            env.call_method(act, jni_str!("bars"), jni_sig!("(Z)V"), &[JValue::Bool(light)])?;
            Ok(())
        });
    }

    fn copy_text(&self, text: &str) {
        self.run((), "copy_text", |env, act| {
            let s = env.new_string(text)?;
            env.call_method(act, jni_str!("copyText"), jni_sig!("(Ljava/lang/String;)V"), &[JValue::Object(&s)])?;
            Ok(())
        });
    }

    fn open_url(&self, url: &str) {
        self.run((), "open_url", |env, act| {
            let s = env.new_string(url)?;
            env.call_method(act, jni_str!("openUrl"), jni_sig!("(Ljava/lang/String;)V"), &[JValue::Object(&s)])?;
            Ok(())
        });
    }

    fn pick_wallpaper(&self) {
        self.run((), "pick_wallpaper", |env, act| {
            env.call_method(act, jni_str!("pickWallpaper"), jni_sig!("()V"), &[])?;
            Ok(())
        });
    }

    fn ask_name(&self) {
        self.run((), "ask_name", |env, act| {
            env.call_method(act, jni_str!("askName"), jni_sig!("()V"), &[])?;
            Ok(())
        });
    }

    fn data_dir(&self) -> PathBuf {
        self.data.clone()
    }
}

/// Platform of the settings screen: only the theme matters.
struct AppPlatform {
    dark: Arc<AtomicU8>,
    data: PathBuf,
}

impl Platform for AppPlatform {
    fn show_keyboard(&self, _show: bool) {}
    fn has_permission(&self, _name: &str) -> bool {
        true
    }
    fn request_permission(&self, _name: &str) {}
    fn data_dir(&self) -> Option<PathBuf> {
        Some(self.data.clone())
    }
    fn system_dark(&self) -> Option<bool> {
        match self.dark.load(Ordering::Relaxed) {
            1 => Some(true),
            2 => Some(false),
            _ => None,
        }
    }
}

struct Host2 {
    tx: Handle,
    dark: Arc<AtomicU8>,
}

static HOST: Mutex<Option<Host2>> = Mutex::new(None);

fn send(msg: Msg) {
    if let Ok(g) = HOST.lock() {
        if let Some(h) = g.as_ref() {
            let _ = h.tx.send(msg);
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_com_mnx_keyboard_MnxApp_nativeCreate<'a>(mut env: EnvUnowned<'a>, activity: JObject<'a>) {
    let outcome = env.with_env(|env| -> JResult<()> {
        let mut host = HOST.lock().map_err(|_| jni::errors::Error::NullPtr("host lock"))?;
        if host.is_some() {
            return Ok(());
        }
        let data = files_dir(env, &activity)?;
        let cfg = crate::settings::load(&data);
        crate::applog::init(&data, cfg.logs);
        mnx_glass::vk::cache::set_dir(cfg.cache.then(|| data.clone()));
        let _ = std::fs::remove_file(data.join(crate::update::FILE_NAME));
        log::info!("app nativeCreate: v{}.{}", crate::VERSION, crate::BUILD);
        let dark = Arc::new(AtomicU8::new(dark_flag(env, &activity)?));
        let android_host = Arc::new(AndroidHost { vm: env.get_java_vm()?, act: Arc::new(env.new_global_ref(&activity)?), data: data.clone() });
        let (tx, rx) = channel();
        let dark2 = dark.clone();
        std::thread::Builder::new()
            .name("mnx-app-render".into())
            .spawn(move || {
                let app = SettingsApp::new(android_host);
                let platform = Box::new(AppPlatform { dark: dark2, data });
                let cfg = mnx_glass::glass::GlassConfig { max_instances: 2048, ..mnx_glass::glass::GlassConfig::compact() };
                runner::run(rx, Box::new(app), platform, cfg);
            })
            .map_err(|_| jni::errors::Error::NullPtr("thread"))?;
        *host = Some(Host2 { tx, dark });
        Ok(())
    });
    outcome.resolve::<jni::errors::ThrowRuntimeExAndDefault>()
}

/// The full-screen SurfaceView the screen is drawn on.
#[no_mangle]
pub extern "system" fn Java_com_mnx_keyboard_MnxApp_nativeView<'a>(mut env: EnvUnowned<'a>, activity: JObject<'a>) -> JObject<'a> {
    let outcome = env.with_env(|env| -> JResult<JObject<'a>> {
        log::info!("app nativeView");
        let view = env.new_object(jni_str!("android/view/SurfaceView"), jni_sig!("(Landroid/content/Context;)V"), &[JValue::Object(&activity)])?;
        let holder = env.call_method(&view, jni_str!("getHolder"), jni_sig!("()Landroid/view/SurfaceHolder;"), &[])?.l()?;
        env.call_method(&holder, jni_str!("setFormat"), jni_sig!("(I)V"), &[JValue::Int(-1)])?;
        env.call_method(&holder, jni_str!("addCallback"), jni_sig!("(Landroid/view/SurfaceHolder$Callback;)V"), &[JValue::Object(&activity)])?;
        env.call_method(&view, jni_str!("setOnTouchListener"), jni_sig!("(Landroid/view/View$OnTouchListener;)V"), &[JValue::Object(&activity)])?;
        Ok(view)
    });
    outcome.resolve::<jni::errors::ThrowRuntimeExAndDefault>()
}

#[no_mangle]
pub extern "system" fn Java_com_mnx_keyboard_MnxApp_nativeSurface<'a>(mut env: EnvUnowned<'a>, _activity: JObject<'a>, surface: JObject<'a>) {
    let outcome = env.with_env(|env| -> JResult<()> {
        log::info!("app nativeSurface null={}", surface.is_null());
        if surface.is_null() {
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

#[no_mangle]
pub extern "system" fn Java_com_mnx_keyboard_MnxApp_nativeTouch<'a>(mut env: EnvUnowned<'a>, _activity: JObject<'a>, event: JObject<'a>) {
    let outcome = env.with_env(|env| -> JResult<()> {
        let action = env.call_method(&event, jni_str!("getActionMasked"), jni_sig!("()I"), &[])?.i()?;
        let index = env.call_method(&event, jni_str!("getActionIndex"), jni_sig!("()I"), &[])?.i()?;
        let count = env.call_method(&event, jni_str!("getPointerCount"), jni_sig!("()I"), &[])?.i()?;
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

/// The activity is in front (`true`) or went away (`false`).
#[no_mangle]
pub extern "system" fn Java_com_mnx_keyboard_MnxApp_nativeVisible<'a>(mut env: EnvUnowned<'a>, activity: JObject<'a>, visible: jni::sys::jboolean) {
    let outcome = env.with_env(|env| -> JResult<()> {
        log::info!("app visible={visible}");
        if visible {
            let dark = dark_flag(env, &activity)?;
            if let Ok(g) = HOST.lock() {
                if let Some(h) = g.as_ref() {
                    h.dark.store(dark, Ordering::Relaxed);
                }
            }
            send(Msg::Resume);
        }
        send(Msg::Visible(visible));
        Ok(())
    });
    outcome.resolve::<jni::errors::ThrowRuntimeExAndDefault>()
}

/// System theme changed.
#[no_mangle]
pub extern "system" fn Java_com_mnx_keyboard_MnxApp_nativeConfig<'a>(mut env: EnvUnowned<'a>, activity: JObject<'a>) {
    let outcome = env.with_env(|env| -> JResult<()> {
        let dark = dark_flag(env, &activity)?;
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

/// The package installer answered: when it needs the user's confirmation, show that screen.
#[no_mangle]
pub extern "system" fn Java_com_mnx_keyboard_MnxApp_nativeIntent<'a>(mut env: EnvUnowned<'a>, activity: JObject<'a>, intent: JObject<'a>) {
    let outcome = env.with_env(|env| -> JResult<()> {
        let key = env.new_string("android.content.pm.extra.STATUS")?;
        let status = env.call_method(&intent, jni_str!("getIntExtra"), jni_sig!("(Ljava/lang/String;I)I"), &[JValue::Object(&key), JValue::Int(-999)])?.i()?;
        log::info!("install status {status}");
        // PackageInstaller.STATUS_PENDING_USER_ACTION = -1
        if status == -1 {
            let k = env.new_string("android.intent.extra.INTENT")?;
            let confirm = env.call_method(&intent, jni_str!("getParcelableExtra"), jni_sig!("(Ljava/lang/String;)Landroid/os/Parcelable;"), &[JValue::Object(&k)])?.l()?;
            if !confirm.is_null() {
                env.call_method(&activity, jni_str!("startActivity"), jni_sig!("(Landroid/content/Intent;)V"), &[JValue::Object(&confirm)])?;
            }
        } else if status != 0 && status != -999 {
            let k = env.new_string("android.content.pm.extra.STATUS_MESSAGE")?;
            let msg = env.call_method(&intent, jni_str!("getStringExtra"), jni_sig!("(Ljava/lang/String;)Ljava/lang/String;"), &[JValue::Object(&k)])?.l()?;
            if !msg.is_null() {
                let msg = env.cast_local::<JString>(msg)?;
                log::error!("install failed ({status}): {}", msg.try_to_string(env)?);
            }
        }
        Ok(())
    });
    outcome.resolve::<jni::errors::ThrowRuntimeExAndDefault>()
}

/// Back pressed: true when the screen handled it (closed the log page).
#[no_mangle]
pub extern "system" fn Java_com_mnx_keyboard_MnxApp_nativeBack<'a>(_env: EnvUnowned<'a>, _activity: JObject<'a>) -> jni::sys::jboolean {
    // the render thread owns the app; ask it through the channel and wait briefly
    let (ack, done) = channel();
    send(Msg::Back(ack));
    done.recv_timeout(Duration::from_millis(300)).unwrap_or(false)
}

#[no_mangle]
pub extern "system" fn Java_com_mnx_keyboard_MnxApp_nativeDestroy<'a>(_env: EnvUnowned<'a>, _activity: JObject<'a>) {
    if let Ok(mut g) = HOST.lock() {
        if let Some(h) = g.take() {
            let _ = h.tx.send(Msg::Stop);
        }
    }
}
