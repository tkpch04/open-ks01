// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
package org.openks01.companion

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Typeface
import android.view.HapticFeedbackConstants
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sin

/**
 * Tactile digital-mixer rotary encoder for touchscreens:
 * - Natural circular rotary spin around the dial (1:1 clockwise / counter-clockwise)
 * - Also supports straight vertical/horizontal linear drag when starting on the center cap
 * - Claims parent touch immediately on ACTION_DOWN so ScrollView / BottomSheet never steal drags
 * - Tap opens numeric entry; double-tap resets to default
 */
class RotaryKnobView(context: Context) : View(context) {
    var label: String = ""
    var valueText: String = ""
    var unitText: String = ""
    var normalized: Float = 0.5f
        set(value) {
            field = value.coerceIn(0f, 1f)
            invalidate()
        }
    var bipolar: Boolean = false
    var detentNorm: Float? = null
    var activeEnabled: Boolean = true

    var onNormalizedChange: ((norm: Float, finished: Boolean) -> Unit)? = null
    var onTap: (() -> Unit)? = null
    var onDoubleTap: (() -> Unit)? = null

    private val dp = resources.displayMetrics.density
    private val touchSlop = ViewConfiguration.get(context).scaledTouchSlop.toFloat()

    private var dialCx = 0f
    private var dialCy = 0f
    private var dialCapR = 24f
    private var downX = 0f
    private var downY = 0f
    private var lastX = 0f
    private var lastY = 0f
    private var lastAngle = 0.0
    private var dragging = false
    private var rotaryMode = false
    private var inDetent = false
    private var lastHapticStep = -1
    private var lastTapMs = 0L
    private var pendingSingleTap: Runnable? = null

    private val arcRect = RectF()

