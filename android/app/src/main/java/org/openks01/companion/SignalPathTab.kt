// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
package org.openks01.companion

import android.animation.ValueAnimator
import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.DashPathEffect
import android.graphics.Paint
import android.graphics.Path
import android.graphics.PathMeasure
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.provider.Settings
import android.view.Gravity
import android.view.HapticFeedbackConstants
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.animation.LinearInterpolator
import android.widget.LinearLayout
import android.widget.TextView
import android.widget.Toast
import androidx.appcompat.app.AlertDialog
import com.google.android.material.bottomsheet.BottomSheetDialog
import kotlin.math.abs
import kotlin.math.roundToInt

/** Shared flow animation. Runs only while the tab is visible, the stream counter advances and motion is allowed. */
internal object SpAnim {
    private var animator: ValueAnimator? = null
    var phase = 0f
    val rails = ArrayList<SpRailView>()

    fun stop() {
        animator?.cancel()
        animator = null
        rails.clear()
    }

    fun start() {
        if (animator != null) return
        animator = ValueAnimator.ofFloat(0f, 1f).apply {
            duration = 1800L
            repeatCount = ValueAnimator.INFINITE
            interpolator = LinearInterpolator()
            addUpdateListener {
                phase = it.animatedValue as Float
                for (r in rails) r.invalidate()
            }
            start()
        }
    }
}

/** Track segment drawn beside one station. A bypassed station keeps its place; the track arcs around it. */
internal class SpRailView(
    context: Context,
    private val bypassed: Boolean,
    private val first: Boolean,
    private val last: Boolean,
    private val live: Boolean,
    private val flowing: Boolean
) : View(context) {
    private val d = resources.displayMetrics.density
    private val track = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeWidth = 3f * d
    }
    private val stub = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = 2f * d
        pathEffect = DashPathEffect(floatArrayOf(3f * d, 4f * d), 0f)
    }
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.FILL }
    private val path = Path()

    override fun onDraw(canvas: Canvas) {
        val w = width.toFloat()
        val h = height.toFloat()
        if (w <= 0f || h <= 0f) return
        val cx = w * 0.38f
        val top = if (first) h * 0.5f else 0f
        val bottom = if (last) h * 0.5f else h
        val col = if (live) Palette.withAlpha(Palette.ACCENT, 215) else Palette.MUTED_DIM
        track.color = col
        path.reset()
        if (bypassed && h > 70f * d) {
            stub.color = Palette.withAlpha(Palette.SECONDARY, 120)
            canvas.drawLine(cx, 14f * d, cx, h - 14f * d, stub)
            path.moveTo(cx, 0f)
            path.lineTo(cx, 8f * d)
            path.cubicTo(cx, 24f * d, cx + 16f * d, 16f * d, cx + 16f * d, 32f * d)
            path.lineTo(cx + 16f * d, h - 32f * d)
            path.cubicTo(cx + 16f * d, h - 16f * d, cx, h - 24f * d, cx, h - 8f * d)
            path.lineTo(cx, h)
        } else {
            path.moveTo(cx, top)
            path.lineTo(cx, bottom)
        }
        canvas.drawPath(path, track)

        if (!last) {
            fill.color = col
            val tip = h - 2f * d
            val tri = Path().apply {
                moveTo(cx - 4.5f * d, tip - 8f * d)
                lineTo(cx + 4.5f * d, tip - 8f * d)
                lineTo(cx, tip)
                close()
            }
            canvas.drawPath(tri, fill)
        }

        if (flowing && live) {
            val pm = PathMeasure(path, false)
            val len = pm.length
            val spacing = 24f * d
            val pos = FloatArray(2)
            fill.color = Palette.TEXT
            var dist = SpAnim.phase * spacing
            while (dist < len - 10f * d) {
                if (dist > 4f * d) {
                    pm.getPosTan(dist, pos, null)
                    canvas.drawCircle(pos[0], pos[1], 2.1f * d, fill)
                }
                dist += spacing
            }
        }
    }
}

private class Throttle(private val ms: Long) {
    private var last = 0L
    fun run(force: Boolean, f: () -> Unit) {
        val n = System.currentTimeMillis()
        if (force || n - last >= ms) {
            last = n
            f()
        }
    }
}

