// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
package org.openks01.companion

import android.app.AlertDialog
import android.content.Context
import android.content.res.ColorStateList
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.text.InputType
import android.text.TextUtils
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.SeekBar
import android.widget.Switch
import android.widget.TextView
import com.google.android.material.bottomsheet.BottomSheetDialog
import kotlin.math.abs
import kotlin.math.hypot
import kotlin.math.roundToInt

object Palette {
    val themeModes = arrayOf("OLED Black", "Charcoal", "Slate", "Paper Light", "Custom")
    val accentNames = arrayOf("Amber", "Cyan", "Emerald", "Coral", "Violet", "Silver", "Custom")
    private val accentInts = intArrayOf(
        Color.parseColor("#FFB000"),
        Color.parseColor("#38BDF8"),
        Color.parseColor("#34D399"),
        Color.parseColor("#F87171"),
        Color.parseColor("#A78BFA"),
        Color.parseColor("#D4D4D8")
    )

    var BG = Color.parseColor("#000000")
    var SURFACE = Color.parseColor("#121316")
    var SURFACE_ALT = Color.parseColor("#1C1E24")
    var HAIRLINE = Color.parseColor("#272A32")
    var TEXT = Color.parseColor("#EDEDED")
    var SECONDARY = Color.parseColor("#9499A6")
    var ACCENT = Color.parseColor("#FFB000")
    var MUTED_DIM = Color.parseColor("#4E5360")
    var mode = 0
    var accentIdx = 0
    var highContrast = false
    var customBg = Color.parseColor("#0D1117")
    var customAccent = Color.parseColor("#FFB000")
    var isLight: Boolean = false
        private set

    fun hex(color: Int): String = "#%06X".format(color and 0xFFFFFF)

    private fun mix(c1: Int, c2: Int, t: Float): Int {
        val k = t.coerceIn(0f, 1f)
        val r = (Color.red(c1) + (Color.red(c2) - Color.red(c1)) * k).roundToInt().coerceIn(0, 255)
        val g = (Color.green(c1) + (Color.green(c2) - Color.green(c1)) * k).roundToInt().coerceIn(0, 255)
        val b = (Color.blue(c1) + (Color.blue(c2) - Color.blue(c1)) * k).roundToInt().coerceIn(0, 255)
        return Color.rgb(r, g, b)
    }

    fun load(ctx: Context) {
        val sp = ctx.getSharedPreferences("openks01_prefs", Context.MODE_PRIVATE)
        customBg = sp.getInt("custom_bg", Color.parseColor("#0D1117"))
        customAccent = sp.getInt("custom_accent", Color.parseColor("#FFB000"))
        apply(
            sp.getInt("theme_mode", 0),
            sp.getInt("theme_accent", 0),
            sp.getBoolean("high_contrast", false)
        )
    }

    fun save(
        ctx: Context,
        mode: Int,
        accentIdx: Int,
        highContrast: Boolean,
        customBgColor: Int = customBg,
        customAccentColor: Int = customAccent
    ) {
        customBg = customBgColor or (0xFF shl 24)
        customAccent = customAccentColor or (0xFF shl 24)
        ctx.getSharedPreferences("openks01_prefs", Context.MODE_PRIVATE).edit()
            .putInt("theme_mode", mode.coerceIn(0, themeModes.lastIndex))
            .putInt("theme_accent", accentIdx.coerceIn(0, accentNames.lastIndex))
            .putBoolean("high_contrast", highContrast)
            .putInt("custom_bg", customBg)
            .putInt("custom_accent", customAccent)
            .apply()
        apply(mode, accentIdx, highContrast)
    }

