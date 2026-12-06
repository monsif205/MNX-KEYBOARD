// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
package com.mnx.keyboard

import android.app.ActivityManager
import android.content.Context
import android.util.Log
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * Last-resort diagnostics. It works even when the Rust library fails to load or
 * the process dies at start-up: it collects the Java crash, the system's record of
 * how the previous process ended (native crashes included) and the tail of the
 * Rust log, so the app can show them on the next launch.
 */
object Report {
    private const val JAVA_CRASH = "java-crash.txt"
    private const val ACK = "ack.txt"

    // ApplicationExitInfo: SIGNALED 2, CRASH 4, CRASH_NATIVE 5, ANR 6, INITIALIZATION_FAILURE 7
    private val bad = setOf(2, 4, 5, 6, 7)

    fun record(dir: File, t: Throwable, where: String) {
        runCatching { File(dir, JAVA_CRASH).writeText("$where\n${Log.getStackTraceString(t)}") }
    }

    private fun exits(ctx: Context) =
        runCatching { ctx.getSystemService(ActivityManager::class.java).getHistoricalProcessExitReasons(null, 0, 6) }
            .getOrDefault(emptyList())

    private fun acked(ctx: Context): Long =
        runCatching { File(ctx.filesDir, ACK).readText().trim().toLong() }.getOrDefault(0L)

    /** True when the previous run ended badly and the user has not seen it yet. */
    fun pending(ctx: Context): Boolean =
        File(ctx.filesDir, JAVA_CRASH).exists() || exits(ctx).any { it.reason in bad && it.timestamp > acked(ctx) }

    fun acknowledge(ctx: Context) {
        runCatching { File(ctx.filesDir, JAVA_CRASH).delete() }
        val newest = exits(ctx).maxOfOrNull { it.timestamp } ?: System.currentTimeMillis()
        runCatching { File(ctx.filesDir, ACK).writeText(newest.toString()) }
    }

    private fun tail(f: File, max: Int): String =
        runCatching { f.readText().let { if (it.length > max) it.takeLast(max) else it } }.getOrDefault("")

    /** Readable runs of text inside a binary native-crash trace: library and function names. */
    private fun strings(bytes: ByteArray, limit: Int): String {
        val out = StringBuilder()
        val run = StringBuilder()
        for (b in bytes) {
            val c = b.toInt() and 0xff
            if (c in 32..126) run.append(c.toChar()) else {
                if (run.length >= 6) out.append(run).append('\n')
                run.clear()
            }
            if (out.length > limit) break
        }
        return out.toString().take(limit)
    }

    fun build(ctx: Context): String {
        val sb = StringBuilder()
        val fmt = SimpleDateFormat("yyyy-MM-dd HH:mm:ss", Locale.US)
        sb.append("MNX Keyboard report\n")
        sb.append("Android ${android.os.Build.VERSION.RELEASE} (API ${android.os.Build.VERSION.SDK_INT}), ${android.os.Build.MANUFACTURER} ${android.os.Build.MODEL}\n\n")
        val java = tail(File(ctx.filesDir, JAVA_CRASH), 4000)
        if (java.isNotEmpty()) sb.append("== JAVA CRASH ==\n").append(java).append("\n\n")
        sb.append("== HOW THE LAST RUNS ENDED ==\n")
        for (e in exits(ctx).take(4)) {
            sb.append("${fmt.format(Date(e.timestamp))} reason=${e.reason} status=${e.status} ${e.description ?: ""}\n")
            if (e.reason == 5 || e.reason == 6) {
                val t = runCatching { e.traceInputStream?.use { it.readBytes() } }.getOrNull()
                if (t != null) sb.append(strings(t, 2500)).append('\n')
            }
        }
        val rust = tail(File(ctx.filesDir, "crash.txt"), 3000)
        if (rust.isNotEmpty()) sb.append("\n== RUST PANIC ==\n").append(rust).append('\n')
        val log = tail(File(ctx.filesDir, "mnx.log"), 6000)
        sb.append("\n== LOG (last lines) ==\n").append(if (log.isEmpty()) "(empty)" else log)
        return sb.toString()
    }
}
