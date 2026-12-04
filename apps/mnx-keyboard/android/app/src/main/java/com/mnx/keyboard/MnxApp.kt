package com.mnx.keyboard

import android.app.Activity
import android.content.Intent
import android.content.res.Configuration
import android.os.Bundle
import android.view.MotionEvent
import android.view.Surface
import android.view.SurfaceHolder
import android.view.View

/**
 * The settings screen's host. Like MnxIme it holds no logic: Rust builds the
 * view, draws the screen, starts the system dialogs and the installer.
 * It only forwards the Android callbacks below.
 */
class MnxApp : Activity(), SurfaceHolder.Callback, View.OnTouchListener {
    private external fun nativeCreate()
    private external fun nativeView(): View
    private external fun nativeSurface(surface: Surface?)
    private external fun nativeTouch(event: MotionEvent)
    private external fun nativeVisible(visible: Boolean)
    private external fun nativeConfig()
    private external fun nativeIntent(intent: Intent)
    private external fun nativeBack(): Boolean
    private external fun nativeDestroy()

    companion object {
        init {
            System.loadLibrary("mnx_keyboard")
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        nativeCreate()
        setContentView(nativeView())
    }

    override fun onResume() {
        super.onResume()
        nativeVisible(true)
    }

    override fun onPause() {
        nativeVisible(false)
        super.onPause()
    }

    // the installer answers here (singleTop), asking for the user's confirmation
    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        nativeIntent(intent)
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        nativeConfig()
    }

    @Deprecated("Back is forwarded to Rust")
    override fun onBackPressed() {
        if (!nativeBack()) super.onBackPressed()
    }

    override fun onDestroy() {
        nativeDestroy()
        super.onDestroy()
    }

    override fun surfaceCreated(holder: SurfaceHolder) {}

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) = nativeSurface(holder.surface)

    override fun surfaceDestroyed(holder: SurfaceHolder) = nativeSurface(null)

    override fun onTouch(v: View, event: MotionEvent): Boolean {
        nativeTouch(event)
        return true
    }
}
