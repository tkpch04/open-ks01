package org.openks01.companion

import android.app.AlertDialog
import android.content.Context
import android.content.res.ColorStateList
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.DashPathEffect
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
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
import kotlin.math.sin

object Palette {
    val BG = Color.parseColor("#000000")
    val SURFACE = Color.parseColor("#141414")
    val HAIRLINE = Color.parseColor("#2A2A2A")
    val TEXT = Color.parseColor("#EDEDED")
    val SECONDARY = Color.parseColor("#8E8E8E")
    val ACCENT = Color.parseColor("#FFB000")
    val MUTED_DIM = Color.parseColor("#4A4A4A")
}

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
    val peqEnabled: Boolean
)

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
    sw.trackTintList = ColorStateList.valueOf(if (sw.isChecked) Color.parseColor("#4D3500") else Palette.HAIRLINE)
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
            val r = dp(4).toFloat()
            cornerRadii = floatArrayOf(r, r, r, r, 0f, 0f, 0f, 0f)
            setColor(Palette.SURFACE)
            setStroke(dp(1), Palette.HAIRLINE)
        }
        setPadding(0, dp(10), 0, dp(16))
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
    onChange: (Int) -> Unit
) {
    val dialog = BottomSheetDialog(this)
    val sheet = LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        background = GradientDrawable().apply {
            shape = GradientDrawable.RECTANGLE
            val r = dp(4).toFloat()
            cornerRadii = floatArrayOf(r, r, r, r, 0f, 0f, 0f, 0f)
            setColor(Palette.SURFACE)
            setStroke(dp(1), Palette.HAIRLINE)
        }
        setPadding(dp(16), dp(14), dp(16), dp(22))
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
    sheet.addView(head, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(14) })

    val sb = SeekBar(this).apply {
        max = (maxVal - minVal).coerceAtLeast(1)
        progress = (currentVal - minVal).coerceIn(0, max)
        progressTintList = ColorStateList.valueOf(Palette.ACCENT)
        progressBackgroundTintList = ColorStateList.valueOf(Palette.HAIRLINE)
        thumbTintList = ColorStateList.valueOf(Palette.ACCENT)
        minimumHeight = dp(48)
        setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
            override fun onProgressChanged(s: SeekBar?, p: Int, fromUser: Boolean) {
                val v = minVal + p
                valTv.text = fmt(v)
                if (fromUser) onChange(v)
            }
            override fun onStartTrackingTouch(s: SeekBar?) {}
            override fun onStopTrackingTouch(s: SeekBar?) {}
        })
    }
    sheet.addView(sb, LinearLayout.LayoutParams(MATCH_PARENT, dp(48)))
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
    private val labelText: String,
    private val horizontalRow: Boolean = false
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
        setBackgroundColor(if (horizontalRow) Palette.BG else Palette.SURFACE)
        minimumHeight = if (horizontalRow) context.dp(48) else context.dp(72)
        if (horizontalRow) {
            setPadding(context.dp(16), context.dp(10), context.dp(16), context.dp(10))
        } else {
            setPadding(context.dp(6), context.dp(10), context.dp(6), context.dp(10))
        }

        labelTv = TextView(context).apply {
            text = if (horizontalRow) labelText else labelText.uppercase()
            textSize = if (horizontalRow) 14f else 10.5f
            if (!horizontalRow) letterSpacing = 0.08f
            typeface = if (horizontalRow) Typeface.SANS_SERIF else Typeface.create("sans-serif-medium", Typeface.NORMAL)
            setTextColor(if (horizontalRow) Palette.TEXT else Palette.SECONDARY)
            gravity = if (horizontalRow) Gravity.START else Gravity.CENTER
        }
        valueTv = TextView(context).apply {
            textSize = if (horizontalRow) 14.5f else 19f
            applyTabular(bold = !horizontalRow)
            setTextColor(if (horizontalRow) Palette.SECONDARY else Palette.TEXT)
            gravity = if (horizontalRow) Gravity.END else Gravity.CENTER
            maxLines = 1
        }
        if (horizontalRow) {
            addView(labelTv, LayoutParams(0, WRAP_CONTENT, 1f))
            addView(valueTv)
        } else {
            addView(labelTv, LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = context.dp(3) })
            addView(valueTv, LayoutParams(MATCH_PARENT, WRAP_CONTENT))
        }
    }

    fun setValue(text: String, highlighted: Boolean = false) {
        valueTv.text = text
        valueTv.setTextColor(
            when {
                dragging || highlighted -> Palette.ACCENT
                horizontalRow -> Palette.SECONDARY
                else -> Palette.TEXT
            }
        )
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                downX = event.x
                downY = event.y
                lastX = event.x
                lastY = event.y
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
                    // Horizontal drag right = +, vertical drag up = +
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
                if (wasDragging) {
                    onScrubEnd?.invoke()
                } else if (event.actionMasked == MotionEvent.ACTION_UP) {
                    onTap?.invoke()
                }
                return true
            }
        }
        return super.onTouchEvent(event)
    }
}

/**
 * Monochrome 128x32 hardware OLED preview tile.
 * Uses live device state (rate, volume, preset, temp, PEQ curve).
 * For VU / 16-Band / Scope (no live audio stream over HID), renders a clearly static reference illustration.
 */