    fun apply(mode: Int, accentIdx: Int, highContrast: Boolean) {
        this.mode = mode.coerceIn(0, themeModes.lastIndex)
        this.accentIdx = accentIdx.coerceIn(0, accentNames.lastIndex)
        this.highContrast = highContrast
        when (this.mode) {
            1 -> {
                isLight = false
                BG = Color.parseColor("#101216"); SURFACE = Color.parseColor("#1A1D24")
                SURFACE_ALT = Color.parseColor("#232732"); HAIRLINE = Color.parseColor("#2F3543")
                TEXT = Color.parseColor("#EEF0F4"); SECONDARY = Color.parseColor("#98A2B3")
                MUTED_DIM = Color.parseColor("#555E70")
            }
            2 -> {
                isLight = false
                BG = Color.parseColor("#1A1D24"); SURFACE = Color.parseColor("#242832")
                SURFACE_ALT = Color.parseColor("#2E3442"); HAIRLINE = Color.parseColor("#3B4252")
                TEXT = Color.parseColor("#F2F4F8"); SECONDARY = Color.parseColor("#A6B0C2")
                MUTED_DIM = Color.parseColor("#616B7E")
            }
            3 -> {
                isLight = true
                BG = Color.parseColor("#ECEBE7"); SURFACE = Color.parseColor("#FAFAF8")
                SURFACE_ALT = Color.parseColor("#EEEDE9"); HAIRLINE = Color.parseColor("#D5D3CD")
                TEXT = Color.parseColor("#1A1A1A"); SECONDARY = Color.parseColor("#5F5E5A")
                MUTED_DIM = Color.parseColor("#96948E")
            }
            4 -> {
                BG = customBg or (0xFF shl 24)
                val lum = luminance(BG)
                isLight = lum > 0.32
                val lift = if (isLight) Color.WHITE else Color.WHITE
                val drop = Color.BLACK
                SURFACE = if (isLight) mix(BG, lift, 0.55f) else mix(BG, lift, 0.08f)
                SURFACE_ALT = if (isLight) mix(BG, drop, 0.06f) else mix(BG, lift, 0.14f)
                HAIRLINE = if (isLight) mix(BG, drop, 0.18f) else mix(BG, lift, 0.20f)
                TEXT = readable(if (isLight) Color.parseColor("#161618") else Color.parseColor("#F2F2F5"), BG, 7.0)
                SECONDARY = readable(if (isLight) mix(TEXT, BG, 0.35f) else mix(TEXT, BG, 0.35f), BG, 4.5)
                MUTED_DIM = mix(SECONDARY, BG, 0.40f)
            }
            else -> {
                isLight = false
                BG = Color.parseColor("#000000"); SURFACE = Color.parseColor("#121316")
                SURFACE_ALT = Color.parseColor("#1C1E24"); HAIRLINE = Color.parseColor("#272A32")
                TEXT = Color.parseColor("#EDEDED"); SECONDARY = Color.parseColor("#9499A6")
                MUTED_DIM = Color.parseColor("#4E5360")
            }
        }
        if (highContrast) {
            HAIRLINE = if (isLight) Color.parseColor("#404044") else Color.parseColor("#6E6E76")
            SECONDARY = if (isLight) Color.parseColor("#222226") else Color.parseColor("#C8C8CE")
        }
        val rawAccent = if (this.accentIdx >= accentInts.size) customAccent else accentInts[this.accentIdx]
        ACCENT = readable(rawAccent, BG, 4.5)
    }

    fun withAlpha(color: Int, alpha: Int): Int =
        Color.argb(alpha.coerceIn(0, 255), Color.red(color), Color.green(color), Color.blue(color))

    private fun srgbToLin(c: Int): Double {
        val v = c / 255.0
        return if (v <= 0.03928) v / 12.92 else Math.pow((v + 0.055) / 1.055, 2.4)
    }

    private fun luminance(color: Int): Double =
        0.2126 * srgbToLin(Color.red(color)) +
            0.7152 * srgbToLin(Color.green(color)) +
            0.0722 * srgbToLin(Color.blue(color))

    private fun contrastRatio(c1: Int, c2: Int): Double {
        val l1 = luminance(c1)
        val l2 = luminance(c2)
        val hi = maxOf(l1, l2)
        val lo = minOf(l1, l2)
        return (hi + 0.05) / (lo + 0.05)
    }

    fun readable(fg: Int, bg: Int, minRatio: Double = 4.5): Int {
        if (contrastRatio(fg, bg) >= minRatio) return fg
        val target = if (contrastRatio(Color.BLACK, bg) >= contrastRatio(Color.WHITE, bg)) Color.BLACK else Color.WHITE
        val fr = Color.red(fg); val fgb = Color.green(fg); val fb = Color.blue(fg)
        val tr = Color.red(target); val tg = Color.green(target); val tb = Color.blue(target)
        for (step in 1..20) {
            val t = step / 20.0
            val r = (fr + (tr - fr) * t).roundToInt().coerceIn(0, 255)
            val g = (fgb + (tg - fgb) * t).roundToInt().coerceIn(0, 255)
            val b = (fb + (tb - fb) * t).roundToInt().coerceIn(0, 255)
            val cand = Color.rgb(r, g, b)
            if (contrastRatio(cand, bg) >= minRatio) return cand
        }
        return target
    }
}

fun Context.dp(v: Int): Int = (v * resources.displayMetrics.density).roundToInt()

fun TextView.applyTabular(bold: Boolean = false) {
    typeface = if (bold) Typeface.create("sans-serif-medium", Typeface.NORMAL) else Typeface.SANS_SERIF
    fontFeatureSettings = "tnum"
}

fun Context.flatBox(fill: Int, stroke: Int = Color.TRANSPARENT, radiusDp: Int = 0, strokeDp: Int = 1): GradientDrawable {
    return GradientDrawable().apply {
        shape = GradientDrawable.RECTANGLE
        cornerRadius = dp(radiusDp).toFloat()
        setColor(fill)
        if (stroke != Color.TRANSPARENT) setStroke(dp(strokeDp), stroke)
    }
}

fun Context.roundedBox(fill: Int, stroke: Int = Color.TRANSPARENT, radiusDp: Int = 16, strokeDp: Int = 1): GradientDrawable {
    return GradientDrawable().apply {
        shape = GradientDrawable.RECTANGLE
        cornerRadius = dp(radiusDp).toFloat()
        setColor(fill)
        if (stroke != Color.TRANSPARENT) setStroke(dp(strokeDp), stroke)
    }
}