private data class SpCard(
    val station: Station,
    val title: String,
    val value: String,
    val sub: String,
    val switchOn: Boolean? = null,
    val bypassed: Boolean = false,
    val tag: String? = null,
    val tappable: Boolean = true
)

private fun MainActivity.reducedMotion(): Boolean =
    Settings.Global.getFloat(contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f

private fun MainActivity.activeBandInfo(): Pair<Int, Boolean> {
    var active = 0
    var lr = false
    for (b in slots[activeSlot].bands.take(visibleBands.coerceIn(1, PeqDefaults.NUM_BANDS))) {
        val a = when (b.type) {
            BandType.BYPASS -> false
            BandType.LOW_PASS, BandType.HIGH_PASS -> true
            else -> abs(b.gainDb) >= 0.05f
        }
        if (a) {
            active++
            if (b.ch != 0) lr = true
        }
    }
    return active to lr
}

private fun MainActivity.spFlags(): PathFlags {
    val s = slots[activeSlot]
    return evaluatePathFlags(
        liveIsDsd && hid.isConnected, peqEnabled, s.preampDb, s.balanceDb, s.autoHeadroom,
        s.softClip, s.crossfeed, stereoWidthPct, loudnessPct, activeBandInfo().first
    )
}

private fun MainActivity.spSignatureNow(): String {
    val s = slots[activeSlot]
    val bands = s.bands.take(visibleBands).joinToString(",") { "${it.type.id}:${it.gainDb}:${it.ch}" }
    return listOf(
        hid.isConnected, liveIsDsd, liveSampleRateHz, liveStreaming, liveUnderruns, liveTempC,
        liveThermalFlags, liveLevelValid, liveLevelDsd, (livePeakL * 64f).toInt(), (livePeakR * 64f).toInt(),
        peqEnabled, s.preampDb, s.balanceDb, s.autoHeadroom, s.softClip, s.crossfeed,
        stereoWidthPct, loudnessPct, hwVolPct, hwMuted, dacFilter, dpllBw, activeSlot, visibleBands, bands
    ).joinToString("|")
}

internal fun MainActivity.refreshSignalPathIfChanged() {
    if (spSignatureNow() != spSignature) renderCurrentTab()
}

private fun MainActivity.buildCards(flags: PathFlags): List<SpCard> {
    val s = slots[activeSlot]
    val connected = hid.isConnected
    val (active, lr) = activeBandInfo()
    val dsd = flags.mode == PathMode.DSD_DIRECT
    val thermal = when {
        (liveThermalFlags and 0x02) != 0 -> " - THERMAL MUTE"
        (liveThermalFlags and 0x01) != 0 -> " - thermal warning"
        (liveThermalFlags and 0x04) != 0 -> " - sensor error"
        else -> ""
    }
    val widthSub = when {
        dsd -> "DSD direct"
        stereoWidthPct == 100 -> "Off (1:1 stereo)"
        stereoWidthPct < 100 -> "Narrower"
        else -> "Wider"
    }
    return listOf(
        SpCard(Station.SOURCE, "Source", "Android audio", "Format unknown", tappable = false),
        SpCard(
            Station.USB, "USB",
            if (connected) fmtRate(liveSampleRateHz) else "unknown",
            when {
                !connected -> "unknown"
                liveLevelValid && liveLevelDsd -> "DSD - no meter"
                liveLevelValid -> {
                    val lDb = if (livePeakL > 1e-4f) "%.0f".format(20.0 * kotlin.math.log10(livePeakL.toDouble())) else "-inf"
                    val rDb = if (livePeakR > 1e-4f) "%.0f".format(20.0 * kotlin.math.log10(livePeakR.toDouble())) else "-inf"
                    "USB input (before DSP): L $lDb / R $rDb dB"
                }
                liveIsDsd -> "DSD"
                else -> "PCM"
            }
        ),
        SpCard(
            Station.WIDTH, "Stereo Width", "$stereoWidthPct%", widthSub,
            switchOn = stereoWidthPct != 100, bypassed = flags.isBypassed(Station.WIDTH),
            tag = if (!flags.isBypassed(Station.WIDTH)) "L/R mix" else null
        ),
        SpCard(
            Station.PREAMP_BAL, "Preamp + Bal", "%+.1f dB".format(s.preampDb),
            "Bal %+.1f dB".format(s.balanceDb) + if (s.autoHeadroom) " - Auto-HR" else "",
            switchOn = peqEnabled, bypassed = flags.isBypassed(Station.PREAMP_BAL),
            tag = if (!flags.isBypassed(Station.PREAMP_BAL) && abs(s.balanceDb) >= 0.05f) "L/R split" else null
        ),
        SpCard(
            Station.PEQ, "Parametric EQ", if (peqEnabled) "$active bands" else "Off",
            shortSlotNames[activeSlot.coerceIn(0, shortSlotNames.lastIndex)],
            switchOn = peqEnabled, bypassed = flags.isBypassed(Station.PEQ),
            tag = if (!flags.isBypassed(Station.PEQ) && lr) "L/R bands" else null
        ),
        SpCard(
            Station.LOUDNESS, "Loudness", if (loudnessPct == 0) "Off" else "$loudnessPct%", "ISO 226",
            switchOn = loudnessPct > 0, bypassed = flags.isBypassed(Station.LOUDNESS)
        ),
        SpCard(
            Station.CROSSFEED, "Crossfeed", XF_FULL_LABELS.getOrElse(s.crossfeed) { "Off" },
            if (s.crossfeed > 0 && !dsd) "700 Hz L/R" else "Bypassed",
            switchOn = s.crossfeed > 0, bypassed = flags.isBypassed(Station.CROSSFEED),
            tag = if (!flags.isBypassed(Station.CROSSFEED)) "L/R mix" else null
        ),
        SpCard(
            Station.SOFT_CLIP, "Soft Clip", if (flags.isBypassed(Station.SOFT_CLIP)) "Off" else "On",
            "Limiter, end of DSP", switchOn = s.softClip, bypassed = flags.isBypassed(Station.SOFT_CLIP)
        ),
        SpCard(
            Station.DAC, "ES9038Q2M DAC",
            if (connected) filterNames.getOrElse(dacFilter) { "unknown" } else "unknown",
            if (connected) "DPLL $dpllBw" else "unknown"
        ),
        SpCard(
            Station.OUTPUT, "Output",
            if (!connected) "unknown" else if (hwMuted) "Muted" else "Vol $hwVolPct%",
            if (!connected) "unknown" else if (liveTempC > 0) "${liveTempC} C$thermal" else "Temp unknown$thermal",
            tappable = true
        )
    )
}

internal fun MainActivity.renderSignalPathTab() {
    tabContent.setPadding(dp(12), dp(10), dp(12), dp(16))
    val connected = hid.isConnected
    val flags = spFlags()
    val dsd = flags.mode == PathMode.DSD_DIRECT
    val streaming = connected && liveStreaming == true
    val flowing = streaming && !reducedMotion()
    spSignature = spSignatureNow()

    if (!connected) {
        val warn = Color.parseColor("#E05263")
        tabContent.addView(TextView(this).apply {
            text = "Offline - tap to connect. Values are last known; nothing here is live."
            textSize = 12.5f
            setTextColor(Palette.readable(warn, Palette.SURFACE))
            background = roundedBox(Palette.withAlpha(warn, 28), warn, radiusDp = 12)
            minimumHeight = dp(48)
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(14), dp(8), dp(14), dp(8))
            setOnClickListener { performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK); connectAsync(requestPermission = true) }
        }, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(10) })
    }

    // Status card
    val modeText = when (flags.mode) {
        PathMode.DSD_DIRECT -> "DSD direct"
        PathMode.DSP_BYPASS -> "DSP bypass"
        PathMode.DSP_ACTIVE -> "DSP active"
    }
    val streamText = when {
        !connected -> "Stream: unknown"
        liveStreaming == null -> "Stream: unknown"
        liveStreaming == true -> "Stream: active"
        else -> "Stream: idle"
    }
    val tempText = if (connected && liveTempC > 0) "Temp: $liveTempC C" else "Temp: unknown"
    val urText = if (connected && liveUnderruns != null) "Underruns: $liveUnderruns" else "Underruns: unknown"
    val statusCard = LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        background = roundedBox(Palette.SURFACE, Palette.HAIRLINE, radiusDp = 16)
        setPadding(dp(14), dp(12), dp(14), dp(12))
    }
    statusCard.addView(TextView(this).apply {
        text = if (connected) modeText else "$modeText (last known)"
        textSize = 16f
        applyTabular(bold = true)
        setTextColor(if (connected) Palette.readable(Palette.ACCENT, Palette.SURFACE) else Palette.SECONDARY)
    })
    statusCard.addView(TextView(this).apply {
        text = "$streamText   $tempText   $urText"
        textSize = 12.5f
        applyTabular()
        setTextColor(Palette.SECONDARY)
        setPadding(0, dp(4), 0, 0)
    })
    tabContent.addView(statusCard, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(10) })

    val cards = buildCards(flags)
    cards.forEachIndexed { idx, c ->
        val gap = if (idx == cards.lastIndex) 0 else dp(8)
        val row = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
        }
        val rail = SpRailView(this, c.bypassed, idx == 0, idx == cards.lastIndex, connected, flowing)
        SpAnim.rails.add(rail)
        row.addView(rail, LinearLayout.LayoutParams(dp(34), MATCH_PARENT))
        row.addView(
            makeStationCard(c, connected, dsd),
            LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { bottomMargin = gap }
        )
        tabContent.addView(row, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
    }
    if (flowing) SpAnim.start()
}

