// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
package org.openks01.companion

import android.app.AlertDialog
import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.RectF
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.SeekBar
import android.widget.Switch
import android.widget.TextView
import android.widget.Toast
import java.util.Calendar
import kotlin.math.roundToInt

internal data class WidgetSlot(
    var type: Int,
    var x: Int,
    var y: Int,
    var flags: Int
)

internal object WidgetsData {
    val typeNames = arrayOf(
        "None", "Clock", "Rate", "Bit Depth", "Volume", "Temp",
        "Preset", "Filter", "Vol Curve", "Mini VU", "Now Playing", "PEQ State", "Mode", "Signal Path"
    )

    var items: MutableList<WidgetSlot> = presetClockRate().toMutableList()
    var activeIdx: Int = 0
    var snapPx: Int = 2

    fun presetClockRate(): List<WidgetSlot> = listOf(
        WidgetSlot(1, 2, 2, 1),
        WidgetSlot(2, 76, 0, 0),
        WidgetSlot(3, 108, 0, 0),
        WidgetSlot(4, 76, 10, 0),
        WidgetSlot(5, 108, 10, 0),
        WidgetSlot(6, 2, 24, 0)
    )

    fun presetMiniStudio(): List<WidgetSlot> = listOf(
        WidgetSlot(2, 2, 0, 0),
        WidgetSlot(3, 34, 0, 0),
        WidgetSlot(1, 96, 0, 0),
        WidgetSlot(9, 2, 10, 0),
        WidgetSlot(4, 72, 10, 1),
        WidgetSlot(13, 2, 23, 0)
    )

    fun presetFullTelemetry(): List<WidgetSlot> = listOf(
        WidgetSlot(1, 2, 0, 2),
        WidgetSlot(5, 104, 0, 0),
        WidgetSlot(2, 2, 9, 0),
        WidgetSlot(3, 36, 9, 0),
        WidgetSlot(7, 64, 9, 0),
        WidgetSlot(11, 2, 18, 0),
        WidgetSlot(8, 52, 18, 0),
        WidgetSlot(4, 96, 18, 0)
    )

    fun widgetSizePx(wtype: Int, flags: Int): Pair<Int, Int> {
        val big = (flags and 1) != 0
        val sec = (flags and 2) != 0
        val chars = when (wtype) {
            1 -> if (sec) 8 else 5
            2 -> 6
            3 -> 3
            4 -> 4
            5 -> 3
            6 -> 8
            7 -> 4
            8 -> 3
            9 -> return 48 to 8
            10 -> return 60 to 8
            11 -> 6
            12 -> 3
            13 -> return 71 to 8
            else -> 1
        }
        val cw = if (big) 12 else 6
        val ch = if (big) 14 else 7
        return (chars * cw).coerceAtMost(128) to ch
    }

    fun clampWidget(w: WidgetSlot) {
        val (ww, wh) = widgetSizePx(w.type, w.flags)
        w.x = w.x.coerceIn(0, (128 - ww).coerceAtLeast(0))
        w.y = w.y.coerceIn(0, (32 - wh).coerceAtLeast(0))
    }