fun Context.pillBox(fill: Int, stroke: Int = Color.TRANSPARENT, strokeDp: Int = 1): GradientDrawable {
    return GradientDrawable().apply {
        shape = GradientDrawable.RECTANGLE
        cornerRadius = dp(999).toFloat()
        setColor(fill)
        if (stroke != Color.TRANSPARENT) setStroke(dp(strokeDp), stroke)
    }
}

fun Context.makeHairline(vertical: Boolean = false): View {
    return View(this).apply {
        setBackgroundColor(Palette.HAIRLINE)
        layoutParams = if (vertical) {
            LinearLayout.LayoutParams(dp(1), MATCH_PARENT)
        } else {
            LinearLayout.LayoutParams(MATCH_PARENT, dp(1))
        }
    }
}

fun Context.makeSectionLabel(title: String): TextView {
    return TextView(this).apply {
        text = title.uppercase()
        textSize = 11f
        letterSpacing = 0.08f
        setTextColor(Palette.SECONDARY)
        typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
        setPadding(dp(16), dp(18), dp(16), dp(6))
    }
}

fun Context.styleFlatSwitch(sw: Switch) {
    sw.thumbTintList = ColorStateList.valueOf(if (sw.isChecked) Palette.ACCENT else Palette.SECONDARY)
    val trackOn = Color.argb(85, Color.red(Palette.ACCENT), Color.green(Palette.ACCENT), Color.blue(Palette.ACCENT))
    sw.trackTintList = ColorStateList.valueOf(if (sw.isChecked) trackOn else Palette.HAIRLINE)
}

fun Context.makeValueRow(
    label: String,
    value: String,
    accentValue: Boolean = false,
    onClick: () -> Unit
): LinearLayout {
    return LinearLayout(this).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        minimumHeight = dp(48)
        setBackgroundColor(Palette.BG)
        setPadding(dp(16), dp(10), dp(16), dp(10))
        setOnClickListener { onClick() }

        addView(TextView(context).apply {
            text = label
            textSize = 14f
            typeface = Typeface.SANS_SERIF
            setTextColor(Palette.TEXT)
            maxLines = 1
            ellipsize = TextUtils.TruncateAt.END
        }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { rightMargin = dp(12) })

        addView(TextView(context).apply {
            text = value
            textSize = 14f
            applyTabular(bold = accentValue)
            setTextColor(if (accentValue) Palette.ACCENT else Palette.SECONDARY)
            maxLines = 1
            ellipsize = TextUtils.TruncateAt.END
        })
    }
}

/**
 * Clean value row that turns into a live inline horizontal slider on touch-hold or horizontal drag,
 * with a fading accent highlight fill that appears only while interacting. Tap still opens onTap.
 */