private fun MainActivity.makeStationCard(c: SpCard, connected: Boolean, dsd: Boolean): LinearLayout {
    val dim = !connected || c.bypassed
    val card = LinearLayout(this).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        background = roundedBox(Palette.SURFACE, Palette.HAIRLINE, radiusDp = 16)
        minimumHeight = dp(72)
        setPadding(dp(14), dp(8), dp(8), dp(8))
        alpha = if (!connected) 0.55f else if (c.bypassed) 0.6f else 1f
    }
    val left = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
    left.addView(TextView(this).apply {
        text = c.title.uppercase()
        textSize = 10.5f
        letterSpacing = 0.08f
        typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
        setTextColor(Palette.SECONDARY)
    })
    left.addView(TextView(this).apply {
        text = c.value
        textSize = 18f
        applyTabular(bold = true)
        setTextColor(if (dim) Palette.SECONDARY else Palette.TEXT)
        maxLines = 1
    })
    left.addView(TextView(this).apply {
        text = c.sub
        textSize = 12f
        applyTabular()
        setTextColor(Palette.SECONDARY)
        maxLines = 1
    })
    card.addView(left, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))

    if (c.tag != null) {
        card.addView(TextView(this).apply {
            text = c.tag
            textSize = 11f
            applyTabular(bold = true)
            setTextColor(Palette.readable(Palette.ACCENT, Palette.SURFACE_ALT))
            background = pillBox(Palette.SURFACE_ALT, Palette.HAIRLINE, strokeDp = 1)
            setPadding(dp(8), dp(3), dp(8), dp(3))
        }, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { rightMargin = dp(8) })
    }

    val on = c.switchOn
    if (on != null) {
        val enabled = connected && !dsd
        card.addView(TextView(this).apply {
            text = if (on) "ON" else "OFF"
            textSize = 12f
            letterSpacing = 0.05f
            applyTabular(bold = on)
            gravity = Gravity.CENTER
            minWidth = dp(64)
            minimumHeight = dp(48)
            background = if (on) {
                pillBox(Palette.withAlpha(Palette.ACCENT, if (Palette.isLight) 38 else 46), Palette.ACCENT, strokeDp = 1)
            } else {
                pillBox(Palette.SURFACE_ALT, Palette.HAIRLINE, strokeDp = 1)
            }
            setTextColor(if (on) Palette.readable(Palette.ACCENT, Palette.SURFACE) else Palette.SECONDARY)
            alpha = if (enabled) 1f else 0.5f
            setOnClickListener {
                performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
                when {
                    !connected -> Toast.makeText(context, "Offline - connect KS01 first", Toast.LENGTH_SHORT).show()
                    dsd -> Toast.makeText(context, "DSD direct: all DSP is bypassed", Toast.LENGTH_SHORT).show()
                    else -> spToggle(c.station)
                }
            }
        }, LinearLayout.LayoutParams(WRAP_CONTENT, dp(48)))
    }

    if (c.tappable) {
        card.setOnClickListener {
            card.performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
            if (!connected) {
                Toast.makeText(this, "Offline - connect KS01 to edit", Toast.LENGTH_SHORT).show()
            } else {
                openStationSheet(c.station)
            }
        }
    }
    return card
}

