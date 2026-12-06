// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! JNI calls on the Activity: permission check / request, haptic tick and finish.
//! Takes raw VM / activity pointers so it builds (and is checked) on any host.

use std::ffi::c_void;
use jni::objects::{JObject, JObjectArray, JValue};
use jni::{jni_sig, jni_str, sys, Env, JavaVM};

/// The process's Java VM and the running Activity (a global reference).
#[derive(Clone, Copy)]
pub struct Jvm {
    pub vm: *mut c_void,
    pub activity: *mut c_void,
}

fn with_activity<T>(j: Jvm, f: impl FnOnce(&mut Env, &JObject) -> jni::errors::Result<T>) -> Option<T> {
    if j.vm.is_null() || j.activity.is_null() {
        return None;
    }
    let vm = unsafe { JavaVM::from_raw(j.vm as *mut sys::JavaVM) };
    let r = vm.attach_current_thread(|env| {
        let activity = unsafe { JObject::from_raw(env, j.activity as sys::jobject) };
        f(env, &activity)
    });
    r.map_err(|e| log::warn!("jni: {e}")).ok()
}

pub fn has_permission(j: Jvm, name: &str) -> bool {
    with_activity(j, |env, act| {
        let s = env.new_string(name)?;
        env.call_method(act, jni_str!("checkSelfPermission"), jni_sig!("(Ljava/lang/String;)I"), &[JValue::Object(&s)])?.i()
    })
    .is_some_and(|code| code == 0)
}

pub fn request_permission(j: Jvm, name: &str) {
    with_activity(j, |env, act| {
        let s = env.new_string(name)?;
        let arr: JObjectArray = env.new_object_array(1, jni_str!("java/lang/String"), JObject::null())?;
        arr.set_element(env, 0, &s)?;
        env.call_method(act, jni_str!("requestPermissions"), jni_sig!("([Ljava/lang/String;I)V"), &[JValue::Object(&arr), JValue::Int(1)])?;
        Ok(())
    });
}

pub fn finish(j: Jvm) {
    with_activity(j, |env, act| {
        env.call_method(act, jni_str!("finish"), jni_sig!("()V"), &[])?;
        Ok(())
    });
}

/// Asks the window's decor view for a haptic tick (android.view.HapticFeedbackConstants value).
pub fn haptic(j: Jvm, constant: i32) {
    with_activity(j, |env, act| {
        let window = env.call_method(act, jni_str!("getWindow"), jni_sig!("()Landroid/view/Window;"), &[])?.l()?;
        let view = env.call_method(&window, jni_str!("getDecorView"), jni_sig!("()Landroid/view/View;"), &[])?.l()?;
        env.call_method(&view, jni_str!("performHapticFeedback"), jni_sig!("(I)Z"), &[JValue::Int(constant)])?.z()?;
        Ok(())
    });
}

/// HapticFeedbackConstants values (the Confirm / Reject pair needs Android 11, our floor is 15).
pub const HAPTIC_KEYBOARD_TAP: i32 = 3;
pub const HAPTIC_CONFIRM: i32 = 16;
pub const HAPTIC_REJECT: i32 = 17;