fun Context.makeInlineSlideRow(
    label: String,
    initialValue: Int,
    minVal: Int,
    maxVal: Int,
    fmt: (Int) -> String,
    onLiveChange: (value: Int, finished: Boolean) -> Unit,
    onTap: () -> Unit
): android.widget.FrameLayout {
    val span = (maxVal - minVal).coerceAtLeast(1)
    var curVal = initialValue.coerceIn(minVal, maxVal)
    val touchSlop = android.view.ViewConfiguration.get(this).scaledTouchSlop.toFloat()

    val root = android.widget.FrameLayout(this).apply {
        minimumHeight = dp(48)
        setBackgroundColor(Palette.BG)
    }

    // Fading slider highlight fill + leading accent bar (hidden at rest, fades in on interaction)
    var highlightFrac = (curVal - minVal).toFloat() / span.toFloat()
    val highlightFill = View(this).apply {
        alpha = 0f
        background = object : android.graphics.drawable.Drawable() {
            private val fillPaint = android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG).apply {
                style = android.graphics.Paint.Style.FILL
            }
            private val edgePaint = android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG).apply {
                style = android.graphics.Paint.Style.FILL
            }
            override fun draw(canvas: android.graphics.Canvas) {
                val b = bounds
                if (b.width() <= 0 || b.height() <= 0) return
                val fw = (b.width() * highlightFrac.coerceIn(0f, 1f))
                fillPaint.color = Palette.withAlpha(Palette.ACCENT, if (Palette.isLight) 42 else 52)
                canvas.drawRect(0f, 0f, fw, b.height().toFloat(), fillPaint)
                if (fw > 2f) {
                    edgePaint.color = Palette.ACCENT
                    val edgeW = dp(2).toFloat()
                    canvas.drawRect((fw - edgeW).coerceAtLeast(0f), 0f, fw, b.height().toFloat(), edgePaint)
                }
            }
            override fun setAlpha(a: Int) {}
            override fun setColorFilter(cf: android.graphics.ColorFilter?) {}
            @Deprecated("Deprecated in Java")
            override fun getOpacity(): Int = android.graphics.PixelFormat.TRANSLUCENT
        }
    }
    root.addView(highlightFill, android.widget.FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))

    val row = LinearLayout(this).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        minimumHeight = dp(48)
        setPadding(dp(16), dp(10), dp(16), dp(10))
    }
    val labelTv = TextView(this).apply {
        text = label
        textSize = 14f
        typeface = Typeface.SANS_SERIF
        setTextColor(Palette.TEXT)
        maxLines = 1
        ellipsize = TextUtils.TruncateAt.END
    }
    val valTv = TextView(this).apply {
        text = fmt(curVal)
        textSize = 14f
        applyTabular(bold = false)
        setTextColor(Palette.SECONDARY)
        maxLines = 1
        ellipsize = TextUtils.TruncateAt.END
    }
    row.addView(labelTv, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { rightMargin = dp(12) })
    row.addView(valTv)
    root.addView(row, android.widget.FrameLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT, Gravity.CENTER_VERTICAL))

    var downX = 0f
    var downY = 0f
    var startVal = curVal
    var sliding = false
    var verticalScroll = false
    var lastSendMs = 0L
    var holdRunnable: Runnable? = null

    fun showHighlight(show: Boolean) {
        highlightFill.animate().cancel()
        highlightFill.animate()
            .alpha(if (show) 1f else 0f)
            .setDuration(if (show) 130L else 220L)
            .start()
        valTv.applyTabular(bold = show)
        valTv.setTextColor(if (show) Palette.readable(Palette.ACCENT, Palette.BG) else Palette.SECONDARY)
    }

    fun engageSlide(view: View) {
        if (sliding) return
        sliding = true
        view.parent?.requestDisallowInterceptTouchEvent(true)
        view.performHapticFeedback(android.view.HapticFeedbackConstants.CLOCK_TICK)
        highlightFill.invalidate()
        showHighlight(true)
    }

    root.setOnTouchListener { v, ev ->
        when (ev.actionMasked) {
            android.view.MotionEvent.ACTION_DOWN -> {
                downX = ev.x
                downY = ev.y
                startVal = curVal
                sliding = false
                verticalScroll = false
                val r = Runnable {
                    if (!verticalScroll && !sliding) {
                        engageSlide(v)
                    }
                }
                holdRunnable = r
                v.postDelayed(r, 170L)
                true
            }
            android.view.MotionEvent.ACTION_MOVE -> {
                val dx = ev.x - downX
                val dy = ev.y - downY
                if (!sliding && !verticalScroll) {
                    if (kotlin.math.abs(dx) > touchSlop && kotlin.math.abs(dx) > kotlin.math.abs(dy) * 1.15f) {
                        holdRunnable?.let { v.removeCallbacks(it) }
                        holdRunnable = null
                        engageSlide(v)
                        downX = ev.x
                        startVal = curVal
                    } else if (kotlin.math.abs(dy) > touchSlop && kotlin.math.abs(dy) > kotlin.math.abs(dx) * 1.15f) {
                        holdRunnable?.let { v.removeCallbacks(it) }
                        holdRunnable = null
                        verticalScroll = true
                        v.parent?.requestDisallowInterceptTouchEvent(false)
                        return@setOnTouchListener false
                    }
                }
                if (sliding) {
                    val trackW = (v.width - dp(32)).coerceAtLeast(dp(120)).toFloat()
                    val deltaFrac = (ev.x - downX) / trackW
                    val next = (startVal + (deltaFrac * span).roundToInt()).coerceIn(minVal, maxVal)
                    if (next != curVal) {
                        curVal = next
                        highlightFrac = (curVal - minVal).toFloat() / span.toFloat()
                        highlightFill.invalidate()
                        valTv.text = fmt(curVal)
                        val now = System.currentTimeMillis()
                        if (now - lastSendMs >= 32L) {
                            lastSendMs = now
                            onLiveChange(curVal, false)
                        }
                    }
                }
                true
            }
            android.view.MotionEvent.ACTION_UP, android.view.MotionEvent.ACTION_CANCEL -> {
                holdRunnable?.let { v.removeCallbacks(it) }
                holdRunnable = null
                v.parent?.requestDisallowInterceptTouchEvent(false)
                if (sliding) {
                    sliding = false
                    showHighlight(false)
                    onLiveChange(curVal, true)
                } else if (!verticalScroll && ev.actionMasked == android.view.MotionEvent.ACTION_UP) {
                    v.performClick()
                    onTap()
                }
                true
            }
            else -> false
        }
    }
    return root
}