private fun MainActivity.spToggle(st: Station) {
    when (st) {
        Station.WIDTH -> {
            val prev = spLastWidth
            if (stereoWidthPct != 100) {
                spLastWidth = stereoWidthPct
                stereoWidthPct = 100
                sendExtDspAsync()
            } else if (prev != null && prev != 100) {
                stereoWidthPct = prev
                sendExtDspAsync()
            } else {
                openStationSheet(Station.WIDTH)
                return
            }
        }
        Station.LOUDNESS -> {
            val prev = spLastLoud
            if (loudnessPct > 0) {
                spLastLoud = loudnessPct
                loudnessPct = 0
                sendExtDspAsync()
            } else if (prev != null && prev > 0) {
                loudnessPct = prev
                sendExtDspAsync()
            } else {
                openStationSheet(Station.LOUDNESS)
                return
            }
        }
        Station.CROSSFEED -> {
            val prev = spLastXfeed
            val cur = slots[activeSlot].crossfeed
            if (cur > 0) {
                spLastXfeed = cur
                ensureEditableSlot()
                slots[activeSlot].crossfeed = 0
                sendPreampAsync()
            } else if (prev != null && prev > 0) {
                ensureEditableSlot()
                slots[activeSlot].crossfeed = prev
                sendPreampAsync()
            } else {
                openStationSheet(Station.CROSSFEED)
                return
            }
        }
        Station.SOFT_CLIP -> {
            ensureEditableSlot()
            slots[activeSlot].softClip = !slots[activeSlot].softClip
            sendPreampAsync()
        }
        Station.PEQ, Station.PREAMP_BAL -> {
            togglePeqGuarded { renderCurrentTab() }
            return
        }
        else -> return
    }
    renderCurrentTab()
}

