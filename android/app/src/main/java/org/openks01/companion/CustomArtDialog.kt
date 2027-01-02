// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
package org.openks01.companion

import android.app.AlertDialog
import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.SeekBar
import android.widget.TextView
import android.widget.Toast
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.roundToInt
import kotlin.math.sin

internal object CustomArtData {
    const val W = 128
    const val H = 32
    const val FRAME_BYTES = 512
    const val MAX_FRAMES = 15

    var frames: MutableList<ByteArray> = demoWave().toMutableList()
    var activeFrame: Int = 0
    var fps: Int = 6
    var screensaverSec: Int = 0
    var brushPx: Int = 1
    var eraser: Boolean = false

    fun getPx(frame: ByteArray, x: Int, y: Int): Boolean {
        if (x !in 0 until W || y !in 0 until H) return false
        val page = y / 8
        val bit = y % 8
        return ((frame[page * W + x].toInt() and 0xFF) and (1 shl bit)) != 0
    }

    fun setPx(frame: ByteArray, x: Int, y: Int, on: Boolean) {
        if (x !in 0 until W || y !in 0 until H) return
        val idx = (y / 8) * W + x
        val mask = 1 shl (y % 8)
        val cur = frame[idx].toInt() and 0xFF
        frame[idx] = (if (on) cur or mask else cur and mask.inv()).toByte()
    }

    fun demoWave(): List<ByteArray> = List(6) { f ->
        ByteArray(FRAME_BYTES).also { buf ->
            val phase = (f / 6.0) * (2.0 * PI)
            for (x in 0 until W) {
                val t = (x.toDouble() / W) * (4.0 * PI) + phase
                val y = (16.0 + sin(t) * 10.0).roundToInt().coerceIn(1, 30)
                setPx(buf, x, (y - 1).coerceAtLeast(0), true)
                setPx(buf, x, y, true)
                setPx(buf, x, (y + 1).coerceAtMost(31), true)
                val y2 = (16.0 + cos(t + 1.5) * 6.0).roundToInt().coerceIn(1, 30)
                if (x % 2 == 0) setPx(buf, x, y2, true)
            }
        }
    }

    fun demoHeart(): List<ByteArray> = listOf(0.72f, 0.92f, 1.08f, 0.85f).map { sc ->
        ByteArray(FRAME_BYTES).also { buf ->
            for (y in 0 until H) {
                for (x in 0 until W) {
                    val nx = (x - 64f) / (11f * sc)
                    val ny = -((y - 15f) / (11f * sc))
                    val a = nx * nx + ny * ny - 1f
                    if (a * a * a - nx * nx * ny * ny * ny <= 0f) setPx(buf, x, y, true)
                }
            }
        }
    }

    fun demoBounce(): List<ByteArray> = List(MAX_FRAMES) { f ->
        ByteArray(FRAME_BYTES).also { buf ->
            val t = f.toFloat() / (MAX_FRAMES - 1)
            val cx = (18f + t * 92f).roundToInt()
            val cy = (24f - sin(t * PI).toFloat() * 17f).roundToInt()
            for (dy in -4..4) {
                for (dx in -4..4) {
                    if (dx * dx + dy * dy <= 18) setPx(buf, cx + dx, cy + dy, true)
                }
            }
            for (x in 4 until (W - 4)) setPx(buf, x, 30, true)
        }
    }
}

private class PixelCanvasView(ctx: Context) : View(ctx) {
    private val bgPaint = Paint().apply { color = Color.parseColor("#050505") }
    private val onPaint = Paint().apply { color = Color.parseColor("#EDEDED") }
    private val gridPaint = Paint().apply { color = Color.parseColor("#1D2028") }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        val w = MeasureSpec.getSize(widthMeasureSpec).coerceAtLeast(128)
        val h = (w / 4f).roundToInt().coerceAtLeast(64)
        setMeasuredDimension(w, h)
    }

    override fun onDraw(canvas: Canvas) {
        val cw = width.toFloat() / CustomArtData.W
        val ch = height.toFloat() / CustomArtData.H
        canvas.drawRect(0f, 0f, width.toFloat(), height.toFloat(), bgPaint)
        val frame = CustomArtData.frames.getOrNull(CustomArtData.activeFrame) ?: return
        for (y in 0 until CustomArtData.H) {
            for (x in 0 until CustomArtData.W) {
                val left = x * cw
                val top = y * ch
                if (CustomArtData.getPx(frame, x, y)) {
                    canvas.drawRect(left, top, left + cw - 0.5f, top + ch - 0.5f, onPaint)
                } else if (x % 8 == 0 || y % 8 == 0) {
                    canvas.drawRect(left, top, left + cw - 0.5f, top + ch - 0.5f, gridPaint)
                }
            }
        }
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_MOVE -> {
                parent?.requestDisallowInterceptTouchEvent(true)
                val frame = CustomArtData.frames.getOrNull(CustomArtData.activeFrame) ?: return true
                val gx = ((event.x / width.toFloat()) * CustomArtData.W).toInt()
                val gy = ((event.y / height.toFloat()) * CustomArtData.H).toInt()
                val r = (CustomArtData.brushPx - 1).coerceIn(0, 7)
                val on = !CustomArtData.eraser
                for (dy in 0..r) {
                    for (dx in 0..r) {
                        CustomArtData.setPx(frame, gx + dx, gy + dy, on)
                    }
                }
                invalidate()
                return true
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                parent?.requestDisallowInterceptTouchEvent(false)
                return true
            }
        }
        return super.onTouchEvent(event)
    }
}