fun Context.showColorPickerSheet(
    title: String,
    initialColor: Int,
    onApply: (Int) -> Unit
) {
    val hsv = FloatArray(3)
    Color.colorToHSV(initialColor, hsv)
    var curColor = initialColor or (0xFF shl 24)
    val dlg = BottomSheetDialog(this)

    val root = LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        background = roundedBox(Palette.SURFACE, Palette.HAIRLINE, radiusDp = 20)
        setPadding(dp(18), dp(16), dp(18), dp(22))
    }

    val headerRow = LinearLayout(this).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
    }
    headerRow.addView(TextView(this).apply {
        text = title.uppercase()
        textSize = 11.5f
        letterSpacing = 0.08f
        typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
        setTextColor(Palette.SECONDARY)
    }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))

    val previewDot = View(this).apply {
        background = roundedBox(curColor, Palette.HAIRLINE, radiusDp = 8)
    }
    headerRow.addView(previewDot, LinearLayout.LayoutParams(dp(34), dp(24)).apply { rightMargin = dp(10) })

    val hexInput = EditText(this).apply {
        setText(Palette.hex(curColor))
        textSize = 13f
        applyTabular(bold = true)
        setTextColor(Palette.TEXT)
        background = flatBox(Palette.SURFACE_ALT, Palette.HAIRLINE, radiusDp = 8)
        setPadding(dp(10), dp(6), dp(10), dp(6))
        isSingleLine = true
    }
    headerRow.addView(hexInput, LinearLayout.LayoutParams(dp(96), WRAP_CONTENT))
    root.addView(headerRow, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(14) })

    var updatingHex = false
    lateinit var svBox: View
    lateinit var hueBar: View

    fun syncUiFromHsv(updateEdit: Boolean = true) {
        curColor = Color.HSVToColor(hsv)
        previewDot.background = roundedBox(curColor, Palette.HAIRLINE, radiusDp = 8)
        if (updateEdit) {
            updatingHex = true
            hexInput.setText(Palette.hex(curColor))
            hexInput.setSelection(hexInput.text.length)
            updatingHex = false
        }
        svBox.invalidate()
        hueBar.invalidate()
    }

    // 2D Saturation / Value square
    svBox = object : View(this) {
        private val p = android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG)
        private val ring = android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG).apply {
            style = android.graphics.Paint.Style.STROKE
            strokeWidth = dp(2).toFloat()
        }
        override fun onDraw(canvas: android.graphics.Canvas) {
            val w = width.toFloat(); val h = height.toFloat()
            if (w <= 0f || h <= 0f) return
            val pureHue = Color.HSVToColor(floatArrayOf(hsv[0], 1f, 1f))
            p.shader = android.graphics.LinearGradient(0f, 0f, w, 0f, Color.WHITE, pureHue, android.graphics.Shader.TileMode.CLAMP)
            canvas.drawRect(0f, 0f, w, h, p)
            p.shader = android.graphics.LinearGradient(0f, 0f, 0f, h, Color.TRANSPARENT, Color.BLACK, android.graphics.Shader.TileMode.CLAMP)
            canvas.drawRect(0f, 0f, w, h, p)
            p.shader = null
            val px = hsv[1].coerceIn(0f, 1f) * w
            val py = (1f - hsv[2].coerceIn(0f, 1f)) * h
            ring.color = Color.BLACK
            canvas.drawCircle(px, py, dp(8).toFloat(), ring)
            ring.color = Color.WHITE
            canvas.drawCircle(px, py, dp(6).toFloat(), ring)
        }
        override fun onTouchEvent(ev: MotionEvent): Boolean {
            if (ev.actionMasked == MotionEvent.ACTION_DOWN) parent?.requestDisallowInterceptTouchEvent(true)
            if (ev.actionMasked == MotionEvent.ACTION_UP || ev.actionMasked == MotionEvent.ACTION_CANCEL) {
                parent?.requestDisallowInterceptTouchEvent(false)
            }
            if (width > 0 && height > 0) {
                hsv[1] = (ev.x / width.toFloat()).coerceIn(0f, 1f)
                hsv[2] = (1f - ev.y / height.toFloat()).coerceIn(0f, 1f)
                syncUiFromHsv()
            }
            return true
        }
    }
    root.addView(svBox, LinearLayout.LayoutParams(MATCH_PARENT, dp(170)).apply { bottomMargin = dp(12) })

    // 360-deg Rainbow Hue bar
    hueBar = object : View(this) {
        private val p = android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG)
        private val bar = android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG).apply {
            style = android.graphics.Paint.Style.STROKE
            strokeWidth = dp(2).toFloat()
            color = Color.WHITE
        }
        private val rainbow = intArrayOf(
            Color.RED, Color.YELLOW, Color.GREEN, Color.CYAN, Color.BLUE, Color.MAGENTA, Color.RED
        )
        override fun onDraw(canvas: android.graphics.Canvas) {
            val w = width.toFloat(); val h = height.toFloat()
            if (w <= 0f || h <= 0f) return
            p.shader = android.graphics.LinearGradient(0f, 0f, w, 0f, rainbow, null, android.graphics.Shader.TileMode.CLAMP)
            canvas.drawRoundRect(0f, 0f, w, h, dp(8).toFloat(), dp(8).toFloat(), p)
            p.shader = null
            val hx = (hsv[0] / 360f).coerceIn(0f, 1f) * w
            canvas.drawLine(hx, 0f, hx, h, bar)
        }
        override fun onTouchEvent(ev: MotionEvent): Boolean {
            if (ev.actionMasked == MotionEvent.ACTION_DOWN) parent?.requestDisallowInterceptTouchEvent(true)
            if (ev.actionMasked == MotionEvent.ACTION_UP || ev.actionMasked == MotionEvent.ACTION_CANCEL) {
                parent?.requestDisallowInterceptTouchEvent(false)
            }
            if (width > 0) {
                hsv[0] = ((ev.x / width.toFloat()).coerceIn(0f, 1f) * 360f) % 360f
                syncUiFromHsv()
            }
            return true
        }
    }
    root.addView(hueBar, LinearLayout.LayoutParams(MATCH_PARENT, dp(30)).apply { bottomMargin = dp(14) })

    hexInput.addTextChangedListener(object : android.text.TextWatcher {
        override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) {}
        override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) {}
        override fun afterTextChanged(s: android.text.Editable?) {
            if (updatingHex) return
            val raw = s?.toString()?.trim().orEmpty()
            if (raw.matches(Regex("^#?[0-9A-Fa-f]{6}$"))) {
                val parsed = try { Color.parseColor(if (raw.startsWith("#")) raw else "#$raw") } catch (_: Exception) { return }
                Color.colorToHSV(parsed, hsv)
                syncUiFromHsv(updateEdit = false)
            }
        }
    })

    val applyBtn = TextView(this).apply {
        text = "APPLY COLOR"
        textSize = 13f
        letterSpacing = 0.06f
        applyTabular(bold = true)
        gravity = Gravity.CENTER
        minimumHeight = dp(46)
        background = pillBox(Palette.withAlpha(Palette.ACCENT, if (Palette.isLight) 38 else 46), Palette.ACCENT, strokeDp = 1)
        setTextColor(Palette.readable(Palette.ACCENT, Palette.SURFACE))
        setOnClickListener {
            dlg.dismiss()
            onApply(curColor)
        }
    }
    root.addView(applyBtn, LinearLayout.LayoutParams(MATCH_PARENT, dp(46)))

    dlg.setContentView(root)
    dlg.window?.findViewById<View>(com.google.android.material.R.id.design_bottom_sheet)
        ?.setBackgroundColor(Color.TRANSPARENT)
    dlg.show()
}