/** Same PEQ rules as the EQ tab: turning on is free, turning off asks when the level would rise 1.5 dB or more. */
private fun MainActivity.togglePeqGuarded(done: () -> Unit) {
    if (!peqEnabled) {
        peqEnabled = true
        sendPreampAsync()
        done()
        return
    }
    val cur = slots[activeSlot]
    val trim = if (hid.isConnected) lastAutoTrimDb else null
    val reason = peqOffConfirmReason(cur.preampDb, cur.autoHeadroom, trim)
    val apply = {
        peqEnabled = false
        sendPreampAsync()
        done()
    }
    if (reason != null) {
        AlertDialog.Builder(this, android.R.style.Theme_DeviceDefault_Dialog_Alert)
            .setTitle("Turn PEQ Off?")
            .setMessage("Warning: $reason")
            .setPositiveButton("Confirm PEQ Off") { _, _ -> apply() }
            .setNegativeButton("Cancel", null)
            .show()
    } else {
        apply()
    }
}

// ---------------------------------------------------------------- editor sheets

private fun MainActivity.showStationSheet(
    title: String,
    subtitle: String?,
    build: (LinearLayout, BottomSheetDialog) -> Unit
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
    sheet.addView(TextView(this).apply {
        text = title.uppercase()
        textSize = 11f
        letterSpacing = 0.08f
        typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
        setTextColor(Palette.SECONDARY)
    })
    if (subtitle != null) {
        sheet.addView(TextView(this).apply {
            text = subtitle
            textSize = 12.5f
            setTextColor(Palette.SECONDARY)
            setPadding(0, dp(4), 0, 0)
        })
    }
    val body = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
    sheet.addView(body, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = dp(10) })
    build(body, dialog)
    dialog.setContentView(sheet)
    dialog.window?.findViewById<View>(com.google.android.material.R.id.design_bottom_sheet)
        ?.setBackgroundColor(Color.TRANSPARENT)
    dialog.setOnDismissListener { if (currentTab == 1) renderCurrentTab() }
    dialog.show()
}

