// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
package com.mnx.keyboard

import android.app.Activity
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Intent
import android.content.res.Configuration
import android.os.Bundle
import android.view.MotionEvent
import android.view.Surface
import android.view.SurfaceHolder
import android.graphics.Typeface
import android.view.View
import android.widget.Button
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import android.widget.Toast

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

    // false while the crash report is on screen or when the Rust side failed to start
    private var started = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (Report.pending(this)) {
            showReport()
            return
        }
        try {
            System.loadLibrary("mnx_keyboard")
            nativeCreate()
            setContentView(nativeView())
            started = true
        } catch (t: Throwable) {
            Report.record(filesDir, t, "MnxApp.onCreate")
            showReport()
        }
    }

    /** Plain Android screen with the crash report, shown when the normal screen cannot be trusted. */
    private fun showReport() {
        val report = Report.build(this)
        val text = TextView(this).apply {
            this.text = report
            textSize = 11f
            typeface = Typeface.MONOSPACE
            setTextIsSelectable(true)
            setPadding(24, 16, 24, 16)
        }
        val copy = Button(this).apply {
            this.text = "Copy report"
            setOnClickListener {
                getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("MNX report", report))
                Toast.makeText(this@MnxApp, "Copied", Toast.LENGTH_SHORT).show()
            }
        }
        val go = Button(this).apply {
            this.text = "Open the app"
            setOnClickListener {
                Report.acknowledge(this@MnxApp)
                recreate()
            }
        }
        val buttons = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            addView(copy, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f))
            addView(go, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f))
        }
        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            fitsSystemWindows = true
            addView(buttons)
            addView(ScrollView(this@MnxApp).apply { addView(text) }, LinearLayout.LayoutParams(-1, 0, 1f))
        }
        setContentView(root)
    }

    override fun onResume() {
        super.onResume()
        if (started) nativeVisible(true)
    }

    override fun onPause() {
        if (started) nativeVisible(false)
        super.onPause()
    }

    // the installer answers here (singleTop), asking for the user's confirmation
    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        if (started) nativeIntent(intent)
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        if (started) nativeConfig()
    }

    @Deprecated("Back is forwarded to Rust")
    override fun onBackPressed() {
        if (!started || !nativeBack()) super.onBackPressed()
    }

    override fun onDestroy() {
        if (started) nativeDestroy()
        super.onDestroy()
    }

    /** Called by Rust: dark bar icons on a light screen, white ones on a dark screen. */
    fun bars(light: Boolean) {
        runOnUiThread { window.insetsController?.setSystemBarsAppearance(if (light) 24 else 0, 24) }
    }

    /** Called by Rust: puts text on the clipboard. */
    fun copyText(text: String) {
        runOnUiThread {
            val cm = getSystemService(CLIPBOARD_SERVICE) as ClipboardManager
            cm.setPrimaryClip(ClipData.newPlainText("MNX log", text))
        }
    }

    /** Called by Rust: opens a web address in the browser. */
    fun openUrl(url: String) {
        runOnUiThread {
            try {
                startActivity(Intent(Intent.ACTION_VIEW, android.net.Uri.parse(url)))
            } catch (e: Throwable) {
                Toast.makeText(this, "No browser found", Toast.LENGTH_SHORT).show()
            }
        }
    }

    /** Called by Rust: asks for a name (or lets it be changed); saved to name.txt, empty text clears it. */
    fun askName() {
        runOnUiThread {
            try {
                val box = android.widget.EditText(this)
                box.setSingleLine(true)
                box.hint = "Your name"
                box.setText(java.io.File(filesDir, "name.txt").takeIf { it.exists() }?.readText()?.trim() ?: "")
                android.app.AlertDialog.Builder(this)
                    .setTitle("What should I call you?")
                    .setMessage("Used for a short welcome in the app. You can turn it off or change it in Look.")
                    .setView(box)
                    .setPositiveButton("Save") { _, _ -> java.io.File(filesDir, "name.txt").writeText(box.text.toString().trim().take(24)) }
                    .setNegativeButton("Skip", null)
                    .show()
            } catch (e: Throwable) {
                Toast.makeText(this, "Could not ask for a name", Toast.LENGTH_SHORT).show()
            }
        }
    }

    /** Called by Rust: lets the person choose a picture for the keyboard background. */
    fun pickWallpaper() {
        runOnUiThread {
            try {
                val i = Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*").putExtra(Intent.EXTRA_MIME_TYPES, arrayOf("image/*", "video/*"))
                startActivityForResult(i, 77)
            } catch (e: Throwable) {
                Toast.makeText(this, "No picture picker found", Toast.LENGTH_SHORT).show()
            }
        }
    }

    /** Crops the picture to the keyboard shape, scales it to 512 x 398 and saves raw RGBA for Rust. */
    override fun onActivityResult(code: Int, result: Int, data: Intent?) {
        super.onActivityResult(code, result, data)
        val uri = data?.data
        if (code != 77 || result != RESULT_OK || uri == null) return
        Thread {
            try {
                val type = contentResolver.getType(uri) ?: ""
                if (type.startsWith("video/")) {
                    saveVideo(uri)
                    return@Thread
                }
                val w = 512
                val h = 398
                val opts = android.graphics.BitmapFactory.Options().apply { inJustDecodeBounds = true }
                contentResolver.openInputStream(uri)?.use { android.graphics.BitmapFactory.decodeStream(it, null, opts) }
                var sample = 1
                while (opts.outWidth / (sample * 2) >= w * 2 && opts.outHeight / (sample * 2) >= h * 2) sample *= 2
                val real = android.graphics.BitmapFactory.Options().apply { inSampleSize = sample }
                val src = contentResolver.openInputStream(uri)?.use { android.graphics.BitmapFactory.decodeStream(it, null, real) } ?: throw IllegalStateException("decode")
                val want = w.toFloat() / h
                val have = src.width.toFloat() / src.height
                val cw = if (have > want) (src.height * want).toInt() else src.width
                val ch = if (have > want) src.height else (src.width / want).toInt()
                val crop = android.graphics.Bitmap.createBitmap(src, (src.width - cw) / 2, (src.height - ch) / 2, cw, ch)
                val bmp = android.graphics.Bitmap.createScaledBitmap(crop, w, h, true)
                val px = IntArray(w * h)
                bmp.getPixels(px, 0, w, 0, 0, w, h)
                val out = ByteArray(w * h * 4)
                for (i in px.indices) {
                    val c = px[i]
                    out[i * 4] = (c shr 16).toByte()
                    out[i * 4 + 1] = (c shr 8).toByte()
                    out[i * 4 + 2] = c.toByte()
                    out[i * 4 + 3] = -1
                }
                val tmp = java.io.File(filesDir, "wallpaper.tmp")
                tmp.writeBytes(out)
                tmp.renameTo(java.io.File(filesDir, "wallpaper.rgba"))
                runOnUiThread { Toast.makeText(this, "Keyboard photo saved", Toast.LENGTH_SHORT).show() }
            } catch (e: Throwable) {
                runOnUiThread { Toast.makeText(this, "Could not use that picture", Toast.LENGTH_SHORT).show() }
            }
        }.start()
    }

    /** A short video becomes a looping strip of small frames (about 3 seconds, 10 per second). */
    private fun saveVideo(uri: android.net.Uri) {
        val w = 256
        val h = 200
        val count = 45
        val fps = 15
        val r = android.media.MediaMetadataRetriever()
        try {
            r.setDataSource(this, uri)
            val ms = r.extractMetadata(android.media.MediaMetadataRetriever.METADATA_KEY_DURATION)?.toLongOrNull() ?: 0L
            val span = minOf(ms * 1000, 3_000_000L)
            val tmp = java.io.File(filesDir, "wallpaper.tmp")
            java.io.DataOutputStream(java.io.BufferedOutputStream(tmp.outputStream())).use { out ->
                out.write("MNXV".toByteArray())
                for (v in intArrayOf(w, h, count, fps)) {
                    out.write(v and 0xff)
                    out.write((v shr 8) and 0xff)
                }
                val px = IntArray(w * h)
                val bytes = ByteArray(w * h * 4)
                for (n in 0 until count) {
                    val at = if (span > 0) span * n / count else 0L
                    val src = r.getFrameAtTime(at, android.media.MediaMetadataRetriever.OPTION_CLOSEST) ?: throw IllegalStateException("frame")
                    val want = w.toFloat() / h
                    val have = src.width.toFloat() / src.height
                    val cw = if (have > want) (src.height * want).toInt() else src.width
                    val ch = if (have > want) src.height else (src.width / want).toInt()
                    val crop = android.graphics.Bitmap.createBitmap(src, (src.width - cw) / 2, (src.height - ch) / 2, cw, ch)
                    val bmp = android.graphics.Bitmap.createScaledBitmap(crop, w, h, true)
                    bmp.getPixels(px, 0, w, 0, 0, w, h)
                    for (i in px.indices) {
                        val c = px[i]
                        bytes[i * 4] = (c shr 16).toByte()
                        bytes[i * 4 + 1] = (c shr 8).toByte()
                        bytes[i * 4 + 2] = c.toByte()
                        bytes[i * 4 + 3] = -1
                    }
                    out.write(bytes)
                }
            }
            tmp.renameTo(java.io.File(filesDir, "wallpaper.rgba"))
            runOnUiThread { Toast.makeText(this, "Keyboard video saved", Toast.LENGTH_SHORT).show() }
        } catch (e: Throwable) {
            runOnUiThread { Toast.makeText(this, "Could not use that video", Toast.LENGTH_SHORT).show() }
        } finally {
            r.release()
        }
    }

    override fun surfaceCreated(holder: SurfaceHolder) {}

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) = nativeSurface(holder.surface)

    override fun surfaceDestroyed(holder: SurfaceHolder) = nativeSurface(null)

    override fun onTouch(v: View, event: MotionEvent): Boolean {
        nativeTouch(event)
        return true
    }
}