fun Context.makeSwitchRow(
    label: String,
    checked: Boolean,
    onToggle: (Boolean) -> Unit
): LinearLayout {
    val sw = Switch(this).apply {
        isChecked = checked
        styleFlatSwitch(this)
    }
    sw.setOnCheckedChangeListener { _, c ->
        styleFlatSwitch(sw)
        onToggle(c)
    }
    return LinearLayout(this).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        minimumHeight = dp(48)
        setBackgroundColor(Palette.BG)
        setPadding(dp(16), dp(6), dp(16), dp(6))
        setOnClickListener { sw.toggle() }

        addView(TextView(context).apply {
            text = label
            textSize = 14f
            typeface = Typeface.SANS_SERIF
            setTextColor(Palette.TEXT)
        }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { rightMargin = dp(12) })

        addView(sw)
    }
}

fun Context.showChoiceSheet(
    title: String,
    options: Array<String>,
    selectedIdx: Int,
    onPick: (Int) -> Unit
) {
    val dialog = BottomSheetDialog(this)
    val sheet = LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        background = GradientDrawable().apply {
            shape = GradientDrawable.RECTANGLE
            val r = dp(20).toFloat()
            cornerRadii = floatArrayOf(r, r, r, r, 0f, 0f, 0f, 0f)
            setColor(Palette.SURFACE)
            setStroke(dp(1), Palette.HAIRLINE)
        }
        setPadding(0, dp(12), 0, dp(18))
    }

    sheet.addView(TextView(this).apply {
        text = title.uppercase()
        textSize = 11f
        letterSpacing = 0.08f
        typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
        setTextColor(Palette.SECONDARY)
        setPadding(dp(16), dp(6), dp(16), dp(10))
    })
    sheet.addView(makeHairline())

    val scroll = ScrollView(this)
    val list = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
    options.forEachIndexed { idx, opt ->
        val active = idx == selectedIdx
        val row = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            minimumHeight = dp(48)
            setPadding(dp(16), dp(10), dp(16), dp(10))
            setOnClickListener {
                dialog.dismiss()
                if (idx != selectedIdx) onPick(idx)
            }
        }
        row.addView(TextView(this).apply {
            text = opt
            textSize = 14.5f
            applyTabular(bold = active)
            setTextColor(if (active) Palette.ACCENT else Palette.TEXT)
        }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
        if (active) {
            row.addView(TextView(this).apply {
                text = "ACTIVE"
                textSize = 10.5f
                letterSpacing = 0.06f
                applyTabular(bold = true)
                setTextColor(Palette.ACCENT)
            })
        }
        list.addView(row)
        if (idx < options.lastIndex) list.addView(makeHairline())
    }
    scroll.addView(list)
    sheet.addView(scroll, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
    dialog.setContentView(sheet)
    dialog.window?.findViewById<View>(com.google.android.material.R.id.design_bottom_sheet)?.setBackgroundColor(Color.TRANSPARENT)
    dialog.show()
}