private fun MainActivity.sheetKnob(
    label: String,
    unit: String,
    norm: Float,
    bipolar: Boolean,
    detent: Float?,
    fmt: (Float) -> String,
    onChange: (Float, Boolean) -> Unit
): RotaryKnobView {
    val k = RotaryKnobView(this)
    k.label = label
    k.unitText = unit
    k.bipolar = bipolar
    k.detentNorm = detent
    k.normalized = norm
    k.valueText = fmt(norm)
    k.onNormalizedChange = { n, fin ->
        k.valueText = fmt(n)
        k.invalidate()
        onChange(n, fin)
    }
    return k
}

private fun RotaryKnobView.setTo(norm: Float, text: String) {
    normalized = norm
    valueText = text
    invalidate()
}

private fun MainActivity.sheetPill(label: String, selected: Boolean, onClick: () -> Unit): TextView =
    TextView(this).apply {
        text = label
        textSize = 12f
        applyTabular(bold = selected)
        gravity = Gravity.CENTER
        minimumHeight = dp(48)
        background = if (selected) {
            pillBox(Palette.withAlpha(Palette.ACCENT, if (Palette.isLight) 34 else 40), Palette.ACCENT, strokeDp = 1)
        } else {
            pillBox(Palette.SURFACE_ALT, Palette.HAIRLINE, strokeDp = 1)
        }
        setTextColor(if (selected) Palette.readable(Palette.ACCENT, Palette.SURFACE) else Palette.TEXT)
        setOnClickListener {
            performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
            onClick()
        }
    }

private fun MainActivity.sheetNote(text: String): TextView = TextView(this).apply {
    this.text = text
    textSize = 13f
    setTextColor(Palette.SECONDARY)
    setPadding(0, dp(4), 0, dp(4))
}

