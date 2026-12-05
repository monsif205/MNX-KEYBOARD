package com.mnx.keyboard

import android.content.res.Configuration
import android.inputmethodservice.InputMethodService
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

    override fun onCreateInputView(): View = nativeView()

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

    /** android.R.id.copy / paste / cut / selectAll on the field. */
    fun menu(id: Int) {
        main.post { currentInputConnection?.performContextMenuAction(id) }
    }

    fun haptic(constant: Int) {
        main.post { window?.window?.decorView?.performHapticFeedback(constant) }
    }
}
