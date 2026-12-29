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
    val BG = Color.parseColor("#000000")
    val SURFACE = Color.parseColor("#141414")
    val HAIRLINE = Color.parseColor("#2A2A2A")
    val TEXT = Color.parseColor("#EDEDED")
    val SECONDARY = Color.parseColor("#8E8E8E")
    val ACCENT = Color.parseColor("#FFB000")
    val MUTED_DIM = Color.parseColor("#4A4A4A")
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
    labelText: String,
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
