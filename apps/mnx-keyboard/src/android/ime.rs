// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Calls back into the Kotlin service: typing into the field, haptics.
//! Every call attaches the calling thread (the render thread) to the VM.

use crate::sink::{Action, Sink};
use jni::objects::{JObject, JValue};
use jni::refs::Global;
use jni::{jni_sig, jni_str, Env, JavaVM};
use mnx_glass::platform::{Haptic, Platform};
use std::path::PathBuf;
use std::sync::atomic::{AtomicI32, AtomicU8, Ordering};
use std::sync::Arc;

/// The Kotlin InputMethodService (a global reference) and the VM it lives in.
pub struct Service {
    vm: JavaVM,
    obj: Global<JObject<'static>>,
}

impl Service {
    pub fn new(env: &mut Env, service: JObject) -> jni::errors::Result<Self> {
        let vm = env.get_java_vm()?;
        let obj = env.new_global_ref(service)?;
        Ok(Self { vm, obj })
    }

    fn call(&self, f: impl FnOnce(&mut Env, &JObject) -> jni::errors::Result<()>) {
        let r: jni::errors::Result<()> = self.vm.attach_current_thread(|env| f(env, &self.obj));
        if let Err(e) = r {
            log::warn!("jni call failed: {e}");
        }
    }

    pub fn commit_text(&self, text: &str) {
        self.call(|env, o| {
            let s = env.new_string(text)?;
            env.call_method(o, jni_str!("commitText"), jni_sig!("(Ljava/lang/String;)V"), &[JValue::Object(&s)])?;
            Ok(())
        });
    }

    fn call_void(&self, name: &'static str) {
        self.call(|env, o| {
            match name {
                "backspace" => env.call_method(o, jni_str!("backspace"), jni_sig!("()V"), &[])?,
                _ => env.call_method(o, jni_str!("switchKeyboard"), jni_sig!("()V"), &[])?,
            };
            Ok(())
        });
    }

    /// `code` is the editor action to perform, or -1 for a plain new line.
    pub fn enter(&self, code: i32) {
        self.call(|env, o| {
            env.call_method(o, jni_str!("enter"), jni_sig!("(I)V"), &[JValue::Int(code)])?;
            Ok(())
        });
    }

    /// RGBA pixels of an emoji from the system font (Kotlin draws it, any thread).
    pub fn emoji(&self, text: &str, px: u32) -> Option<Vec<u8>> {
        let mut out = None;
        self.call(|env, o| {
            let s = env.new_string(text)?;
            let arr = env.call_method(o, jni_str!("emoji"), jni_sig!("(Ljava/lang/String;I)[B"), &[JValue::Object(&s), JValue::Int(px as i32)])?.l()?;
            let barr = jni::objects::JByteArray::cast_local(env, arr)?;
            let bytes = env.convert_byte_array(&barr)?;
            out = Some(bytes);
            Ok(())
        });
        out
    }

    pub fn menu(&self, id: i32) {
        self.call(|env, o| {
            env.call_method(o, jni_str!("menu"), jni_sig!("(I)V"), &[JValue::Int(id)])?;
            Ok(())
        });
    }

    pub fn haptic(&self, constant: i32) {
        self.call(|env, o| {
            env.call_method(o, jni_str!("haptic"), jni_sig!("(I)V"), &[JValue::Int(constant)])?;
            Ok(())
        });
    }
}

/// Types into the field; `enter` holds the editor action of the current field (-1: new line).
pub struct ImeSink(pub Arc<Service>, pub Arc<AtomicI32>);

impl Sink for ImeSink {
    fn send(&mut self, action: Action) {
        match action {
            Action::Commit(s) => self.0.commit_text(&s),
            Action::Backspace => self.0.call_void("backspace"),
            Action::Enter => self.0.enter(self.1.load(Ordering::Relaxed)),
            Action::SwitchIme => self.0.call_void("switch"),
            Action::Menu(m) => self.0.menu(m.android_id()),
        }
    }
}

/// Platform seen by the app: haptics through the service, theme from Kotlin.
pub struct ImePlatform {
    pub service: Arc<Service>,
    /// 0 unknown, 1 dark, 2 light (set by the service from the system configuration).
    pub dark: Arc<AtomicU8>,
    pub data: PathBuf,
}

impl Platform for ImePlatform {
    fn show_keyboard(&self, _show: bool) {}

    fn has_permission(&self, _name: &str) -> bool {
        true
    }

    fn request_permission(&self, _name: &str) {}

    fn haptic(&self, kind: Haptic) {
        if !crate::settings::get().haptics {
            return;
        }
        // android.view.HapticFeedbackConstants: KEYBOARD_TAP 3, CONFIRM 16, REJECT 17
        let code = match kind {
            Haptic::Tap => 3,
            Haptic::Confirm => 16,
            Haptic::Reject => 17,
        };
        self.service.haptic(code);
    }

    fn data_dir(&self) -> Option<PathBuf> {
        Some(self.data.clone())
    }

    fn emoji_bitmap(&self, text: &str, px: u32) -> Option<Vec<u8>> {
        self.service.emoji(text, px)
    }

    fn system_dark(&self) -> Option<bool> {
        match crate::settings::get().theme {
            crate::settings::Theme::Dark => return Some(true),
            crate::settings::Theme::Light => return Some(false),
            crate::settings::Theme::Auto => {}
        }
        match self.dark.load(Ordering::Relaxed) {
            1 => Some(true),
            2 => Some(false),
            _ => None,
        }
    }
}
