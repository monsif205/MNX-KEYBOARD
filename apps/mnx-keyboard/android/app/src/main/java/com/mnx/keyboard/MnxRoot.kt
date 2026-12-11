// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
package com.mnx.keyboard

import android.content.Context
import android.widget.FrameLayout

/**
 * Holder of the keyboard surface. It sizes itself on every measure pass from the
 * screen as it is now, so a rotation can never leave the old height behind:
 * 0.778 of the width in portrait (360 x 280), half of the height in landscape.
 */
class MnxRoot(context: Context) : FrameLayout(context) {
    override fun onMeasure(widthSpec: Int, heightSpec: Int) {
        val dm = resources.displayMetrics
        val w = MeasureSpec.getSize(widthSpec).takeIf { it > 0 } ?: dm.widthPixels
        val land = dm.widthPixels > dm.heightPixels
        val h = if (land) (dm.heightPixels * 0.52f).toInt() else (w * 0.778f).toInt()
        super.onMeasure(MeasureSpec.makeMeasureSpec(w, MeasureSpec.EXACTLY), MeasureSpec.makeMeasureSpec(h, MeasureSpec.EXACTLY))
    }
}