fun Context.showRangeSheet(
    title: String,
    currentVal: Int,
    minVal: Int,
    maxVal: Int,
    fmt: (Int) -> String,
    detentVal: Int? = null,
    snapRadius: Int = 0,
    onChange: (Int) -> Unit
) {
    val dialog = BottomSheetDialog(this)
    val sheet = LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        background = GradientDrawable().apply {
            shape = GradientDrawable.RECTANGLE
            val r = dp(20).toFloat()
            cornerRadii = floatArrayOf(r, r, r, r, 0f, 0f, 0f, 0f)
            setColor(Palette.SURFACE)
            setStroke(dp(1), Palette.HAIRLINE)
        }
        setPadding(dp(16), dp(16), dp(16), dp(24))
    }

    val head = LinearLayout(this).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
    }
    head.addView(TextView(this).apply {
        text = title.uppercase()
        textSize = 11f
        letterSpacing = 0.08f
        typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
        setTextColor(Palette.SECONDARY)
    }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))

    val valTv = TextView(this).apply {
        text = fmt(currentVal.coerceIn(minVal, maxVal))
        textSize = 20f
        applyTabular(bold = true)
        setTextColor(Palette.ACCENT)
    }
    head.addView(valTv)
    sheet.addView(head, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(10) })

    val sliderWrap = android.widget.FrameLayout(this)
    val sb = SeekBar(this).apply {
        max = (maxVal - minVal).coerceAtLeast(1)
        progress = (currentVal - minVal).coerceIn(0, max)
        progressTintList = ColorStateList.valueOf(Palette.ACCENT)
        progressBackgroundTintList = ColorStateList.valueOf(Palette.HAIRLINE)
        thumbTintList = ColorStateList.valueOf(Palette.ACCENT)
        minimumHeight = dp(48)
        setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
            override fun onProgressChanged(s: SeekBar?, p: Int, fromUser: Boolean) {
                var v = minVal + p
                if (fromUser && detentVal != null && snapRadius > 0 && kotlin.math.abs(v - detentVal) <= snapRadius) {
                    v = detentVal
                    if (s != null && s.progress != detentVal - minVal) {
                        s.progress = detentVal - minVal
                    }
                }
                valTv.text = fmt(v)
                if (fromUser) onChange(v)
            }
            override fun onStartTrackingTouch(s: SeekBar?) {}
            override fun onStopTrackingTouch(s: SeekBar?) {}
        })
    }
    sliderWrap.addView(sb, android.widget.FrameLayout.LayoutParams(MATCH_PARENT, dp(48)))
    if (detentVal != null && detentVal in minVal..maxVal) {
        val frac = (detentVal - minVal).toFloat() / (maxVal - minVal).coerceAtLeast(1).toFloat()
        val dot = View(this).apply {
            background = GradientDrawable().apply {
                shape = GradientDrawable.OVAL
                setColor(Palette.ACCENT)
            }
        }
        sliderWrap.addView(dot, android.widget.FrameLayout.LayoutParams(dp(6), dp(6)).apply {
            gravity = Gravity.TOP or Gravity.START
            topMargin = dp(4)
        })
        sliderWrap.post {
            val usable = (sb.width - sb.paddingLeft - sb.paddingRight).coerceAtLeast(1)
            val lp = dot.layoutParams as android.widget.FrameLayout.LayoutParams
            lp.leftMargin = (sb.paddingLeft + frac * usable - dp(3)).roundToInt()
            dot.layoutParams = lp
        }
        valTv.setOnClickListener {
            sb.progress = detentVal - minVal
            valTv.text = fmt(detentVal)
            onChange(detentVal)
        }
    }
    sheet.addView(sliderWrap, LinearLayout.LayoutParams(MATCH_PARENT, dp(48)))
    dialog.setContentView(sheet)
    dialog.window?.findViewById<View>(com.google.android.material.R.id.design_bottom_sheet)?.setBackgroundColor(Color.TRANSPARENT)
    dialog.show()
}

fun Context.showNumericInputDialog(
    title: String,
    unit: String,
    currentVal: Float,
    minVal: Float,
    maxVal: Float,
    decimals: Int,
    onApply: (Float) -> Unit
) {
    val wrap = LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        setBackgroundColor(Palette.SURFACE)
        setPadding(dp(20), dp(16), dp(20), dp(8))
    }
    val fmtStr = if (decimals == 0) "%.0f" else "%.${decimals}f"
    val edit = EditText(this).apply {
        inputType = InputType.TYPE_CLASS_NUMBER or
            InputType.TYPE_NUMBER_FLAG_DECIMAL or
            (if (minVal < 0f) InputType.TYPE_NUMBER_FLAG_SIGNED else 0)
        setText(fmtStr.format(currentVal))
        setSelection(text.length)
        setTextColor(Palette.TEXT)
        textSize = 20f
        applyTabular(bold = true)
        background = flatBox(Palette.BG, Palette.HAIRLINE, radiusDp = 4)
        setPadding(dp(12), dp(12), dp(12), dp(12))
    }
    wrap.addView(TextView(this).apply {
        text = "$title (${fmtStr.format(minVal)} .. ${fmtStr.format(maxVal)} $unit)".trim()
        textSize = 11.5f
        applyTabular()
        setTextColor(Palette.SECONDARY)
        setPadding(0, 0, 0, dp(10))
    })
    wrap.addView(edit, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))

    val dlg = AlertDialog.Builder(this)
        .setView(wrap)
        .setPositiveButton("Apply") { _, _ ->
            val parsed = edit.text.toString().replace(',', '.').toFloatOrNull()
            if (parsed != null) onApply(parsed.coerceIn(minVal, maxVal))
        }
        .setNegativeButton("Cancel", null)
        .create()
    dlg.window?.setBackgroundDrawable(flatBox(Palette.SURFACE, Palette.HAIRLINE, radiusDp = 4))
    dlg.show()
    dlg.getButton(AlertDialog.BUTTON_POSITIVE)?.setTextColor(Palette.ACCENT)
    dlg.getButton(AlertDialog.BUTTON_NEGATIVE)?.setTextColor(Palette.SECONDARY)
}