internal fun MainActivity.showCustomArtDialog() {
    val d = this
    val scroll = ScrollView(d)
    val wrap = LinearLayout(d).apply {
        orientation = LinearLayout.VERTICAL
        setBackgroundColor(Palette.SURFACE)
        setPadding(dp(14), dp(12), dp(14), dp(12))
    }

    val canvasView = PixelCanvasView(d)
    val frameRow = LinearLayout(d).apply { orientation = LinearLayout.HORIZONTAL }

    fun rebuildFrameButtons() {
        frameRow.removeAllViews()
        CustomArtData.activeFrame = CustomArtData.activeFrame.coerceIn(0, (CustomArtData.frames.size - 1).coerceAtLeast(0))
        for (i in CustomArtData.frames.indices) {
            val sel = i == CustomArtData.activeFrame
            val btn = TextView(d).apply {
                text = " ${i + 1} "
                textSize = 12f
                applyTabular(bold = sel)
                setPadding(dp(10), dp(6), dp(10), dp(6))
                setTextColor(if (sel) Palette.BG else Palette.TEXT)
                background = roundedBox(if (sel) Palette.ACCENT else Palette.SURFACE_ALT, Palette.HAIRLINE, radiusDp = 8)
                setOnClickListener {
                    CustomArtData.activeFrame = i
                    rebuildFrameButtons()
                    canvasView.invalidate()
                }
            }
            frameRow.addView(btn, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { rightMargin = dp(6) })
        }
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

    // Presets row
    val presetScroll = HorizontalScrollView(d).apply { isHorizontalScrollBarEnabled = false }
    val presetRow = LinearLayout(d).apply { orientation = LinearLayout.HORIZONTAL }
    listOf(
        "Blank" to { listOf(ByteArray(CustomArtData.FRAME_BYTES)) },
        "Wave" to { CustomArtData.demoWave() },
        "Heart" to { CustomArtData.demoHeart() },
        "Bounce" to { CustomArtData.demoBounce() }
    ).forEach { (lbl, gen) ->
        presetRow.addView(chip(lbl) {
            CustomArtData.frames = gen().toMutableList()
            CustomArtData.activeFrame = 0
            rebuildFrameButtons()
            canvasView.invalidate()
        }, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { rightMargin = dp(6) })
    }
    presetScroll.addView(presetRow)
    wrap.addView(presetScroll, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(10) })

    // Pixel canvas
    wrap.addView(canvasView, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(10) })

    // Frame selector row
    val frameScroll = HorizontalScrollView(d).apply { isHorizontalScrollBarEnabled = false }
    frameScroll.addView(frameRow)
    wrap.addView(frameScroll, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(8) })
    rebuildFrameButtons()

    // Frame actions
    val actScroll = HorizontalScrollView(d).apply { isHorizontalScrollBarEnabled = false }
    val actRow = LinearLayout(d).apply { orientation = LinearLayout.HORIZONTAL }
    val toolRow = LinearLayout(d).apply { orientation = LinearLayout.HORIZONTAL }
    lateinit var drawChip: TextView
    lateinit var eraseChip: TextView
    fun refreshToolChips() {
        drawChip.setTextColor(if (!CustomArtData.eraser) Palette.BG else Palette.TEXT)
        drawChip.background = roundedBox(if (!CustomArtData.eraser) Palette.ACCENT else Palette.SURFACE_ALT, Palette.HAIRLINE, radiusDp = 8)
        eraseChip.setTextColor(if (CustomArtData.eraser) Palette.BG else Palette.TEXT)
        eraseChip.background = roundedBox(if (CustomArtData.eraser) Palette.ACCENT else Palette.SURFACE_ALT, Palette.HAIRLINE, radiusDp = 8)
    }
    drawChip = chip("Draw", !CustomArtData.eraser) { CustomArtData.eraser = false; refreshToolChips() }
    eraseChip = chip("Erase", CustomArtData.eraser) { CustomArtData.eraser = true; refreshToolChips() }
    toolRow.addView(drawChip, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { rightMargin = dp(6) })
    toolRow.addView(eraseChip, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { rightMargin = dp(6) })
    wrap.addView(toolRow, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(8) })

    listOf(
        "<" to {
            val i = CustomArtData.activeFrame
            if (i > 0) {
                val tmp = CustomArtData.frames[i]
                CustomArtData.frames[i] = CustomArtData.frames[i - 1]
                CustomArtData.frames[i - 1] = tmp
                CustomArtData.activeFrame = i - 1
                rebuildFrameButtons(); canvasView.invalidate()
            }
        },
        ">" to {
            val i = CustomArtData.activeFrame
            if (i + 1 < CustomArtData.frames.size) {
                val tmp = CustomArtData.frames[i]
                CustomArtData.frames[i] = CustomArtData.frames[i + 1]
                CustomArtData.frames[i + 1] = tmp
                CustomArtData.activeFrame = i + 1
                rebuildFrameButtons(); canvasView.invalidate()
            }
        },
        "+ Frame" to {
            if (CustomArtData.frames.size < CustomArtData.MAX_FRAMES) {
                CustomArtData.frames.add(ByteArray(CustomArtData.FRAME_BYTES))
                CustomArtData.activeFrame = CustomArtData.frames.lastIndex
                rebuildFrameButtons(); canvasView.invalidate()
            }
        },
        "Duplicate" to {
            if (CustomArtData.frames.size < CustomArtData.MAX_FRAMES && CustomArtData.frames.isNotEmpty()) {
                val copy = CustomArtData.frames[CustomArtData.activeFrame].copyOf()
                CustomArtData.frames.add(copy)
                CustomArtData.activeFrame = CustomArtData.frames.lastIndex
                rebuildFrameButtons(); canvasView.invalidate()
            }
        },
        "Clear" to {
            CustomArtData.frames.getOrNull(CustomArtData.activeFrame)?.fill(0)
            canvasView.invalidate()
        },
        "Invert" to {
            CustomArtData.frames.getOrNull(CustomArtData.activeFrame)?.let { f ->
                for (i in f.indices) f[i] = (f[i].toInt() xor 0xFF).toByte()
            }
            canvasView.invalidate()
        },
        "Delete" to {
            if (CustomArtData.frames.size > 1) {
                CustomArtData.frames.removeAt(CustomArtData.activeFrame)
                CustomArtData.activeFrame = CustomArtData.activeFrame.coerceAtMost(CustomArtData.frames.lastIndex)
                rebuildFrameButtons(); canvasView.invalidate()
            }
        }
    ).forEach { (lbl, fn) ->
        actRow.addView(chip(lbl) { fn() }, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { rightMargin = dp(6) })
    }
    actScroll.addView(actRow)
    wrap.addView(actScroll, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(10) })

    fun addSlider(label: String, min: Int, max: Int, initial: Int, fmt: (Int) -> String, onChange: (Int) -> Unit) {
        val lblTv = TextView(d).apply {
            text = "$label: ${fmt(initial)}"
            textSize = 12.5f
            setTextColor(Palette.TEXT)
        }
        val sb = SeekBar(d).apply {
            this.max = max - min
            progress = (initial - min).coerceIn(0, this.max)
            setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
                override fun onProgressChanged(s: SeekBar?, p: Int, fromUser: Boolean) {
                    val v = p + min
                    lblTv.text = "$label: ${fmt(v)}"
                    onChange(v)
                }
                override fun onStartTrackingTouch(s: SeekBar?) {}
                override fun onStopTrackingTouch(s: SeekBar?) {}
            })
        }
        wrap.addView(lblTv)
        wrap.addView(sb, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(6) })
    }

    addSlider("Brush", 1, 8, CustomArtData.brushPx, { "$it px" }) { CustomArtData.brushPx = it }
    addSlider("FPS", 1, 15, CustomArtData.fps, { "$it FPS" }) { CustomArtData.fps = it }
    addSlider("Screensaver", 0, 120, CustomArtData.screensaverSec, { if (it == 0) "Off" else "$it s idle" }) {
        CustomArtData.screensaverSec = it
    }

    scroll.addView(wrap)
    AlertDialog.Builder(d)
        .setTitle("Custom OLED Art (128x32, max 15)")
        .setView(scroll)
        .setPositiveButton("Upload to DAC") { _, _ ->
            val snap = CustomArtData.frames.map { it.copyOf() }
            val fps = CustomArtData.fps
            val ss = CustomArtData.screensaverSec
            Ks01Service.usbExec.execute {
                val ok = hid.uploadCustomArt(snap, fps, ss)
                if (ok && ss == 0) {
                    runOnUiThread {
                        oledMode = 6
                        oledEnabled = true
                        sendOledAsync()
                        refreshOledPreviewTiles()
                    }
                }
                runOnUiThread {
                    val msg = if (ok) {
                        if (ss == 0) "Uploaded ${snap.size} frame(s) @ $fps FPS (FW v57+)"
                        else "Uploaded ${snap.size} frame(s) @ $fps FPS (Screensaver ${ss}s)"
                    } else "Upload failed (check USB connection)"
                    Toast.makeText(d, msg, Toast.LENGTH_SHORT).show()
                }
            }
        }
        .setNeutralButton("Clear DAC") { _, _ ->
            Ks01Service.usbExec.execute {
                val ok = hid.clearCustomArt()
                runOnUiThread {
                    Toast.makeText(d, if (ok) "Cleared custom art on DAC" else "Clear failed", Toast.LENGTH_SHORT).show()
                }
            }
        }
        .setNegativeButton("Close", null)
        .show()
}