class OledPreviewTile(
    context: Context,
    private val modeIndex: Int,
    private val title: String
) : LinearLayout(context) {
    private val canvasView: PreviewCanvas
    private val titleTv: TextView
    private var isSelectedMode = false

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
        isSelectedMode = selected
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
            val bitTag = if (s.isDsd) "1B" else "32B"
            val volStr = if (s.isMuted) "MUTE" else "${s.volPct}%"
            val tempStr = if (s.tempC > 0) "${s.tempC}\u00B0C" else bitTag

            fgPaint.typeface = Typeface.MONOSPACE
            dimPaint.typeface = Typeface.MONOSPACE

            when (mode) {
                0 -> { // Dashboard: live 2x rate + vol + static mini VU lines + preset/filter/temp
                    fgPaint.textSize = h * 0.42f
                    fgPaint.textAlign = Paint.Align.LEFT
                    canvas.drawText(rate, w * 0.03f, h * 0.44f, fgPaint)
                    fgPaint.textAlign = Paint.Align.RIGHT
                    canvas.drawText(volStr, w * 0.97f, h * 0.44f, fgPaint)
                    // Static mini L/R bar tracks
                    dimPaint.style = Paint.Style.FILL
                    canvas.drawRect(w * 0.03f, h * 0.54f, w * 0.56f, h * 0.60f, dimPaint)
                    canvas.drawRect(w * 0.03f, h * 0.64f, w * 0.48f, h * 0.70f, dimPaint)
                    fgPaint.textSize = h * 0.24f
                    fgPaint.textAlign = Paint.Align.LEFT
                    val bot = "${s.presetName.take(8).uppercase()} ${s.filterShort}"
                    canvas.drawText(bot, w * 0.03f, h * 0.94f, fgPaint)
                    fgPaint.textAlign = Paint.Align.RIGHT
                    canvas.drawText(tempStr, w * 0.97f, h * 0.94f, fgPaint)
                }
                1 -> { // Stereo VU (live header + clearly static reference bars)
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
                        val pL = if (i < 9) fgPaint else dimPaint
                        val pR = if (i < 8) fgPaint else dimPaint
                        canvas.drawRect(x0, h * 0.36f, x0 + sw * 0.7f, h * 0.52f, pL)
                        canvas.drawRect(x0, h * 0.60f, x0 + sw * 0.7f, h * 0.76f, pR)
                    }
                    dimPaint.textSize = h * 0.18f
                    canvas.drawText("-36   -18   -6   0DB", w * 0.14f, h * 0.96f, dimPaint)
                }
                2 -> { // 16-Band Spectrum (live header + clearly static reference spectrum)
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
                        val bh = heights[i] * maxH
                        canvas.drawRect(x0, base - bh, x0 + bw * 0.68f, base, fgPaint)
                    }
                }
                3 -> { // PEQ Curve (100% live from actual bands + preamp + peqEnabled!)
                    fgPaint.textSize = h * 0.24f
                    fgPaint.textAlign = Paint.Align.LEFT
                    canvas.drawText(s.presetName.take(10).uppercase(), w * 0.03f, h * 0.24f, fgPaint)
                    fgPaint.textAlign = Paint.Align.RIGHT
                    canvas.drawText(if (s.peqEnabled) "EQ ON" else "BYPASS", w * 0.97f, h * 0.24f, fgPaint)
                    val midY = h * 0.62f
                    canvas.drawLine(0f, midY, w, midY, dashPaint)
                    curvePath.reset()
                    val steps = 40
                    for (i in 0..steps) {
                        val norm = i.toFloat() / steps
                        val f = PeqDefaults.normToFreq(norm).toDouble()
                        val db = PeqDefaults.totalResponseDb(s.bands, s.preampDb, s.peqEnabled, f).coerceIn(-12.0, 12.0)
                        val x = norm * w
                        val y = midY - (db.toFloat() / 12f) * (h * 0.34f)
                        if (i == 0) curvePath.moveTo(x, y) else curvePath.lineTo(x, y)
                    }
                    strokePaint.color = if (s.peqEnabled) Palette.TEXT else Color.parseColor("#6E6E6E")
                    canvas.drawPath(curvePath, strokePaint)
                }
                4 -> { // Oscilloscope (live header + clearly static sine reference)
                    fgPaint.textSize = h * 0.24f
                    fgPaint.textAlign = Paint.Align.LEFT
                    canvas.drawText("$modeTag $rate", w * 0.03f, h * 0.24f, fgPaint)
                    fgPaint.textAlign = Paint.Align.RIGHT
                    canvas.drawText(volStr, w * 0.97f, h * 0.24f, fgPaint)
                    val midY = h * 0.63f
                    canvas.drawLine(0f, midY, w, midY, dashPaint)
                    curvePath.reset()
                    val steps = 48
                    for (i in 0..steps) {
                        val t = i.toFloat() / steps
                        val x = t * w
                        val y = midY - sin(t * Math.PI * 4.0).toFloat() * (h * 0.26f)
                        if (i == 0) curvePath.moveTo(x, y) else curvePath.lineTo(x, y)
                    }
                    strokePaint.color = Palette.TEXT
                    canvas.drawPath(curvePath, strokePaint)
                }
                else -> { // Minimal Rate (live giant centered rate + mode/vol)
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