    private val DIGITS = arrayOf(
        intArrayOf(0x3E, 0x51, 0x49, 0x45, 0x3E), intArrayOf(0x00, 0x42, 0x7F, 0x40, 0x00),
        intArrayOf(0x42, 0x61, 0x51, 0x49, 0x46), intArrayOf(0x21, 0x41, 0x45, 0x4B, 0x31),
        intArrayOf(0x18, 0x14, 0x12, 0x7F, 0x10), intArrayOf(0x27, 0x45, 0x45, 0x45, 0x39),
        intArrayOf(0x3C, 0x4A, 0x49, 0x49, 0x30), intArrayOf(0x01, 0x71, 0x09, 0x05, 0x03),
        intArrayOf(0x36, 0x49, 0x49, 0x49, 0x36), intArrayOf(0x06, 0x49, 0x49, 0x29, 0x1E)
    )
    private val ALPHA = arrayOf(
        intArrayOf(0x7E, 0x11, 0x11, 0x11, 0x7E), intArrayOf(0x7F, 0x49, 0x49, 0x49, 0x36),
        intArrayOf(0x3E, 0x41, 0x41, 0x41, 0x22), intArrayOf(0x7F, 0x41, 0x41, 0x22, 0x1C),
        intArrayOf(0x7F, 0x49, 0x49, 0x49, 0x41), intArrayOf(0x7F, 0x09, 0x09, 0x09, 0x01),
        intArrayOf(0x3E, 0x41, 0x49, 0x49, 0x7A), intArrayOf(0x7F, 0x08, 0x08, 0x08, 0x7F),
        intArrayOf(0x00, 0x41, 0x7F, 0x41, 0x00), intArrayOf(0x20, 0x40, 0x41, 0x3F, 0x01),
        intArrayOf(0x7F, 0x08, 0x14, 0x22, 0x41), intArrayOf(0x7F, 0x40, 0x40, 0x40, 0x40),
        intArrayOf(0x7F, 0x02, 0x0C, 0x02, 0x7F), intArrayOf(0x7F, 0x04, 0x08, 0x10, 0x7F),
        intArrayOf(0x3E, 0x41, 0x41, 0x41, 0x3E), intArrayOf(0x7F, 0x09, 0x09, 0x09, 0x06),
        intArrayOf(0x3E, 0x41, 0x51, 0x21, 0x5E), intArrayOf(0x7F, 0x09, 0x19, 0x29, 0x46),
        intArrayOf(0x46, 0x49, 0x49, 0x49, 0x31), intArrayOf(0x01, 0x01, 0x7F, 0x01, 0x01),
        intArrayOf(0x3F, 0x40, 0x40, 0x40, 0x3F), intArrayOf(0x1F, 0x20, 0x40, 0x20, 0x1F),
        intArrayOf(0x3F, 0x40, 0x38, 0x40, 0x3F), intArrayOf(0x63, 0x14, 0x08, 0x14, 0x63),
        intArrayOf(0x07, 0x08, 0x70, 0x08, 0x07), intArrayOf(0x61, 0x51, 0x49, 0x45, 0x43)
    )
    private val EMPTY_GLYPH = intArrayOf(0, 0, 0, 0, 0)

    fun glyph5x7(raw: Char): IntArray {
        val c = raw.uppercaseChar()
        return when (c) {
            in '0'..'9' -> DIGITS[c - '0']
            in 'A'..'Z' -> ALPHA[c - 'A']
            '.' -> intArrayOf(0x00, 0x60, 0x60, 0x00, 0x00)
            '-' -> intArrayOf(0x00, 0x08, 0x08, 0x08, 0x00)
            '%' -> intArrayOf(0x23, 0x13, 0x08, 0x64, 0x62)
            ':' -> intArrayOf(0x00, 0x00, 0x36, 0x00, 0x00)
            '/' -> intArrayOf(0x20, 0x10, 0x08, 0x04, 0x02)
            '(' -> intArrayOf(0x00, 0x1C, 0x22, 0x41, 0x00)
            ')' -> intArrayOf(0x00, 0x41, 0x22, 0x1C, 0x00)
            '&' -> intArrayOf(0x36, 0x49, 0x55, 0x22, 0x50)
            '\'' -> intArrayOf(0x00, 0x00, 0x03, 0x00, 0x00)
            ',' -> intArrayOf(0x00, 0x50, 0x30, 0x00, 0x00)
            '!' -> intArrayOf(0x00, 0x00, 0x5F, 0x00, 0x00)
            '?' -> intArrayOf(0x02, 0x01, 0x51, 0x09, 0x06)
            '+' -> intArrayOf(0x08, 0x08, 0x3E, 0x08, 0x08)
            '<' -> intArrayOf(0x08, 0x14, 0x22, 0x41, 0x00)
            '>' -> intArrayOf(0x00, 0x41, 0x22, 0x14, 0x08)
            else -> EMPTY_GLYPH
        }
    }
}