    private val trackPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeWidth = 3.5f * dp
    }
    private val activeArcPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeWidth = 4.2f * dp
    }
    private val glowPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.FILL
    }
    private val capFillPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.FILL
    }
    private val capRimPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = 1.4f * dp
    }
    private val pointerPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeWidth = 2.6f * dp
    }
    private val tickPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeWidth = 1.5f * dp
    }
    private val labelPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        textAlign = Paint.Align.CENTER
        textSize = 10.5f * dp
        letterSpacing = 0.08f
        typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
    }
    private val valuePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        textAlign = Paint.Align.CENTER
        textSize = 14.5f * dp
        typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
        fontFeatureSettings = "tnum"
    }
    private val unitPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        textAlign = Paint.Align.CENTER
        textSize = 10f * dp
        typeface = Typeface.SANS_SERIF
    }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        val minW = (92f * dp).roundToInt()
        val minH = (122f * dp).roundToInt()
        val w = resolveSize(minW, widthMeasureSpec)
        val h = resolveSize(minH, heightMeasureSpec)
        setMeasuredDimension(w, h)
    }

    override fun onDraw(canvas: Canvas) {
        val w = width.toFloat()
        val h = height.toFloat()
        if (w <= 0f || h <= 0f) return

        val topSpace = 18f * dp
        val bottomSpace = 34f * dp
        val availH = (h - topSpace - bottomSpace).coerceAtLeast(36f * dp)
        val availW = (w - 16f * dp).coerceAtLeast(36f * dp)
        val dialDia = min(availW, availH)
        val cx = w * 0.5f
        val cy = topSpace + availH * 0.5f
        val arcR = (dialDia * 0.5f - 4f * dp).coerceAtLeast(14f * dp)
        val capR = (arcR - 6.5f * dp).coerceAtLeast(10f * dp)
        dialCx = cx
        dialCy = cy
        dialCapR = capR

        // Top label
        labelPaint.color = Palette.SECONDARY
        canvas.drawText(label.uppercase(), cx, 13f * dp, labelPaint)

        // Active press halo behind knob
        if (dragging) {
            glowPaint.color = Palette.withAlpha(Palette.ACCENT, if (Palette.isLight) 28 else 38)
            canvas.drawCircle(cx, cy, arcR + 4f * dp, glowPaint)
        }

        // 270-degree track arc (135 deg to 405 deg)
        arcRect.set(cx - arcR, cy - arcR, cx + arcR, cy + arcR)
        trackPaint.color = Palette.withAlpha(Palette.HAIRLINE, if (Palette.isLight) 220 else 200)
        canvas.drawArc(arcRect, 135f, 270f, false, trackPaint)

        // Center-zero detent tick at 12 o'clock (270 deg)
        if (bipolar) {
            tickPaint.color = Palette.withAlpha(Palette.SECONDARY, 160)
            canvas.drawLine(cx, cy - arcR - 3.5f * dp, cx, cy - arcR + 1.5f * dp, tickPaint)
        }

        // Active value arc
        val accentCol = if (activeEnabled) Palette.ACCENT else Palette.MUTED_DIM
        activeArcPaint.color = accentCol
        if (bipolar) {
            val delta = (normalized - 0.5f) * 270f
            if (abs(delta) >= 1.5f) {
                canvas.drawArc(arcRect, 270f, delta, false, activeArcPaint)
            }
        } else {
            val sweep = normalized * 270f
            if (sweep >= 1.5f) {
                canvas.drawArc(arcRect, 135f, sweep, false, activeArcPaint)
            }
        }

        // Tactile rotary cap body
        capFillPaint.color = Palette.SURFACE_ALT
        canvas.drawCircle(cx, cy, capR, capFillPaint)
        capRimPaint.color = if (dragging) accentCol else Palette.HAIRLINE
        canvas.drawCircle(cx, cy, capR, capRimPaint)

        // Pointer notch
        val angleDeg = 135f + normalized * 270f
        val angleRad = angleDeg * (PI / 180.0)
        val innerR = capR * 0.28f
        val outerR = capR * 0.80f
        pointerPaint.color = if (dragging) Palette.readable(Palette.ACCENT, Palette.SURFACE_ALT) else Palette.TEXT
        canvas.drawLine(
            cx + (cos(angleRad) * innerR).toFloat(),
            cy + (sin(angleRad) * innerR).toFloat(),
            cx + (cos(angleRad) * outerR).toFloat(),
            cy + (sin(angleRad) * outerR).toFloat(),
            pointerPaint
        )

        // Numeric readout + unit
        valuePaint.color = if (dragging) Palette.readable(Palette.ACCENT, Palette.SURFACE) else Palette.TEXT
        val valY = h - 16f * dp
        canvas.drawText(valueText, cx, valY, valuePaint)
        if (unitText.isNotEmpty()) {
            unitPaint.color = Palette.SECONDARY
            canvas.drawText(unitText, cx, h - 3.5f * dp, unitPaint)
        }
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                downX = event.x
                downY = event.y
                lastX = event.x
                lastY = event.y
                lastAngle = atan2((event.y - dialCy).toDouble(), (event.x - dialCx).toDouble())
                dragging = false
                rotaryMode = false
                inDetent = detentNorm?.let { abs(normalized - it) < 0.01f } ?: false
                lastHapticStep = (normalized * 24f).roundToInt()
                parent?.requestDisallowInterceptTouchEvent(true)
                return true
            }
            MotionEvent.ACTION_MOVE -> {
                if (!dragging && hypot(event.x - downX, event.y - downY) > touchSlop * 0.65f) {
                    dragging = true
                    pendingSingleTap?.let { removeCallbacks(it) }
                    pendingSingleTap = null
                    parent?.requestDisallowInterceptTouchEvent(true)
                    // Decide between natural circular spin vs straight linear swipe from initial motion
                    val rx = event.x - dialCx
                    val ry = event.y - dialCy
                    val r = hypot(rx, ry)
                    val mvx = event.x - downX
                    val mvy = event.y - downY
                    val tangential = abs(rx * mvy - ry * mvx)
                    val radial = abs(rx * mvx + ry * mvy)
                    rotaryMode = (r >= dialCapR * 0.55f) && (tangential >= radial * 0.65f)
                    lastX = event.x
                    lastY = event.y
                    lastAngle = atan2((event.y - dialCy).toDouble(), (event.x - dialCx).toDouble())
                    invalidate()
                }
                if (dragging) {
                    val deltaNorm = if (rotaryMode) {
                        val r = hypot(event.x - dialCx, event.y - dialCy)
                        val curAngle = atan2((event.y - dialCy).toDouble(), (event.x - dialCx).toDouble())
                        var dAng = curAngle - lastAngle
                        while (dAng > PI) dAng -= 2.0 * PI
                        while (dAng < -PI) dAng += 2.0 * PI
                        lastAngle = curAngle
                        val dx = event.x - lastX
                        val dy = event.y - lastY
                        lastX = event.x
                        lastY = event.y
                        if (r >= 14f * dp) {
                            (dAng * (180.0 / PI) / 270.0).toFloat()
                        } else {
                            (dx * 0.65f - dy) / (180f * dp)
                        }
                    } else {
                        val dx = event.x - lastX
                        val dy = event.y - lastY
                        lastX = event.x
                        lastY = event.y
                        (dx * 0.65f - dy) / (180f * dp)
                    }

                    var next = (normalized + deltaNorm).coerceIn(0f, 1f)
                    val det = detentNorm
                    if (det != null && abs(next - det) <= 0.020f) {
                        next = det
                        if (!inDetent) {
                            inDetent = true
                            performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
                        }
                    } else {
                        inDetent = false
                    }
                    if (abs(next - normalized) >= 0.0005f) {
                        val prev = normalized
                        normalized = next
                        val step = (normalized * 24f).roundToInt()
                        if (step != lastHapticStep || (next == 0f && prev > 0f) || (next == 1f && prev < 1f)) {
                            lastHapticStep = step
                            performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
                        }
                        onNormalizedChange?.invoke(normalized, false)
                    }
                }
                return true
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                parent?.requestDisallowInterceptTouchEvent(false)
                val wasDragging = dragging
                dragging = false
                invalidate()
                if (wasDragging) {
                    onNormalizedChange?.invoke(normalized, true)
                } else if (event.actionMasked == MotionEvent.ACTION_UP) {
                    val now = System.currentTimeMillis()
                    if (now - lastTapMs <= 280L) {
                        lastTapMs = 0L
                        pendingSingleTap?.let { removeCallbacks(it) }
                        pendingSingleTap = null
                        performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
                        onDoubleTap?.invoke()
                    } else {
                        lastTapMs = now
                        val r = Runnable {
                            performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
                            onTap?.invoke()
                        }
                        pendingSingleTap = r
                        postDelayed(r, 230L)
                    }
                }
                return true
            }
        }
        return super.onTouchEvent(event)
    }

    override fun onDetachedFromWindow() {
        pendingSingleTap?.let { removeCallbacks(it) }
        pendingSingleTap = null
        super.onDetachedFromWindow()
    }
}
