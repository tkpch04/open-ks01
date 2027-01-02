// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
package org.openks01.companion

import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.DashPathEffect
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.graphics.Typeface
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.LinearLayout
import android.widget.TextView
import kotlin.math.sin

data class OledLiveState(
    val sampleRateHz: Long,
    val isDsd: Boolean,
    val volPct: Int,
    val isMuted: Boolean,
    val presetName: String,
    val filterShort: String,
    val tempC: Int,
    val bands: Array<PeqBand>,
    val preampDb: Float,
    val peqEnabled: Boolean,
    val bitDepth: Int = 32
)

/**
 * Monochrome 128x32 hardware OLED preview tile.
 * Uses live device state (rate, volume, preset, temp, PEQ curve).
 * For VU / 16-Band / Scope (no live audio stream over HID), renders a clearly static reference illustration.
 */
class OledPreviewTile(
    context: Context,
    modeIndex: Int,
    title: String
) : LinearLayout(context) {
    private val canvasView: PreviewCanvas
    private val titleTv: TextView

    init {
        orientation = VERTICAL
        gravity = Gravity.CENTER_HORIZONTAL
        minimumHeight = context.dp(68)
        setPadding(context.dp(6), context.dp(6), context.dp(6), context.dp(6))

        canvasView = PreviewCanvas(context, modeIndex)
        addView(canvasView, LayoutParams(MATCH_PARENT, context.dp(36)).apply { bottomMargin = context.dp(5) })

        titleTv = TextView(context).apply {
            text = title
            textSize = 11f
            applyTabular()
            gravity = Gravity.CENTER
            maxLines = 1
        }
        addView(titleTv, LayoutParams(MATCH_PARENT, WRAP_CONTENT))
        updateStyle(false)
    }

    fun bind(state: OledLiveState, selected: Boolean) {
        canvasView.live = state
        canvasView.invalidate()
        updateStyle(selected)
    }

    private fun updateStyle(selected: Boolean) {
        background = context.flatBox(
            fill = if (selected) Palette.SURFACE else Palette.BG,
            stroke = if (selected) Palette.ACCENT else Palette.HAIRLINE,
            radiusDp = 4
        )
        titleTv.setTextColor(if (selected) Palette.ACCENT else Palette.SECONDARY)
        titleTv.applyTabular(bold = selected)
    }

    private class PreviewCanvas(context: Context, private val mode: Int) : View(context) {
        var live: OledLiveState? = null
        private val bgPaint = Paint().apply { color = Palette.BG }
        private val fgPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Palette.TEXT }
        private val dimPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.parseColor("#6E6E6E") }
        private val strokePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = Palette.TEXT
            style = Paint.Style.STROKE
            strokeWidth = 2.2f
        }
        private val dashPaint = Paint().apply {
            color = Color.parseColor("#555555")
            style = Paint.Style.STROKE
            strokeWidth = 1.5f
            pathEffect = DashPathEffect(floatArrayOf(4f, 4f), 0f)
        }
        private val curvePath = Path()
        private val rect = RectF()

        private fun rateShort(s: OledLiveState): String {
            if (s.isDsd) {
                val m = when {
                    s.sampleRateHz >= 705600L -> 256
                    s.sampleRateHz >= 352800L -> 128
                    else -> 64
                }
                return "DSD$m"
            }
            val khz = s.sampleRateHz / 1000L
            val t = (s.sampleRateHz % 1000L) / 100L
            return if (t > 0L) "${khz}.${t}K" else "${khz}K"
        }

        override fun onDraw(canvas: Canvas) {
            val w = width.toFloat()
            val h = height.toFloat()
            canvas.drawRect(0f, 0f, w, h, bgPaint)
            val s = live ?: return
            val rate = rateShort(s)
            val modeTag = if (s.isDsd) "DSD" else "PCM"
            val bitTag = if (s.isDsd) "1B" else when (s.bitDepth) {
                16 -> "16B"
                24 -> "24B"
                else -> "32B"
            }
            val volStr = if (s.isMuted) "MUTE" else "${s.volPct}%"
            val tempStr = if (s.tempC > 0) "${s.tempC}\u00B0C" else bitTag

            fgPaint.typeface = Typeface.MONOSPACE
            dimPaint.typeface = Typeface.MONOSPACE

            when (mode) {
                0 -> {
                    fgPaint.textSize = h * 0.42f
                    fgPaint.textAlign = Paint.Align.LEFT
                    canvas.drawText(rate, w * 0.03f, h * 0.44f, fgPaint)
                    fgPaint.textAlign = Paint.Align.RIGHT
                    canvas.drawText(volStr, w * 0.97f, h * 0.44f, fgPaint)
                    dimPaint.style = Paint.Style.FILL
                    canvas.drawRect(w * 0.03f, h * 0.54f, w * 0.56f, h * 0.60f, dimPaint)
                    canvas.drawRect(w * 0.03f, h * 0.64f, w * 0.48f, h * 0.70f, dimPaint)
                    fgPaint.textSize = h * 0.24f
                    fgPaint.textAlign = Paint.Align.LEFT
                    canvas.drawText("${s.presetName.take(8).uppercase()} ${s.filterShort}", w * 0.03f, h * 0.94f, fgPaint)
                    fgPaint.textAlign = Paint.Align.RIGHT
                    canvas.drawText(tempStr, w * 0.97f, h * 0.94f, fgPaint)
                }
                1 -> {
                    fgPaint.textSize = h * 0.25f
                    fgPaint.textAlign = Paint.Align.LEFT
                    canvas.drawText("$modeTag $rate $bitTag", w * 0.03f, h * 0.24f, fgPaint)
                    fgPaint.textAlign = Paint.Align.RIGHT
                    canvas.drawText(volStr, w * 0.97f, h * 0.24f, fgPaint)
                    dimPaint.textSize = h * 0.22f
                    dimPaint.textAlign = Paint.Align.LEFT
                    canvas.drawText("L", w * 0.03f, h * 0.52f, dimPaint)
                    canvas.drawText("R", w * 0.03f, h * 0.76f, dimPaint)
                    val segs = 14
                    val sx = w * 0.14f
                    val sw = (w * 0.82f) / segs
                    for (i in 0 until segs) {
                        val x0 = sx + i * sw
                        canvas.drawRect(x0, h * 0.36f, x0 + sw * 0.7f, h * 0.52f, if (i < 9) fgPaint else dimPaint)
                        canvas.drawRect(x0, h * 0.60f, x0 + sw * 0.7f, h * 0.76f, if (i < 8) fgPaint else dimPaint)
                    }
                    dimPaint.textSize = h * 0.18f
                    canvas.drawText("-36   -18   -6   0DB", w * 0.14f, h * 0.96f, dimPaint)
                }
                2 -> {
                    fgPaint.textSize = h * 0.25f
                    fgPaint.textAlign = Paint.Align.LEFT
                    canvas.drawText("$modeTag $rate", w * 0.03f, h * 0.24f, fgPaint)
                    fgPaint.textAlign = Paint.Align.RIGHT
                    canvas.drawText(volStr, w * 0.97f, h * 0.24f, fgPaint)
                    val heights = floatArrayOf(0.55f, 0.72f, 0.82f, 0.68f, 0.62f, 0.50f, 0.58f, 0.64f, 0.48f, 0.42f, 0.52f, 0.38f, 0.32f, 0.28f, 0.22f, 0.16f)
                    val bw = (w * 0.94f) / 16f
                    val base = h * 0.95f
                    val maxH = h * 0.62f
                    for (i in 0 until 16) {
                        val x0 = w * 0.03f + i * bw
                        canvas.drawRect(x0, base - heights[i] * maxH, x0 + bw * 0.68f, base, fgPaint)
                    }
                }
                3 -> {
                    fgPaint.textSize = h * 0.24f
                    fgPaint.textAlign = Paint.Align.LEFT
                    canvas.drawText(s.presetName.take(10).uppercase(), w * 0.03f, h * 0.24f, fgPaint)
                    fgPaint.textAlign = Paint.Align.RIGHT
                    canvas.drawText(if (s.peqEnabled) "EQ ON" else "BYPASS", w * 0.97f, h * 0.24f, fgPaint)
                    val midY = h * 0.62f
                    canvas.drawLine(0f, midY, w, midY, dashPaint)
                    curvePath.reset()
                    for (i in 0..40) {
                        val norm = i / 40f
                        val f = PeqDefaults.normToFreq(norm).toDouble()
                        val db = PeqDefaults.totalResponseDb(s.bands, s.preampDb, s.peqEnabled, f).coerceIn(-12.0, 12.0)
                        val x = norm * w
                        val y = midY - (db.toFloat() / 12f) * (h * 0.34f)
                        if (i == 0) curvePath.moveTo(x, y) else curvePath.lineTo(x, y)
                    }
                    strokePaint.color = if (s.peqEnabled) Palette.TEXT else Color.parseColor("#6E6E6E")
                    canvas.drawPath(curvePath, strokePaint)
                }
                4 -> {
                    fgPaint.textSize = h * 0.24f
                    fgPaint.textAlign = Paint.Align.LEFT
                    canvas.drawText("$modeTag $rate", w * 0.03f, h * 0.24f, fgPaint)
                    fgPaint.textAlign = Paint.Align.RIGHT
                    canvas.drawText(volStr, w * 0.97f, h * 0.24f, fgPaint)
                    val midY = h * 0.63f
                    canvas.drawLine(0f, midY, w, midY, dashPaint)
                    curvePath.reset()
                    for (i in 0..48) {
                        val t = i / 48f
                        val x = t * w
                        val y = midY - sin(t * Math.PI * 4.0).toFloat() * (h * 0.26f)
                        if (i == 0) curvePath.moveTo(x, y) else curvePath.lineTo(x, y)
                    }
                    strokePaint.color = Palette.TEXT
                    canvas.drawPath(curvePath, strokePaint)
                }
                6 -> {
                    fgPaint.textSize = h * 0.34f
                    fgPaint.textAlign = Paint.Align.CENTER
                    canvas.drawText("CUSTOM ART", w * 0.5f, h * 0.52f, fgPaint)
                    dimPaint.textSize = h * 0.22f
                    dimPaint.textAlign = Paint.Align.CENTER
                    canvas.drawText("128x32  PIXEL ART (FW v57+)", w * 0.5f, h * 0.80f, dimPaint)
                }
                7 -> {
                    fgPaint.textSize = h * 0.22f
                    fgPaint.textAlign = Paint.Align.LEFT
                    canvas.drawText("$modeTag $rate $bitTag", w * 0.03f, h * 0.22f, fgPaint)
                    fgPaint.textAlign = Paint.Align.RIGHT
                    canvas.drawText(volStr, w * 0.97f, h * 0.22f, fgPaint)
                    val labels = arrayOf("IN", "EQ", "WD", "CF", "SC", "DA")
                    val onArr = booleanArrayOf(true, !s.isDsd && s.peqEnabled, !s.isDsd, false, !s.isDsd, true)
                    val bw = w * 0.135f
                    val gap = w * 0.025f
                    val xStart = w * 0.03f
                    val y0 = h * 0.34f
                    val y1 = h * 0.68f
                    val invPaint = Paint(fgPaint).apply { color = Color.parseColor("#050505"); textAlign = Paint.Align.CENTER; textSize = h * 0.20f }
                    val offPaint = Paint(dimPaint).apply { textAlign = Paint.Align.CENTER; textSize = h * 0.20f }
                    val boxStroke = Paint(strokePaint).apply { strokeWidth = 1.5f; color = dimPaint.color }
                    for (i in 0..5) {
                        val bx = xStart + i * (bw + gap)
                        if (onArr[i]) {
                            canvas.drawRect(bx, y0, bx + bw, y1, fgPaint)
                            canvas.drawText(labels[i], bx + bw / 2f, y0 + (y1 - y0) * 0.72f, invPaint)
                        } else {
                            canvas.drawRect(bx, y0, bx + bw, y1, boxStroke)
                            canvas.drawText(labels[i], bx + bw / 2f, y0 + (y1 - y0) * 0.72f, offPaint)
                        }
                    }
                    dimPaint.textSize = h * 0.19f
                    dimPaint.textAlign = Paint.Align.LEFT
                    canvas.drawText("${s.presetName.take(6).uppercase()} ${s.filterShort}", w * 0.03f, h * 0.94f, dimPaint)
                }
                8 -> {
                    fgPaint.textSize = h * 0.42f
                    fgPaint.textAlign = Paint.Align.LEFT
                    canvas.drawText("12:34", w * 0.03f, h * 0.44f, fgPaint)
                    fgPaint.textSize = h * 0.24f
                    fgPaint.textAlign = Paint.Align.RIGHT
                    canvas.drawText("$rate $bitTag", w * 0.97f, h * 0.26f, fgPaint)
                    canvas.drawText("$volStr $tempStr", w * 0.97f, h * 0.54f, fgPaint)
                    dimPaint.textSize = h * 0.22f
                    dimPaint.textAlign = Paint.Align.LEFT
                    canvas.drawText("CUSTOM WIDGETS  (FW v58+)", w * 0.03f, h * 0.92f, dimPaint)
                }
                else -> {
                    fgPaint.textSize = h * 0.50f
                    fgPaint.textAlign = Paint.Align.CENTER
                    canvas.drawText(rate, w * 0.5f, h * 0.58f, fgPaint)
                    dimPaint.textSize = h * 0.24f
                    dimPaint.textAlign = Paint.Align.CENTER
                    canvas.drawText("$modeTag $bitTag  $volStr", w * 0.5f, h * 0.90f, dimPaint)
                }
            }
            rect.set(0.5f, 0.5f, w - 0.5f, h - 0.5f)
        }
    }
}