private class WidgetPreviewView(
    ctx: Context,
    private val host: MainActivity,
    private val onSelectOrMove: (changedSelection: Boolean) -> Unit,
    private val onOverlapChanged: (Boolean) -> Unit
) : View(ctx) {
    private val fillP = Paint()
    private val strokeP = Paint().apply { style = Paint.Style.STROKE }
    private val boxes = ArrayList<RectF>()
    private var dragging = false
    private var grabOffX = 0f
    private var grabOffY = 0f
    private val tmpRect = RectF()
    private val tickRunnable = object : Runnable {
        override fun run() {
            invalidate()
            postDelayed(this, 500)
        }
    }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        postDelayed(tickRunnable, 500)
    }

    override fun onDetachedFromWindow() {
        removeCallbacks(tickRunnable)
        super.onDetachedFromWindow()
    }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        val w = MeasureSpec.getSize(widthMeasureSpec)
        val h = (w / 4f).roundToInt().coerceAtLeast(120)
        setMeasuredDimension(w, h)
    }

    private fun drawBitmapText(c: Canvas, sx: Float, sy: Float, ox: Float, oy: Float, txt: String, big: Boolean, color: Int) {
        fillP.color = color
        val mult = if (big) 2f else 1f
        val step = if (big) 12f else 6f
        var cur = ox
        for (ch in txt) {
            if (cur + 5f * mult > 128f) break
            val g = WidgetsData.glyph5x7(ch)
            for (gc in 0..4) {
                val bits = g[gc]
                for (gr in 0..6) {
                    if ((bits and (1 shl gr)) != 0) {
                        val px = cur + gc * mult
                        val py = oy + gr * mult
                        c.drawRect(px * sx, py * sy, (px + mult) * sx, (py + mult) * sy, fillP)
                    }
                }
            }
            cur += step
        }
    }

    override fun onDraw(c: Canvas) {
        super.onDraw(c)
        val wf = width.toFloat()
        val hf = height.toFloat()
        if (wf <= 0f || hf <= 0f) return
        val sx = wf / 128f
        val sy = hf / 32f

        // OLED deep black background
        fillP.color = Color.rgb(0x05, 0x05, 0x05)
        c.drawRect(0f, 0f, wf, hf, fillP)

        // Subtle pixel grid
        strokeP.color = Color.rgb(0x18, 0x1B, 0x22)
        strokeP.strokeWidth = 1f
        val stepG = WidgetsData.snapPx.coerceAtLeast(4)
        var gx = stepG
        while (gx < 128) {
            c.drawLine(gx * sx, 0f, gx * sx, hf, strokeP)
            gx += stepG
        }
        var gy = stepG
        while (gy < 32) {
            c.drawLine(0f, gy * sy, wf, gy * sy, strokeP)
            gy += stepG
        }

        val cal = Calendar.getInstance()
        val ch = cal.get(Calendar.HOUR_OF_DAY)
        val cm = cal.get(Calendar.MINUTE)
        val cs = cal.get(Calendar.SECOND)
        val hm = String.format("%02d:%02d", ch, cm)
        val hms = String.format("%02d:%02d:%02d", ch, cm, cs)
        val slot = host.slots.getOrNull(host.activeSlot)
        val presetName = (slot?.name ?: "FLAT").uppercase().take(10).ifEmpty { "FLAT" }
        val volPct = host.startupVol.coerceIn(0, 100)
        val rateStr = if (host.liveIsDsd) {
            val m = when {
                host.liveSampleRateHz >= 705600L -> 256
                host.liveSampleRateHz >= 352800L -> 128
                else -> 64
            }
            "DSD$m"
        } else {
            val khz = host.liveSampleRateHz / 1000L
            val t = (host.liveSampleRateHz % 1000L) / 100L
            if (t > 0L) "${khz}.${t}K" else "${khz}K"
        }
        val bitStr = if (host.liveIsDsd) "1B" else "${host.liveBitDepth}B"
        val modeStr = if (host.liveIsDsd) "DSD" else "PCM"
        val tempStr = if (host.liveTempC > 0) "${host.liveTempC}C" else "--C"
        val filtNames = arrayOf("APOD", "FLIN", "SLIN", "FMIN", "SMIN", "HYBR", "BRIK")
        val fltStr = filtNames.getOrElse(host.dacFilter) { "FLIN" }
        val curveStr = if ((host.volMode and 0x80) != 0) "LOG" else "STD"

        boxes.clear()
        val items = WidgetsData.items
        items.forEachIndexed { idx, w ->
            val sel = idx == WidgetsData.activeIdx
            val col = if (sel) Palette.ACCENT else Color.rgb(0xED, 0xED, 0xED)
            val big = (w.flags and 1) != 0
            val wx = w.x.coerceIn(0, 127).toFloat()
            val wy = when (w.type) {
                9, 10, 13 -> w.y.coerceIn(0, 31).toFloat()
                else -> if (big) w.y.coerceIn(0, 18).toFloat() else w.y.coerceIn(0, 25).toFloat()
            }
            val box = when (w.type) {
                9 -> {
                    fillP.color = col
                    c.drawRect(wx * sx, (wy + 1f) * sy, (wx + 36f) * sx, (wy + 3f) * sy, fillP)
                    c.drawRect(wx * sx, (wy + 5f) * sy, (wx + 28f) * sx, (wy + 7f) * sy, fillP)
                    RectF(wx, wy, wx + 46f, wy + 8f)
                }
                10 -> {
                    val pgy = ((wy.toInt() / 8).coerceIn(0, 3) * 8).toFloat()
                    drawBitmapText(c, sx, sy, wx, pgy, "NOW PLAYING", false, col)
                    RectF(wx, pgy, (wx + 66f).coerceAtMost(128f), pgy + 7f)
                }
                13 -> {
                    val labs = arrayOf("I", "E", "W", "C", "S", "D")
                    val on6 = booleanArrayOf(host.liveStreaming == true, !host.liveIsDsd && host.peqEnabled, !host.liveIsDsd && host.stereoWidthPct != 100, false, !host.liveIsDsd && (slot?.softClip == true), true)
                    for (k in 0..5) {
                        val bx = wx + k * 12f
                        if (bx + 10f > 128f) break
                        if (on6[k]) {
                            fillP.color = col
                            c.drawRect(bx * sx, wy * sy, (bx + 9f) * sx, (wy + 8f) * sy, fillP)
                        } else {
                            strokeP.color = col
                            strokeP.strokeWidth = 2f
                            c.drawRect(bx * sx, wy * sy, (bx + 9f) * sx, (wy + 8f) * sy, strokeP)
                        }
                        drawBitmapText(c, sx, sy, bx + 2f, wy, labs[k], false, if (on6[k]) Color.rgb(5, 5, 5) else col)
                        if (k < 5 && bx + 11f < 128f) {
                            fillP.color = col
                            c.drawRect((bx + 10f) * sx, (wy + 3f) * sy, (bx + 11f) * sx, (wy + 4f) * sy, fillP)
                        }
                    }
                    RectF(wx, wy, (wx + 70f).coerceAtMost(128f), wy + 8f)
                }
                else -> {
                    val txt = when (w.type) {
                        1 -> if ((w.flags and 2) != 0) hms else hm
                        2 -> rateStr
                        3 -> bitStr
                        4 -> "$volPct%"
                        5 -> tempStr
                        6 -> presetName
                        7 -> fltStr
                        8 -> curveStr
                        11 -> if (host.peqEnabled) "EQ:ON" else "EQ:OFF"
                        12 -> modeStr
                        else -> "NONE"
                    }
                    drawBitmapText(c, sx, sy, wx, wy, txt, big, col)
                    val cw = if (big) 12f else 6f
                    val gap = if (big) 2f else 1f
                    val tw = (txt.length * cw - gap).coerceAtLeast(cw - gap).coerceAtMost(128f - wx)
                    val th = if (big) 14f else 7f
                    RectF(wx, wy, wx + tw, wy + th)
                }
            }
            boxes.add(box)
        }

        // Bounding boxes + red overlap indicator
        var anyOverlap = false
        for (i in boxes.indices) {
            val b = boxes[i]
            var ov = false
            for (j in boxes.indices) {
                if (i == j) continue
                if (items[i].type == 0 || items[j].type == 0) continue
                val o = boxes[j]
                if (b.left < o.right && b.right > o.left && b.top < o.bottom && b.bottom > o.top) {
                    ov = true
                    break
                }
            }
            if (ov) anyOverlap = true
            val sel = i == WidgetsData.activeIdx
            strokeP.color = when {
                ov -> Color.rgb(0xFF, 0x55, 0x55)
                sel -> Palette.ACCENT
                else -> Color.rgb(0x38, 0x3D, 0x48)
            }
            strokeP.strokeWidth = if (sel || ov) 3f else 1.5f
            tmpRect.set(b.left * sx, b.top * sy, b.right * sx, b.bottom * sy)
            c.drawRect(tmpRect, strokeP)
        }
        onOverlapChanged(anyOverlap)

        // Outer border
        strokeP.color = Palette.HAIRLINE
        strokeP.strokeWidth = 2f
        c.drawRect(1f, 1f, wf - 1f, hf - 1f, strokeP)
    }

    override fun onTouchEvent(ev: MotionEvent): Boolean {
        val sx = width.toFloat() / 128f
        val sy = height.toFloat() / 32f
        if (sx <= 0f || sy <= 0f || WidgetsData.items.isEmpty()) return false
        val ox = ev.x / sx
        val oy = ev.y / sy

        when (ev.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                parent?.requestDisallowInterceptTouchEvent(true)
                // Prefer direct hit inside bounding box, fallback to nearest center
                var hit = boxes.indexOfLast { it.contains(ox, oy) }
                if (hit < 0) {
                    var bestD = Float.MAX_VALUE
                    boxes.forEachIndexed { idx, b ->
                        val dx = ox - b.centerX()
                        val dy = oy - b.centerY()
                        val d = dx * dx + dy * dy
                        if (d < bestD) { bestD = d; hit = idx }
                    }
                }
                val selChanged = hit >= 0 && hit != WidgetsData.activeIdx
                if (hit >= 0) WidgetsData.activeIdx = hit
                val w = WidgetsData.items[WidgetsData.activeIdx]
                grabOffX = ox - w.x
                grabOffY = oy - w.y
                dragging = true
                invalidate()
                onSelectOrMove(selChanged)
                return true
            }
            MotionEvent.ACTION_MOVE -> {
                if (dragging) {
                    val w = WidgetsData.items[WidgetsData.activeIdx]
                    val snap = WidgetsData.snapPx.coerceAtLeast(1).toFloat()
                    val (ww, wh) = WidgetsData.widgetSizePx(w.type, w.flags)
                    val maxX = (128 - ww).coerceAtLeast(0).toFloat()
                    val maxY = (32 - wh).coerceAtLeast(0).toFloat()
                    val nx = (((ox - grabOffX) / snap).roundToInt() * snap).coerceIn(0f, maxX)
                    val ny = (((oy - grabOffY) / snap).roundToInt() * snap).coerceIn(0f, maxY)
                    if (nx.toInt() != w.x || ny.toInt() != w.y) {
                        w.x = nx.toInt()
                        w.y = ny.toInt()
                        invalidate()
                        onSelectOrMove(false)
                    }
                }
                return true
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                dragging = false
                parent?.requestDisallowInterceptTouchEvent(false)
                return true
            }
        }
        return super.onTouchEvent(ev)
    }
}

