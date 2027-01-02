// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
package org.openks01.companion

import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.DashPathEffect
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.graphics.Shader
import android.graphics.Typeface
import android.view.HapticFeedbackConstants
import android.view.MotionEvent
import android.view.ScaleGestureDetector
import android.view.View
import kotlin.math.abs
import kotlin.math.hypot
import kotlin.math.roundToInt

class EqCurveView(context: Context) : View(context) {
    var bands: Array<PeqBand> = PeqDefaults.flatBands()
    var visibleBands: Int = 10
    var preampDb: Float = 0f
    var peqEnabled: Boolean = true
    var selectedBand: Int = 0
    var onBandDragged: ((idx: Int, band: PeqBand, finished: Boolean) -> Unit)? = null
    var onBandSelected: ((idx: Int) -> Unit)? = null

    private var draggingIdx: Int = -1
    private var lastSendMs = 0L
    private var lastTapIdx: Int = -1
    private var lastTapMs = 0L
    private var downX = 0f
    private var downY = 0f
    private var moved = false
    private var inZeroDetent = false
    private var pinching = false

    private val dp = resources.displayMetrics.density
    private val padTop = 16f * dp
    private val padBottom = 24f * dp
    private val padLeft = 0f
    private val padRight = 0f

    private val bgPaint = Paint()
    private val gridPaint = Paint().apply { strokeWidth = 1f * dp }
    private val zeroPaint = Paint().apply { strokeWidth = 1.25f * dp }
    private val preampLinePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        strokeWidth = 1.2f * dp
        style = Paint.Style.STROKE
        pathEffect = DashPathEffect(floatArrayOf(5f * dp, 4f * dp), 0f)
    }
    private val eqOnlyPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        strokeWidth = 1.2f * dp
        style = Paint.Style.STROKE
        pathEffect = DashPathEffect(floatArrayOf(3f * dp, 3f * dp), 0f)
    }
    private val selBandCurvePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        strokeWidth = 1.6f * dp
        style = Paint.Style.STROKE
    }
    private val selBandFillPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.FILL
    }
    private val totalCurvePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        strokeWidth = 2.4f * dp
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
    }
    private val nodePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.FILL }
    private val nodeHaloPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.FILL }
    private val nodeStrokePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        strokeWidth = 1.8f * dp
        style = Paint.Style.STROKE
    }
    private val labelPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        textSize = 10f * dp
        typeface = Typeface.SANS_SERIF
        fontFeatureSettings = "tnum"
    }
    private val hudBgPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.FILL }
    private val hudBorderPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = 1f * dp
    }
    private val hudTextPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        textSize = 11.5f * dp
        typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
        fontFeatureSettings = "tnum"
        textAlign = Paint.Align.RIGHT
    }

    private val totalPath = Path()
    private val eqOnlyPath = Path()
    private val bandPath = Path()
    private val bandFillPath = Path()
    private val hudRect = RectF()

    private val scaleDetector = ScaleGestureDetector(context, object : ScaleGestureDetector.SimpleOnScaleGestureListener() {
        override fun onScaleBegin(detector: ScaleGestureDetector): Boolean {
            pinching = true
            draggingIdx = -1
            parent?.requestDisallowInterceptTouchEvent(true)
            performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
            invalidate()
            return true
        }

        override fun onScale(detector: ScaleGestureDetector): Boolean {
            val b = bands[selectedBand]
            val factor = detector.scaleFactor.coerceIn(0.85f, 1.18f)
            val nextQ = (b.q / factor).coerceIn(0.20f, 12.0f)
            b.q = (nextQ * 100f).roundToInt() / 100f
            invalidate()
            val now = System.currentTimeMillis()
            if (now - lastSendMs >= 25L) {
                lastSendMs = now
                onBandDragged?.invoke(selectedBand, b, false)
            }
            return true
        }

        override fun onScaleEnd(detector: ScaleGestureDetector) {
            pinching = false
            parent?.requestDisallowInterceptTouchEvent(false)
            onBandDragged?.invoke(selectedBand, bands[selectedBand], true)
            invalidate()
        }
    })

    private fun plotW(): Float = (width.toFloat() - padLeft - padRight).coerceAtLeast(1f)
    private fun plotH(): Float = (height.toFloat() - padTop - padBottom).coerceAtLeast(1f)

    private fun dbToY(db: Double): Float =
        padTop + ((15.0 - db.coerceIn(-15.0, 15.0)) / 30.0).toFloat() * plotH()

    private fun yToDb(y: Float): Float =
        (15.0 - ((y - padTop) / plotH()) * 30.0).toFloat().coerceIn(-15f, 15f)

    private fun freqToX(freq: Double): Float = padLeft + PeqDefaults.freqToNorm(freq) * plotW()

    override fun onDraw(canvas: Canvas) {
        val w = width.toFloat()
        val h = height.toFloat()
        if (w <= 0f || h <= 0f) return

        val surface = Palette.SURFACE
        bgPaint.color = surface
        gridPaint.color = Palette.withAlpha(Palette.HAIRLINE, if (Palette.isLight) 150 else 125)
        zeroPaint.color = Palette.withAlpha(Palette.SECONDARY, if (Palette.isLight) 145 else 135)
        preampLinePaint.color = Palette.withAlpha(Palette.SECONDARY, 165)
        eqOnlyPaint.color = Palette.withAlpha(Palette.SECONDARY, 110)
        selBandCurvePaint.color = Palette.withAlpha(Palette.ACCENT, if (Palette.isLight) 200 else 185)
        nodeStrokePaint.color = Palette.ACCENT

        canvas.drawRect(0f, 0f, w, h, bgPaint)

        // Horizontal dB grid
        for (db in listOf(-12.0, -6.0, 0.0, 6.0, 12.0)) {
            val y = dbToY(db)
            canvas.drawLine(0f, y, w, y, if (db == 0.0) zeroPaint else gridPaint)
            if (db == 12.0 || db == 0.0 || db == -12.0) {
                labelPaint.color = Palette.readable(Palette.SECONDARY, surface)
                labelPaint.textAlign = Paint.Align.LEFT
                val lbl = if (db > 0) "+12" else if (db < 0) "-12" else "0 dB"
                canvas.drawText(lbl, 8f * dp, y - 3f * dp, labelPaint)
            }
        }

        // Vertical log-frequency grid
        for ((f, label) in listOf(50.0 to "50", 100.0 to "100", 500.0 to "500", 1000.0 to "1k", 4000.0 to "4k", 10000.0 to "10k")) {
            val x = freqToX(f)
            canvas.drawLine(x, padTop, x, h - padBottom, gridPaint)
            labelPaint.color = Palette.readable(Palette.SECONDARY, surface)
            labelPaint.textAlign = Paint.Align.LEFT
            canvas.drawText(label, x + 4f * dp, h - 7f * dp, labelPaint)
        }

        val y0 = dbToY(0.0)

        // Preamp offset reference baseline
        if (peqEnabled && abs(preampDb) >= 0.05f) {
            val yPre = dbToY(preampDb.toDouble())
            canvas.drawLine(0f, yPre, w, yPre, preampLinePaint)
            labelPaint.color = Palette.readable(Palette.SECONDARY, surface)
            labelPaint.textAlign = Paint.Align.RIGHT
            canvas.drawText("PRE %+.1f dB".format(preampDb), w - 8f * dp, yPre - 3f * dp, labelPaint)
        }

        val steps = (plotW() / (3f * dp)).toInt().coerceIn(72, 160)
        val selBand = bands[selectedBand]
        val showSelBand = peqEnabled && selBand.type != BandType.BYPASS
        val showEqOnly = peqEnabled && abs(preampDb) >= 0.05f

        totalPath.reset()
        eqOnlyPath.reset()
        bandPath.reset()
        bandFillPath.reset()

        for (i in 0..steps) {
            val norm = i.toFloat() / steps
            val x = padLeft + norm * plotW()
            val f = PeqDefaults.normToFreq(norm).toDouble()
            val eqSumDb = if (peqEnabled) {
                var sum = 0.0
                for (b in bands) sum += PeqDefaults.bandResponseDb(b, f)
                sum
            } else 0.0
            val finalDb = if (peqEnabled) eqSumDb + preampDb else 0.0
            val yFinal = dbToY(finalDb)
            val yEqOnly = dbToY(eqSumDb)
            val yBand = dbToY(if (showSelBand) PeqDefaults.bandResponseDb(selBand, f) else 0.0)

            if (i == 0) {
                totalPath.moveTo(x, yFinal)
                eqOnlyPath.moveTo(x, yEqOnly)
                bandPath.moveTo(x, yBand)
                bandFillPath.moveTo(x, y0)
                bandFillPath.lineTo(x, yBand)
            } else {
                totalPath.lineTo(x, yFinal)
                eqOnlyPath.lineTo(x, yEqOnly)
                bandPath.lineTo(x, yBand)
                bandFillPath.lineTo(x, yBand)
            }
        }
        bandFillPath.lineTo(w, y0)
        bandFillPath.close()

        // 1. Selected band fill with soft accent fade
        if (showSelBand) {
            val topAlpha = if (Palette.isLight) 48 else 60
            selBandFillPaint.shader = LinearGradient(
                0f, padTop, 0f, h - padBottom,
                intArrayOf(
                    Palette.withAlpha(Palette.ACCENT, topAlpha),
                    Palette.withAlpha(Palette.ACCENT, 12),
                    Palette.withAlpha(Palette.ACCENT, topAlpha)
                ),
                floatArrayOf(0f, 0.5f, 1f),
                Shader.TileMode.CLAMP
            )
            canvas.drawPath(bandFillPath, selBandFillPaint)
            canvas.drawPath(bandPath, selBandCurvePaint)
        }

        // 2. Pre-preamp EQ sum (dashed)
        if (showEqOnly) {
            canvas.drawPath(eqOnlyPath, eqOnlyPaint)
        }

        // 3. Final output curve (EQ + Preamp)
        totalCurvePaint.color = if (peqEnabled) Palette.TEXT else Palette.MUTED_DIM
        canvas.drawPath(totalPath, totalCurvePaint)

        // 4. Band nodes
        val vis = visibleBands.coerceIn(1, bands.size)
        for (i in 0 until vis) {
            val b = bands[i]
            val nx = freqToX(b.freqHz.toDouble())
            val ny = dbToY(b.gainDb.toDouble())
            val isSel = (i == selectedBand)
            if (isSel) {
                if (draggingIdx == i) {
                    nodeHaloPaint.color = Palette.withAlpha(Palette.ACCENT, if (Palette.isLight) 46 else 56)
                    canvas.drawCircle(nx, ny, 18f * dp, nodeHaloPaint)
                }
                nodeHaloPaint.color = Palette.withAlpha(Palette.ACCENT, if (Palette.isLight) 28 else 34)
                canvas.drawCircle(nx, ny, 11f * dp, nodeHaloPaint)
                canvas.drawCircle(nx, ny, 10f * dp, nodeStrokePaint)
                nodePaint.color = Palette.ACCENT
                canvas.drawCircle(nx, ny, 4.8f * dp, nodePaint)
            } else {
                val active = b.type != BandType.BYPASS && abs(b.gainDb) >= 0.05f && peqEnabled
                nodePaint.color = if (active) Palette.TEXT else Palette.withAlpha(Palette.SECONDARY, 165)
                canvas.drawCircle(nx, ny, if (active) 3.8f * dp else 3.2f * dp, nodePaint)
            }
        }

        // 5. Floating pill HUD with solid backing while pinching or dragging
        val hudStr = when {
            pinching -> "B${selectedBand + 1}  Q %.2f".format(selBand.q)
            draggingIdx >= 0 -> {
                val fStr = if (selBand.freqHz >= 1000f) "%.2fk".format(selBand.freqHz / 1000f) else "%.0f Hz".format(selBand.freqHz)
                "B${selectedBand + 1}  $fStr  %+.1f dB".format(selBand.gainDb)
            }
            else -> null
        }
        if (hudStr != null) {
            val tw = hudTextPaint.measureText(hudStr)
            val padX = 10f * dp
            val pillH = 24f * dp
            val right = w - 10f * dp
            val top = 10f * dp
            hudRect.set(right - tw - padX * 2f, top, right, top + pillH)
            hudBgPaint.color = Palette.SURFACE_ALT
            hudBorderPaint.color = Palette.withAlpha(Palette.ACCENT, 140)
            canvas.drawRoundRect(hudRect, pillH * 0.5f, pillH * 0.5f, hudBgPaint)
            canvas.drawRoundRect(hudRect, pillH * 0.5f, pillH * 0.5f, hudBorderPaint)
            hudTextPaint.color = Palette.readable(Palette.ACCENT, Palette.SURFACE_ALT)
            canvas.drawText(hudStr, right - padX, top + 16f * dp, hudTextPaint)
        }
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        scaleDetector.onTouchEvent(event)
        if (pinching || event.pointerCount > 1) {
            draggingIdx = -1
            return true
        }

        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                var best = -1
                var bestD = 34f * dp // 68dp diameter generous touch target
                val vis = visibleBands.coerceIn(1, bands.size)
                for (i in 0 until vis) {
                    val d = hypot(freqToX(bands[i].freqHz.toDouble()) - event.x, dbToY(bands[i].gainDb.toDouble()) - event.y)
                    if (d < bestD) { bestD = d; best = i }
                }
                if (best >= 0) {
                    val now = System.currentTimeMillis()
                    if (best == lastTapIdx && (now - lastTapMs) <= 300L) {
                        lastTapIdx = -1
                        selectedBand = best
                        bands[best].gainDb = 0f
                        performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
                        onBandSelected?.invoke(best)
                        onBandDragged?.invoke(best, bands[best], true)
                        invalidate()
                        return true
                    }
                    lastTapIdx = best
                    lastTapMs = now
                    downX = event.x
                    downY = event.y
                    moved = false
                    draggingIdx = best
                    inZeroDetent = abs(bands[best].gainDb) < 0.05f
                    val changed = (selectedBand != best)
                    selectedBand = best
                    parent?.requestDisallowInterceptTouchEvent(true)
                    if (changed) {
                        performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
                        onBandSelected?.invoke(best)
                    }
                    invalidate()
                    return true
                }
            }
            MotionEvent.ACTION_MOVE -> {
                if (draggingIdx >= 0) {
                    if (!moved && hypot(event.x - downX, event.y - downY) < 5f * dp) return true
                    moved = true
                    val b = bands[draggingIdx]
                    val norm = (event.x - padLeft) / plotW()
                    b.freqHz = PeqDefaults.normToFreq(norm).coerceIn(20f, 20000f)
                    var g = ((yToDb(event.y) * 10f).roundToInt() / 10f).coerceIn(-15f, 15f)
                    if (abs(g) <= 0.25f) {
                        g = 0f
                        if (!inZeroDetent) {
                            inZeroDetent = true
                            performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
                        }
                    } else {
                        inZeroDetent = false
                    }
                    b.gainDb = g
                    invalidate()
                    val now = System.currentTimeMillis()
                    if (now - lastSendMs >= 25L) {
                        lastSendMs = now
                        onBandDragged?.invoke(draggingIdx, b, false)
                    }
                    return true
                }
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                if (draggingIdx >= 0) {
                    val idx = draggingIdx
                    draggingIdx = -1
                    parent?.requestDisallowInterceptTouchEvent(false)
                    if (moved) onBandDragged?.invoke(idx, bands[idx], true)
                    invalidate()
                    return true
                }
            }
        }
        return super.onTouchEvent(event)
    }
}
