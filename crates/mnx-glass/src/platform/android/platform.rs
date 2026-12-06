// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Android implementation of Platform: soft keyboard through the activity,
//! permissions through JNI with a short cache so polling every frame is cheap.

use crate::platform::jni_ops::{self, Jvm};
use crate::platform::android::sensors::Sensors;
use crate::platform::{Haptic, Platform};
use android_activity::AndroidApp;
use ndk::configuration::UiModeNight;
use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

const RECHECK: Duration = Duration::from_millis(700);

pub struct AndroidPlatform {
    app: AndroidApp,
    granted: RefCell<HashMap<String, (bool, Instant)>>,
    keyboard: RefCell<bool>,
    sensors: RefCell<Option<Option<Sensors>>>,
}

pub fn jvm(app: &AndroidApp) -> Jvm {
    Jvm { vm: app.vm_as_ptr(), activity: app.activity_as_ptr() }
}

impl AndroidPlatform {
    pub fn new(app: AndroidApp) -> Self {
        Self { app, granted: RefCell::new(HashMap::new()), keyboard: RefCell::new(false), sensors: RefCell::new(None) }
    }

    /// Forget cached answers (after resume the user may have changed them).
    pub fn invalidate(&self) {
        self.granted.borrow_mut().clear();
    }
}

impl Platform for AndroidPlatform {
    fn show_keyboard(&self, show: bool) {
        if *self.keyboard.borrow() == show {
            return;
        }
        *self.keyboard.borrow_mut() = show;
        if show {
            self.app.show_soft_input(true);
        } else {
            self.app.hide_soft_input(true);
        }
    }

    fn has_permission(&self, name: &str) -> bool {
        if let Some((v, at)) = self.granted.borrow().get(name) {
            if *v || at.elapsed() < RECHECK {
                return *v;
            }
        }
        let v = jni_ops::has_permission(jvm(&self.app), name);
        self.granted.borrow_mut().insert(name.to_string(), (v, Instant::now()));
        v
    }

    fn request_permission(&self, name: &str) {
        jni_ops::request_permission(jvm(&self.app), name);
    }

    fn gravity(&self) -> Option<[f32; 3]> {
        self.sensors.borrow_mut().get_or_insert_with(Sensors::open).as_mut()?.poll()
    }

    fn haptic(&self, kind: Haptic) {
        let code = match kind {
            Haptic::Tap => jni_ops::HAPTIC_KEYBOARD_TAP,
            Haptic::Confirm => jni_ops::HAPTIC_CONFIRM,
            Haptic::Reject => jni_ops::HAPTIC_REJECT,
        };
        jni_ops::haptic(jvm(&self.app), code);
    }

    fn data_dir(&self) -> Option<std::path::PathBuf> {
        self.app.internal_data_path()
    }

    fn system_dark(&self) -> Option<bool> {
        match self.app.config().ui_mode_night() {
            UiModeNight::Yes => Some(true),
            UiModeNight::No => Some(false),
            _ => None,
        }
    }

    fn system_language(&self) -> Option<String> {
        self.app.config().language()
    }
}