internal fun MainActivity.showWidgetsDialog() {
    val d = this
    val scroll = ScrollView(d)
    val wrap = LinearLayout(d).apply {
        orientation = LinearLayout.VERTICAL
        setBackgroundColor(Palette.SURFACE)
        setPadding(dp(14), dp(12), dp(14), dp(12))
    }

    fun chip(label: String, active: Boolean = false, onClick: () -> Unit): TextView = TextView(d).apply {
        text = label
        textSize = 11.5f
        gravity = Gravity.CENTER
        setPadding(dp(10), dp(7), dp(10), dp(7))
        setTextColor(if (active) Palette.BG else Palette.TEXT)
        background = roundedBox(if (active) Palette.ACCENT else Palette.SURFACE_ALT, Palette.HAIRLINE, radiusDp = 8)
        setOnClickListener { onClick() }
    }

    val overlapTv = TextView(d).apply {
        text = "Warning: widget saling tumpuk (outline merah)"
        textSize = 11f
        setTextColor(Color.rgb(0xFF, 0x6B, 0x6B))
        visibility = View.GONE
    }
    val slotRow = LinearLayout(d).apply { orientation = LinearLayout.HORIZONTAL }
    val snapRow = LinearLayout(d).apply { orientation = LinearLayout.HORIZONTAL }
    val editorBox = LinearLayout(d).apply { orientation = LinearLayout.VERTICAL }
    var xSbRef: SeekBar? = null
    var ySbRef: SeekBar? = null
    var xTvRef: TextView? = null
    var yTvRef: TextView? = null
    lateinit var previewView: WidgetPreviewView

    fun syncSliders() {
        val w = WidgetsData.items.getOrNull(WidgetsData.activeIdx) ?: return
        xTvRef?.text = "X: ${w.x} px"
        yTvRef?.text = "Y: ${w.y} px"
        xSbRef?.progress = w.x.coerceIn(0, 127)
        ySbRef?.progress = w.y.coerceIn(0, 31)
    }

    fun rebuildSnapRow() {
        snapRow.removeAllViews()
        snapRow.addView(TextView(d).apply {
            text = "Snap: "
            textSize = 11.5f
            gravity = Gravity.CENTER_VERTICAL
            setTextColor(Palette.SECONDARY)
        }, LinearLayout.LayoutParams(WRAP_CONTENT, MATCH_PARENT).apply { rightMargin = dp(4) })
        listOf(1 to "Free", 2 to "2px", 4 to "4px", 8 to "8px").forEach { (px, lbl) ->
            snapRow.addView(chip(lbl, WidgetsData.snapPx == px) {
                WidgetsData.snapPx = px
                rebuildSnapRow()
                previewView.invalidate()
            }, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { rightMargin = dp(5) })
        }
    }

    fun rebuildEditor() {
        slotRow.removeAllViews()
        editorBox.removeAllViews()
        if (WidgetsData.items.isEmpty()) WidgetsData.items.add(WidgetSlot(1, 4, 0, 1))
        WidgetsData.activeIdx = WidgetsData.activeIdx.coerceIn(0, WidgetsData.items.lastIndex)

        WidgetsData.items.forEachIndexed { idx, w ->
            val sel = idx == WidgetsData.activeIdx
            val lbl = "#${idx + 1} ${WidgetsData.typeNames.getOrElse(w.type) { "None" }}"
            slotRow.addView(chip(lbl, sel) {
                WidgetsData.activeIdx = idx
                rebuildEditor()
                previewView.invalidate()
            }, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { rightMargin = dp(6) })
        }

        val w = WidgetsData.items[WidgetsData.activeIdx]
        WidgetsData.clampWidget(w)
        val typeRow = TextView(d).apply {
            text = "Type: ${WidgetsData.typeNames.getOrElse(w.type) { "None" }}  (tap to change)"
            textSize = 13f
            setTextColor(Palette.ACCENT)
            setPadding(dp(10), dp(9), dp(10), dp(9))
            background = roundedBox(Palette.SURFACE_ALT, Palette.HAIRLINE, radiusDp = 8)
            setOnClickListener {
                showChoiceSheet("Widget Type", WidgetsData.typeNames, w.type) { pos ->
                    w.type = pos
                    WidgetsData.clampWidget(w)
                    rebuildEditor()
                    previewView.invalidate()
                }
            }
        }
        editorBox.addView(typeRow, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(8) })

        val xTv = TextView(d).apply { text = "X: ${w.x} px"; setTextColor(Palette.SECONDARY); textSize = 11.5f }
        val xSb = SeekBar(d).apply {
            max = 127
            progress = w.x.coerceIn(0, 127)
            setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
                override fun onProgressChanged(s: SeekBar?, p: Int, fromUser: Boolean) {
                    if (!fromUser) return
                    w.x = p
                    WidgetsData.clampWidget(w)
                    xTv.text = "X: ${w.x} px"
                    previewView.invalidate()
                }
                override fun onStartTrackingTouch(s: SeekBar?) {}
                override fun onStopTrackingTouch(s: SeekBar?) { progress = w.x }
            })
        }
        xTvRef = xTv; xSbRef = xSb
        editorBox.addView(xTv)
        editorBox.addView(xSb, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(6) })

        val yTv = TextView(d).apply { text = "Y: ${w.y} px"; setTextColor(Palette.SECONDARY); textSize = 11.5f }
        val ySb = SeekBar(d).apply {
            max = 31
            progress = w.y.coerceIn(0, 31)
            setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
                override fun onProgressChanged(s: SeekBar?, p: Int, fromUser: Boolean) {
                    if (!fromUser) return
                    w.y = p
                    WidgetsData.clampWidget(w)
                    yTv.text = "Y: ${w.y} px"
                    previewView.invalidate()
                }
                override fun onStartTrackingTouch(s: SeekBar?) {}
                override fun onStopTrackingTouch(s: SeekBar?) { progress = w.y }
            })
        }
        yTvRef = yTv; ySbRef = ySb
        editorBox.addView(yTv)
        editorBox.addView(ySb, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(6) })

        val swBig = Switch(d).apply {
            text = "2x Size"
            isChecked = (w.flags and 1) != 0
            setTextColor(Palette.TEXT)
            styleFlatSwitch(this)
            setOnCheckedChangeListener { _, c ->
                w.flags = if (c) w.flags or 1 else w.flags and 1.inv()
                WidgetsData.clampWidget(w)
                styleFlatSwitch(this)
                syncSliders()
                previewView.invalidate()
            }
        }
        editorBox.addView(swBig, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(4) })

        if (w.type == 1) {
            val swSec = Switch(d).apply {
                text = "Show Seconds (HH:MM:SS)"
                isChecked = (w.flags and 2) != 0
                setTextColor(Palette.TEXT)
                styleFlatSwitch(this)
                setOnCheckedChangeListener { _, c ->
                    w.flags = if (c) w.flags or 2 else w.flags and 2.inv()
                    WidgetsData.clampWidget(w)
                    styleFlatSwitch(this)
                    syncSliders()
                    previewView.invalidate()
                }
            }
            editorBox.addView(swSec)
        }
    }

    previewView = WidgetPreviewView(
        d,
        d,
        onSelectOrMove = { selChanged ->
            if (selChanged) rebuildEditor() else syncSliders()
        },
        onOverlapChanged = { ov ->
            overlapTv.visibility = if (ov) View.VISIBLE else View.GONE
        }
    )

    // Top helper + live interactive 128x32 OLED canvas
    wrap.addView(TextView(d).apply {
        text = "Tap & drag widget langsung di layar 128x32:"
        textSize = 11.5f
        setTextColor(Palette.SECONDARY)
    }, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(5) })
    wrap.addView(previewView, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(6) })
    wrap.addView(overlapTv, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(6) })

    val snapScroll = HorizontalScrollView(d).apply { isHorizontalScrollBarEnabled = false }
    snapScroll.addView(snapRow)
    wrap.addView(snapScroll, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(8) })

    val presetScroll = HorizontalScrollView(d).apply { isHorizontalScrollBarEnabled = false }
    val presetRow = LinearLayout(d).apply { orientation = LinearLayout.HORIZONTAL }
    listOf(
        "Clock + Rate" to { WidgetsData.presetClockRate() },
        "Mini Studio" to { WidgetsData.presetMiniStudio() },
        "Full Telemetry" to { WidgetsData.presetFullTelemetry() }
    ).forEach { (lbl, gen) ->
        presetRow.addView(chip(lbl) {
            WidgetsData.items = gen().toMutableList()
            WidgetsData.activeIdx = 0
            rebuildEditor()
            previewView.invalidate()
        }, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { rightMargin = dp(6) })
    }
    presetRow.addView(chip("+ Add") {
        if (WidgetsData.items.size < 8) {
            WidgetsData.items.add(WidgetSlot(1, 4, 0, 0))
            WidgetsData.activeIdx = WidgetsData.items.lastIndex
            rebuildEditor()
            previewView.invalidate()
        }
    }, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { rightMargin = dp(6) })
    presetRow.addView(chip("Delete") {
        if (WidgetsData.items.size > 1) {
            WidgetsData.items.removeAt(WidgetsData.activeIdx)
            WidgetsData.activeIdx = WidgetsData.activeIdx.coerceAtMost(WidgetsData.items.lastIndex)
            rebuildEditor()
            previewView.invalidate()
        }
    })
    presetScroll.addView(presetRow)
    wrap.addView(presetScroll, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(8) })

    val slotScroll = HorizontalScrollView(d).apply { isHorizontalScrollBarEnabled = false }
    slotScroll.addView(slotRow)
    wrap.addView(slotScroll, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(8) })
    wrap.addView(editorBox)

    rebuildSnapRow()
    rebuildEditor()
    scroll.addView(wrap)
    AlertDialog.Builder(d)
        .setTitle("Widgets & Clock (FW v59+)")
        .setView(scroll)
        .setPositiveButton("Upload to DAC") { _, _ ->
            val snap = WidgetsData.items.map { it.copy() }
            Ks01Service.usbExec.execute {
                val ok = hid.setWidgets(snap)
                Thread.sleep(25)
                val tok = ok && hid.setTimeNow()
                if (tok) {
                    runOnUiThread {
                        oledMode = 8
                        oledEnabled = true
                        sendOledAsync()
                        refreshOledPreviewTiles()
                    }
                }
                runOnUiThread {
                    Toast.makeText(d, if (tok) "Uploaded ${snap.size} widgets + synced clock" else "Upload failed", Toast.LENGTH_SHORT).show()
                }
            }
        }
        .setNeutralButton("Sync Clock") { _, _ ->
            Ks01Service.usbExec.execute {
                val ok = hid.setTimeNow()
                runOnUiThread {
                    Toast.makeText(d, if (ok) "Synced phone clock to DAC" else "Clock sync failed", Toast.LENGTH_SHORT).show()
                }
            }
        }
        .setNegativeButton("Close", null)
        .show()
}