/**
 * Tactile instrument cell: drag horizontally/vertically to scrub smoothly, tap to type exact value.
 */
class ScrubValueCell(
    context: Context,
    labelText: String,
    private val horizontalRow: Boolean = false,
    private val roundedSurface: Boolean = false
) : LinearLayout(context) {
    private val labelTv: TextView
    private val valueTv: TextView
    private val touchSlop = ViewConfiguration.get(context).scaledTouchSlop.toFloat()

    var onScrubDelta: ((deltaPx: Float) -> Unit)? = null
    var onScrubEnd: (() -> Unit)? = null
    var onTap: (() -> Unit)? = null

    private var downX = 0f
    private var downY = 0f
    private var lastX = 0f
    private var lastY = 0f
    private var dragging = false

    init {
        orientation = if (horizontalRow) HORIZONTAL else VERTICAL
        gravity = if (horizontalRow) Gravity.CENTER_VERTICAL else Gravity.CENTER
        if (roundedSurface) {
            background = context.roundedBox(Palette.SURFACE_ALT, Palette.HAIRLINE, radiusDp = 12)
            minimumHeight = context.dp(56)
            setPadding(context.dp(12), context.dp(8), context.dp(12), context.dp(8))
        } else {
            setBackgroundColor(if (horizontalRow) Palette.BG else Palette.SURFACE)
            minimumHeight = if (horizontalRow) context.dp(48) else context.dp(72)
            if (horizontalRow) {
                setPadding(context.dp(16), context.dp(10), context.dp(16), context.dp(10))
            } else {
                setPadding(context.dp(6), context.dp(10), context.dp(6), context.dp(10))
            }
        }

        labelTv = TextView(context).apply {
            text = if (horizontalRow && !roundedSurface) labelText else labelText.uppercase()
            textSize = if (horizontalRow && !roundedSurface) 14f else 10.5f
            if (!horizontalRow || roundedSurface) letterSpacing = 0.08f
            typeface = if (horizontalRow && !roundedSurface) Typeface.SANS_SERIF else Typeface.create("sans-serif-medium", Typeface.NORMAL)
            setTextColor(if (horizontalRow && !roundedSurface) Palette.TEXT else Palette.SECONDARY)
            gravity = if (horizontalRow) Gravity.START else Gravity.CENTER
        }
        valueTv = TextView(context).apply {
            textSize = if (roundedSurface) 16f else if (horizontalRow) 14.5f else 19f
            applyTabular(bold = !horizontalRow || roundedSurface)
            setTextColor(if (horizontalRow && !roundedSurface) Palette.SECONDARY else Palette.TEXT)
            gravity = if (horizontalRow) Gravity.END else Gravity.CENTER
            maxLines = 1
        }
        if (horizontalRow) {
            addView(labelTv, LayoutParams(0, WRAP_CONTENT, 1f))
            addView(valueTv)
        } else {
            addView(labelTv, LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = context.dp(2) })
            addView(valueTv, LayoutParams(MATCH_PARENT, WRAP_CONTENT))
        }
    }

    fun setValue(text: String, highlighted: Boolean = false) {
        valueTv.text = text
        val bg = if (roundedSurface) Palette.SURFACE_ALT else if (horizontalRow) Palette.BG else Palette.SURFACE
        valueTv.setTextColor(
            when {
                dragging || highlighted -> Palette.readable(Palette.ACCENT, bg)
                horizontalRow && !roundedSurface -> Palette.SECONDARY
                else -> Palette.TEXT
            }
        )
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                downX = event.x; downY = event.y
                lastX = event.x; lastY = event.y
                dragging = false
                return true
            }
            MotionEvent.ACTION_MOVE -> {
                val dx = event.x - lastX
                val dy = event.y - lastY
                if (!dragging && hypot(event.x - downX, event.y - downY) > touchSlop) {
                    dragging = true
                    parent?.requestDisallowInterceptTouchEvent(true)
                    valueTv.setTextColor(Palette.ACCENT)
                }
                if (dragging) {
                    val delta = if (abs(dx) >= abs(dy)) dx else -dy
                    onScrubDelta?.invoke(delta)
                    lastX = event.x
                    lastY = event.y
                }
                return true
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                parent?.requestDisallowInterceptTouchEvent(false)
                val wasDragging = dragging
                dragging = false
                valueTv.setTextColor(if (horizontalRow) Palette.SECONDARY else Palette.TEXT)
                if (wasDragging) onScrubEnd?.invoke() else if (event.actionMasked == MotionEvent.ACTION_UP) onTap?.invoke()
                return true
            }
        }
        return super.onTouchEvent(event)
    }
}
