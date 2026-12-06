// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Device tilt from the gravity sensor (accelerometer when there is none),
//! read without blocking on the app thread's looper.

use ndk_sys as sys;
use std::ptr;

pub struct Sensors {
    manager: *mut sys::ASensorManager,
    queue: *mut sys::ASensorEventQueue,
    last: Option<[f32; 3]>,
}

const PACKAGE: &[u8] = b"mnx.glass\0";
const RATE_US: i32 = 16_000;

impl Sensors {
    pub fn open() -> Option<Self> {
        unsafe {
            let manager = sys::ASensorManager_getInstanceForPackage(PACKAGE.as_ptr().cast());
            if manager.is_null() {
                return None;
            }
            let mut sensor = sys::ASensorManager_getDefaultSensor(manager, sys::ASENSOR_TYPE_GRAVITY as i32);
            if sensor.is_null() {
                sensor = sys::ASensorManager_getDefaultSensor(manager, sys::ASENSOR_TYPE_ACCELEROMETER as i32);
            }
            if sensor.is_null() {
                return None;
            }
            let mut looper = sys::ALooper_forThread();
            if looper.is_null() {
                looper = sys::ALooper_prepare(sys::ALOOPER_PREPARE_ALLOW_NON_CALLBACKS as i32);
            }
            let queue = sys::ASensorManager_createEventQueue(manager, looper, 7, None, ptr::null_mut());
            if queue.is_null() {
                return None;
            }
            sys::ASensorEventQueue_enableSensor(queue, sensor);
            sys::ASensorEventQueue_setEventRate(queue, sensor, RATE_US);
            Some(Self { manager, queue, last: None })
        }
    }

    /// Latest gravity vector in m/s^2 (device axes), draining queued events.
    pub fn poll(&mut self) -> Option<[f32; 3]> {
        let mut buf: [sys::ASensorEvent; 8] = unsafe { std::mem::zeroed() };
        loop {
            let n = unsafe { sys::ASensorEventQueue_getEvents(self.queue, buf.as_mut_ptr(), buf.len()) };
            if n <= 0 {
                break;
            }
            let e = &buf[n as usize - 1];
            let d = unsafe { e.__bindgen_anon_1.__bindgen_anon_1.data };
            self.last = Some([d[0], d[1], d[2]]);
        }
        self.last
    }
}

impl Drop for Sensors {
    fn drop(&mut self) {
        unsafe {
            sys::ASensorManager_destroyEventQueue(self.manager, self.queue);
        }
    }
}