private fun MainActivity.openStationSheet(st: Station) {
    when (st) {
        Station.WIDTH -> showStationSheet("Stereo Width", "0% mono, 100% normal (off), 200% wide") { body, dlg ->
            val th = Throttle(40)
            val k = sheetKnob("Width", "%", stereoWidthPct / 200f, true, 0.5f, { "${(it * 200f).roundToInt()}%" }) { n, fin ->
                stereoWidthPct = (n * 200f).roundToInt().coerceIn(0, 200)
                th.run(fin) { sendExtDspAsync() }
            }
            val row = LinearLayout(this).apply { gravity = Gravity.CENTER }
            row.addView(k, LinearLayout.LayoutParams(dp(150), dp(128)))
            body.addView(row)
            val setPct = { v: Int ->
                stereoWidthPct = v.coerceIn(0, 200)
                k.setTo(stereoWidthPct / 200f, "$stereoWidthPct%")
                sendExtDspAsync()
            }
            k.onTap = {
                showNumericInputDialog("Stereo Width", "%", stereoWidthPct.toFloat(), 0f, 200f, 0) { setPct(it.roundToInt()) }
            }
            k.onDoubleTap = { setPct(100) }
            body.addView(sheetPill("Reset to 100% (off)", stereoWidthPct == 100) { setPct(100) },
                LinearLayout.LayoutParams(MATCH_PARENT, dp(48)))
        }

        Station.LOUDNESS -> showStationSheet("ISO 226 Loudness", "0% is off") { body, _ ->
            val th = Throttle(40)
            val k = sheetKnob("Loudness", "%", loudnessPct / 100f, false, null, { "${(it * 100f).roundToInt()}%" }) { n, fin ->
                loudnessPct = (n * 100f).roundToInt().coerceIn(0, 100)
                th.run(fin) { sendExtDspAsync() }
            }
            val row = LinearLayout(this).apply { gravity = Gravity.CENTER }
            row.addView(k, LinearLayout.LayoutParams(dp(150), dp(128)))
            body.addView(row)
            val setPct = { v: Int ->
                loudnessPct = v.coerceIn(0, 100)
                k.setTo(loudnessPct / 100f, "$loudnessPct%")
                sendExtDspAsync()
            }
            k.onTap = {
                showNumericInputDialog("Loudness", "%", loudnessPct.toFloat(), 0f, 100f, 0) { setPct(it.roundToInt()) }
            }
            k.onDoubleTap = { setPct(0) }
            body.addView(sheetPill("Reset to 0% (off)", loudnessPct == 0) { setPct(0) },
                LinearLayout.LayoutParams(MATCH_PARENT, dp(48)))
        }

        Station.CROSSFEED -> showStationSheet("Crossfeed", "Headphone crossfeed level") { body, dlg ->
            val cur = slots[activeSlot].crossfeed
            XF_FULL_LABELS.forEachIndexed { i, label ->
                body.addView(sheetPill(label, i == cur) {
                    ensureEditableSlot()
                    slots[activeSlot].crossfeed = i
                    sendPreampAsync()
                    dlg.dismiss()
                }, LinearLayout.LayoutParams(MATCH_PARENT, dp(48)).apply { bottomMargin = dp(6) })
            }
        }

        Station.SOFT_CLIP -> showStationSheet("Soft Clip", "Limiter at the end of the DSP chain") { body, dlg ->
            val on = slots[activeSlot].softClip
            body.addView(sheetNote("Only active while PEQ or Loudness is on."))
            body.addView(sheetPill(if (on) "Soft Clip ON - tap to turn off" else "Soft Clip OFF - tap to turn on", on) {
                ensureEditableSlot()
                slots[activeSlot].softClip = !slots[activeSlot].softClip
                sendPreampAsync()
                dlg.dismiss()
            }, LinearLayout.LayoutParams(MATCH_PARENT, dp(48)))
        }

        Station.PREAMP_BAL -> showStationSheet("Preamp + Balance", "Shares the PEQ On switch") { body, dlg ->
            val s = slots[activeSlot]
            val th = Throttle(40)
            val preFrom = { n: Float -> (((n * 21f - 15f) * 10f).roundToInt() / 10f).coerceIn(-15f, 6f) }
            val preK = sheetKnob("Preamp", "dB", (s.preampDb + 15f) / 21f, false, 15f / 21f, { "%+.1f".format(preFrom(it)) }) { n, fin ->
                ensureEditableSlot()
                slots[activeSlot].preampDb = preFrom(n)
                th.run(fin) { sendPreampAsync() }
            }
            val balFrom = { n: Float -> (((n * 60f - 30f) * 2f).roundToInt() / 2f).coerceIn(-30f, 30f) }
            val balK = sheetKnob("Balance", "dB", (s.balanceDb + 30f) / 60f, true, 0.5f, { "%+.1f".format(balFrom(it)) }) { n, fin ->
                ensureEditableSlot()
                slots[activeSlot].balanceDb = balFrom(n)
                th.run(fin) { sendPreampAsync() }
            }
            val row = LinearLayout(this).apply { gravity = Gravity.CENTER }
            row.addView(preK, LinearLayout.LayoutParams(0, dp(128), 1f))
            row.addView(balK, LinearLayout.LayoutParams(0, dp(128), 1f))
            body.addView(row)

            // Raising preamp by 1.5 dB or more (typed or reset) needs the same confirmation as PEQ off.
            val applyPre = { target: Float ->
                ensureEditableSlot()
                slots[activeSlot].preampDb = target
                preK.setTo((target + 15f) / 21f, "%+.1f".format(target))
                sendPreampAsync()
            }
            val askPre = { target: Float ->
                val reason = preampRaiseConfirmReason(slots[activeSlot].preampDb, target)
                if (reason != null) {
                    AlertDialog.Builder(this, android.R.style.Theme_DeviceDefault_Dialog_Alert)
                        .setTitle("Raise Preamp?")
                        .setMessage("Warning: $reason")
                        .setPositiveButton("Confirm Preamp") { _, _ -> applyPre(target) }
                        .setNegativeButton("Cancel", null)
                        .show()
                } else {
                    applyPre(target)
                }
            }
            preK.onTap = {
                showNumericInputDialog("Preamp", "dB", slots[activeSlot].preampDb, -15f, 6f, 1) { askPre(it) }
            }
            preK.onDoubleTap = { askPre(0f) }
            val setBal = { v: Float ->
                ensureEditableSlot()
                slots[activeSlot].balanceDb = v
                balK.setTo((v + 30f) / 60f, "%+.1f".format(v))
                sendPreampAsync()
            }
            balK.onTap = {
                showNumericInputDialog("L/R Balance", "dB", slots[activeSlot].balanceDb, -30f, 30f, 1) { setBal(it) }
            }
            balK.onDoubleTap = { setBal(0f) }

            body.addView(sheetPill(if (s.autoHeadroom) "Auto-HR ON" else "Auto-HR OFF", s.autoHeadroom) {
                ensureEditableSlot()
                slots[activeSlot].autoHeadroom = !slots[activeSlot].autoHeadroom
                sendPreampAsync()
                dlg.dismiss()
            }, LinearLayout.LayoutParams(MATCH_PARENT, dp(48)).apply { bottomMargin = dp(6) })
            body.addView(sheetPill(if (peqEnabled) "PEQ ON (shared)" else "PEQ OFF (shared)", peqEnabled) {
                togglePeqGuarded { dlg.dismiss() }
            }, LinearLayout.LayoutParams(MATCH_PARENT, dp(48)))
        }

        Station.PEQ -> showStationSheet("Parametric EQ", "Band editing lives on the EQ tab") { body, dlg ->
            val (active, _) = activeBandInfo()
            body.addView(sheetNote("Slot ${shortSlotNames[activeSlot]} - $active active bands"))
            body.addView(sheetPill(if (peqEnabled) "PEQ ON (shared with Preamp + Bal)" else "PEQ OFF (shared with Preamp + Bal)", peqEnabled) {
                togglePeqGuarded { dlg.dismiss() }
            }, LinearLayout.LayoutParams(MATCH_PARENT, dp(48)).apply { bottomMargin = dp(6) })
            body.addView(sheetPill("Open EQ tab", false) {
                dlg.dismiss()
                switchToTab(0)
            }, LinearLayout.LayoutParams(MATCH_PARENT, dp(48)))
        }

        Station.DAC -> showStationSheet("ES9038Q2M DAC", "Digital filter and DPLL bandwidth") { body, dlg ->
            val th = Throttle(60)
            val k = sheetKnob("DPLL", "", dpllBw / 15f, false, null, { "${(it * 15f).roundToInt()}" }) { n, fin ->
                dpllBw = (n * 15f).roundToInt().coerceIn(0, 15)
                th.run(fin) { sendDacAsync() }
            }
            val row = LinearLayout(this).apply { gravity = Gravity.CENTER }
            row.addView(k, LinearLayout.LayoutParams(dp(150), dp(128)))
            body.addView(row)
            k.onTap = {
                showNumericInputDialog("DPLL Bandwidth", "", dpllBw.toFloat(), 0f, 15f, 0) {
                    dpllBw = it.roundToInt().coerceIn(0, 15)
                    k.setTo(dpllBw / 15f, "$dpllBw")
                    sendDacAsync()
                }
            }
            body.addView(sheetPill("Filter: ${filterNames.getOrElse(dacFilter) { "unknown" }}", false) {
                dlg.dismiss()
                showChoiceSheet("Digital Filter", filterNames, dacFilter) { pos ->
                    dacFilter = pos
                    sendDacAsync()
                    if (currentTab == 1) renderCurrentTab()
                }
            }, LinearLayout.LayoutParams(MATCH_PARENT, dp(48)))
        }

        Station.USB -> showStationSheet("USB", "Read-only") { body, _ ->
            val streamText = when (liveStreaming) {
                true -> "active"
                false -> "idle"
                null -> "unknown"
            }
            body.addView(sheetNote("Rate: ${fmtRate(liveSampleRateHz)} (${if (liveIsDsd) "DSD" else "PCM"})"))
            body.addView(sheetNote("Stream: $streamText"))
            body.addView(sheetNote("Underruns: ${liveUnderruns ?: "unknown"}"))
        }

        Station.OUTPUT -> showStationSheet("Output", "Read-only. Volume is in the header.") { body, _ ->
            body.addView(sheetNote("Volume: $hwVolPct%${if (hwMuted) " (muted)" else ""}"))
            body.addView(sheetNote("Temperature: ${if (liveTempC > 0) "$liveTempC C" else "unknown"}"))
        }

        Station.SOURCE -> Unit
    }
}
