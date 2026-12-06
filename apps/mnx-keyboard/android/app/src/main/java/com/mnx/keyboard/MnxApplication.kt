// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
package com.mnx.keyboard

import android.app.Application

/** Writes any uncaught Java exception to a file before the process dies, for the next launch to show. */
class MnxApplication : Application() {
    override fun onCreate() {
        super.onCreate()
        val previous = Thread.getDefaultUncaughtExceptionHandler()
        Thread.setDefaultUncaughtExceptionHandler { thread, error ->
            Report.record(filesDir, error, "thread ${thread.name}")
            previous?.uncaughtException(thread, error)
        }
    }
}
