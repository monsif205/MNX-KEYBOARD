// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
package com.mnx.keyboard

import android.content.res.Configuration
import android.inputmethodservice.InputMethodService
import android.graphics.Bitmap
import android.graphics.Color
import android.graphics.drawable.ColorDrawable
import android.os.Build
import android.view.WindowManager
import android.graphics.Canvas
import android.graphics.Paint
import android.os.Handler
import android.os.Looper
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.Surface
import android.view.SurfaceHolder
import android.view.View
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputMethodManager

/**
 * The only Kotlin in the app. Android requires the keyboard to be a Java/Kotlin
 * InputMethodService, so this class exists; it holds no logic. Every callback is
 * forwarded to Rust (libmnx_keyboard.so), which builds the view, reads the editor
 * info and touches, draws and decides what to type. The methods at the end
 * are called back by Rust and only hop to the main thread, in order.
 */
class MnxIme : InputMethodService(), SurfaceHolder.Callback, View.OnTouchListener {
    private val main = Handler(Looper.getMainLooper())

    private external fun nativeCreate()
    private external fun nativeView(): View
    private external fun nativeStart(info: EditorInfo)
    private external fun nativeStop()
    private external fun nativeConfig()
    private external fun nativeSurface(surface: Surface?)
    private external fun nativeTouch(event: MotionEvent)
    private external fun nativeDestroy()

    companion object {
        init {
            System.loadLibrary("mnx_keyboard")
        }
    }

    override fun onCreate() {
        super.onCreate()
        nativeCreate()
    }

    private var root: View? = null

    override fun onCreateInputView(): View {
        val v = nativeView()
        root = v
        return v
    }

    // never the full-screen editor in landscape: the keyboard stays a panel at the bottom
    override fun onEvaluateFullscreenMode(): Boolean = false

    /** Same proportions as the layout: 360 x 280 in portrait, about half the screen in landscape. */
    private fun fitHeight() {
        val dm = resources.displayMetrics
        val h = if (dm.widthPixels > dm.heightPixels) (dm.heightPixels * 0.52f).toInt() else (dm.widthPixels * 0.778f).toInt()
        val child = (root as? android.view.ViewGroup)?.getChildAt(0) ?: return
        val p = child.layoutParams ?: return
        if (p.height != h) {
            p.height = h
            child.layoutParams = p
        }
    }

    override fun onStartInputView(info: EditorInfo, restarting: Boolean) {
        super.onStartInputView(info, restarting)
        nativeStart(info)
    }

    override fun onFinishInputView(finishingInput: Boolean) {
        nativeStop()
        super.onFinishInputView(finishingInput)
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        fitHeight()
        nativeConfig()
    }

    override fun onDestroy() {
        nativeDestroy()
        super.onDestroy()
    }

    override fun surfaceCreated(holder: SurfaceHolder) {}

    // the size is final here, so this is when Rust gets the surface
    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) = nativeSurface(holder.surface)

    override fun surfaceDestroyed(holder: SurfaceHolder) = nativeSurface(null)

    override fun onTouch(v: View, event: MotionEvent): Boolean {
        nativeTouch(event)
        return true
    }

    // ---- called by Rust (any thread) -------------------------------------

    fun commitText(text: String) {
        main.post { currentInputConnection?.commitText(text, 1) }
    }

    fun backspace() {
        main.post { sendDownUpKeyEvents(KeyEvent.KEYCODE_DEL) }
    }

    /** action >= 0: the field's editor action; -1: a plain new line. */
    fun enter(action: Int) {
        main.post {
            if (action >= 0) currentInputConnection?.performEditorAction(action) else sendDownUpKeyEvents(KeyEvent.KEYCODE_ENTER)
        }
    }

    fun switchKeyboard() {
        main.post {
            if (!switchToNextInputMethod(false)) getSystemService(InputMethodManager::class.java)?.showInputMethodPicker()
        }
    }

    /** 0 = the system allows blur behind the keyboard, 1 = Android older than 12, 2 = the phone turned it off. */
    fun blurState(): Int {
        if (Build.VERSION.SDK_INT < 31) return 1
        return try {
            if (getSystemService(WindowManager::class.java)?.isCrossWindowBlurEnabled == true) 0 else 2
        } catch (e: Throwable) {
            2
        }
    }

    /** Turns the system blur behind the keyboard window on or off. */
    fun applyBlur(on: Boolean) {
        try {
            val w = window?.window ?: return
            if (on) w.setBackgroundDrawable(ColorDrawable(Color.TRANSPARENT))
            if (Build.VERSION.SDK_INT >= 31) w.setBackgroundBlurRadius(if (on) 80 else 0)
        } catch (e: Throwable) {
            android.util.Log.w("MnxIme", "blur failed", e)
        }
    }

    /** android.R.id.copy / paste / cut / selectAll on the field. */
    fun menu(id: Int) {
        main.post { currentInputConnection?.performContextMenuAction(id) }
    }

    /** Straight-alpha RGBA of [text] (an emoji) in a px x px square, drawn by the system font. */
    fun emoji(text: String, px: Int): ByteArray {
        val bmp = Bitmap.createBitmap(px, px, Bitmap.Config.ARGB_8888)
        val paint = Paint(Paint.ANTI_ALIAS_FLAG)
        paint.textSize = px * 0.80f
        paint.textAlign = Paint.Align.CENTER
        val m = paint.fontMetrics
        Canvas(bmp).drawText(text, px / 2f, px / 2f - (m.ascent + m.descent) / 2f, paint)
        val ints = IntArray(px * px)
        bmp.getPixels(ints, 0, px, 0, 0, px, px)
        bmp.recycle()
        val out = ByteArray(px * px * 4)
        for (i in ints.indices) {
            val c = ints[i]
            out[i * 4] = (c shr 16).toByte()
            out[i * 4 + 1] = (c shr 8).toByte()
            out[i * 4 + 2] = c.toByte()
            out[i * 4 + 3] = (c ushr 24).toByte()
        }
        return out
    }

    fun haptic(constant: Int) {
        main.post { window?.window?.decorView?.performHapticFeedback(constant) }
    }
}
