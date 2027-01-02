// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
package org.openks01.companion

import android.content.ClipboardManager
import android.content.Context
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.text.InputType
import android.view.Gravity
import android.view.HapticFeedbackConstants
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.ViewOutlineProvider
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import android.widget.TextView
import android.widget.Toast
import androidx.appcompat.app.AlertDialog
import kotlin.math.abs
import kotlin.math.exp
import kotlin.math.ln
import kotlin.math.roundToInt

private const val Q_MIN = 0.20f
private const val Q_MAX = 12.0f

private fun qToNorm(q: Float): Float {
    val clamped = q.coerceIn(Q_MIN, Q_MAX)
    return (ln(clamped / Q_MIN) / ln(Q_MAX / Q_MIN)).coerceIn(0f, 1f)
}

private fun normToQ(norm: Float): Float {
    val q = Q_MIN * exp(norm.coerceIn(0f, 1f) * ln(Q_MAX / Q_MIN))
    return ((q * 100f).roundToInt() / 100f).coerceIn(Q_MIN, Q_MAX)
}

private fun gainToNorm(db: Float): Float = ((db.coerceIn(-15f, 15f) + 15f) / 30f).coerceIn(0f, 1f)
private fun normToGain(norm: Float): Float =
    (((norm.coerceIn(0f, 1f) * 30f - 15f) * 10f).roundToInt() / 10f).coerceIn(-15f, 15f)

internal fun peqOffConfirmReason(preampDb: Float, autoHeadroom: Boolean, autoTrimDb: Float?): String? {
    return if (autoHeadroom) {
        if (autoTrimDb != null) {
            val eff = minOf(preampDb, autoTrimDb)
            val jump = -eff
            if (jump >= 1.5f) "Turning PEQ off raises level +%.1f dB (%+.1f dB preamp/trim).".format(jump, eff) else null
        } else {
            "Auto-HR trim is unknown; turning PEQ off may raise level."
        }
    } else {
        val jump = -preampDb
        if (jump >= 1.5f) "Turning PEQ off raises level +%.1f dB (%+.1f dB preamp).".format(jump, preampDb) else null
    }
}

internal fun preampRaiseConfirmReason(currentDb: Float, targetDb: Float): String? {
    val delta = targetDb - currentDb
    return if (delta >= 1.5f) {
        "Raising preamp from %+.1f dB to %+.1f dB increases level by +%.1f dB.".format(currentDb, targetDb, delta)
    } else null
}

internal fun preampTransitionConfirmReason(
    action: String,
    peqEnabled: Boolean,
    curPreampDb: Float,
    curAutoHr: Boolean,
    curAutoTrimDb: Float?,
    targetPreampDb: Float
): String? {
    if (!peqEnabled) return null
    if (curAutoHr) {
        if (curAutoTrimDb != null) {
            val eff = minOf(curPreampDb, curAutoTrimDb)
            val delta = targetPreampDb - eff
            if (delta >= 1.5f) {
                return "$action raises preamp from %+.1f dB to %+.1f dB (+%.1f dB).".format(eff, targetPreampDb, delta)
            }
            return null
        }
        return "Auto-HR trim is unknown; $action may raise level."
    }
    val delta = targetPreampDb - curPreampDb
    return if (delta >= 1.5f) {
        "$action raises preamp from %+.1f dB to %+.1f dB (+%.1f dB).".format(curPreampDb, targetPreampDb, delta)
    } else null
}

internal fun MainActivity.renderEqTab() {
    val s = slots[activeSlot]
    tabContent.setPadding(dp(12), dp(10), dp(12), dp(14))

    // 1. Top Strip: PEQ ON/OFF pill + horizontally scrolling Preset Slot chips
    val topStrip = LinearLayout(this).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
    }
    val peqToggle = TextView(this).apply {
        text = if (peqEnabled) "PEQ ON" else "PEQ OFF"
        textSize = 12f
        letterSpacing = 0.05f
        applyTabular(bold = true)
        background = if (peqEnabled) {
            pillBox(Palette.withAlpha(Palette.ACCENT, if (Palette.isLight) 38 else 46), Palette.ACCENT, strokeDp = 1)
        } else {
            pillBox(Palette.SURFACE, Palette.HAIRLINE, strokeDp = 1)
        }
        setTextColor(if (peqEnabled) Palette.readable(Palette.ACCENT, Palette.SURFACE) else Palette.SECONDARY)
        gravity = Gravity.CENTER
        minWidth = dp(82)
        minimumHeight = dp(48)
        setPadding(dp(14), 0, dp(14), 0)
        setOnClickListener {
            performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
            if (!peqEnabled) {
                peqEnabled = true
                sendPreampAsync()
                renderCurrentTab()
            } else {
                val cur = slots[activeSlot]
                val trim = if (hid.isConnected) lastAutoTrimDb else null
                val reason = peqOffConfirmReason(cur.preampDb, cur.autoHeadroom, trim)
                if (reason != null) {
                    AlertDialog.Builder(this@renderEqTab, android.R.style.Theme_DeviceDefault_Dialog_Alert)
                        .setTitle("Turn PEQ Off?")
                        .setMessage("Warning: $reason")
                        .setPositiveButton("Confirm PEQ Off") { _, _ ->
                            peqEnabled = false
                            sendPreampAsync()
                            renderCurrentTab()
                        }
                        .setNegativeButton("Cancel", null)
                        .show()
                } else {
                    peqEnabled = false
                    sendPreampAsync()
                    renderCurrentTab()
                }
            }
        }
    }
    topStrip.addView(peqToggle, LinearLayout.LayoutParams(WRAP_CONTENT, dp(48)).apply { rightMargin = dp(8) })

    val slotScroll = HorizontalScrollView(this).apply { isHorizontalScrollBarEnabled = false }
    val slotRow = LinearLayout(this).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
    }
    shortSlotNames.forEachIndexed { idx, name ->
        val active = idx == activeSlot
        val slotTv = TextView(this).apply {
            text = name
            textSize = 11.5f
            letterSpacing = 0.04f
            gravity = Gravity.CENTER
            applyTabular(bold = active)
            background = if (active) {
                pillBox(Palette.withAlpha(Palette.ACCENT, if (Palette.isLight) 34 else 40), Palette.ACCENT, strokeDp = 1)
            } else {
                pillBox(Palette.SURFACE, Palette.HAIRLINE, strokeDp = 1)
            }
            setTextColor(if (active) Palette.readable(Palette.ACCENT, Palette.SURFACE) else Palette.SECONDARY)
            minWidth = dp(66)
            minimumHeight = dp(48)
            setPadding(dp(12), 0, dp(12), 0)
            setOnClickListener {
                if (activeSlot == idx) return@setOnClickListener
                performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
                val doSwitch = {
                    activeSlot = idx
                    markDirty()
                    renderCurrentTab()
                    Ks01Service.usbExec.execute {
                        hid.switchPresetSlot(idx)
                        pullFullStateFromDongle()
                        Ks01Service.refreshNotification()
                    }
                }
                val cur = slots[activeSlot]
                val next = slots[idx]
                val trim = if (hid.isConnected) lastAutoTrimDb else null
                val reason = preampTransitionConfirmReason(
                    "Switching to Slot ${idx + 1}",
                    peqEnabled,
                    cur.preampDb,
                    cur.autoHeadroom,
                    trim,
                    next.preampDb
                )
                if (reason != null) {
                    AlertDialog.Builder(this@renderEqTab, android.R.style.Theme_DeviceDefault_Dialog_Alert)
                        .setTitle("Switch to Slot ${idx + 1}?")
                        .setMessage("Warning: $reason")
                        .setPositiveButton("Confirm Switch") { _, _ -> doSwitch() }
                        .setNegativeButton("Cancel", null)
                        .show()
                } else {
                    doSwitch()
                }
            }
            setOnLongClickListener {
                performHapticFeedback(HapticFeedbackConstants.LONG_PRESS)
                val input = android.widget.EditText(this@renderEqTab).apply {
                    setText(slots[idx].name)
                    setTextColor(Palette.TEXT)
                    setHintTextColor(Palette.SECONDARY)
                    hint = "Preset name (max 15 chars)"
                    setSingleLine(true)
                    setSelection(text.length)
                }
                AlertDialog.Builder(this@renderEqTab, android.R.style.Theme_DeviceDefault_Dialog_Alert)
                    .setTitle("Rename Slot ${idx + 1}")
                    .setView(input)
                    .setPositiveButton("Rename") { _, _ ->
                        val clean = input.text.toString().trim().take(15)
                        if (clean.isNotEmpty()) {
                            slots[idx] = slots[idx].copy(name = clean)
                            markDirty()
                            renderCurrentTab()
                            Ks01Service.usbExec.execute {
                                hid.setSlotName(idx, clean)
                                Ks01Service.refreshNotification()
                            }
                        }
                    }
                    .setNegativeButton("Cancel", null)
                    .show()
                true
            }
        }
        slotTabViews[idx] = slotTv
        slotRow.addView(slotTv, LinearLayout.LayoutParams(WRAP_CONTENT, dp(42)).apply {
            if (idx < shortSlotNames.lastIndex) rightMargin = dp(6)
        })
    }
    slotScroll.addView(slotRow, LinearLayout.LayoutParams(WRAP_CONTENT, MATCH_PARENT))
    topStrip.addView(slotScroll, LinearLayout.LayoutParams(0, dp(48), 1f))
    tabContent.addView(topStrip, LinearLayout.LayoutParams(MATCH_PARENT, dp(48)).apply { bottomMargin = dp(10) })

    // 768 kHz warning pill (only when audio is actively streaming)
    if (liveStreaming == true && !liveIsDsd && liveSampleRateHz >= 705600L && peqEnabled) {
        val warnCol = Color.parseColor("#E05263")
        tabContent.addView(TextView(this).apply {
            text = "Warning: 768 kHz with many bands may crackle"
            textSize = 12f
            setTextColor(Palette.readable(warnCol, Palette.SURFACE))
            background = roundedBox(Palette.withAlpha(warnCol, 28), warnCol, radiusDp = 12)
            setPadding(dp(12), dp(8), dp(12), dp(8))
        }, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(10) })
    }

    // 2. Hero EQ Graph Card (rounded surface, centerpiece)
    val graphCard = FrameLayout(this).apply {
        background = roundedBox(Palette.SURFACE, Palette.HAIRLINE, radiusDp = 16)
        outlineProvider = ViewOutlineProvider.BACKGROUND
        clipToOutline = true
    }
    val curve = EqCurveView(this).apply {
        bands = s.bands
        visibleBands = this@renderEqTab.visibleBands
        preampDb = s.preampDb
        peqEnabled = this@renderEqTab.peqEnabled
        selectedBand = this@renderEqTab.selectedBand
        onBandSelected = { idx ->
            selectedBand = idx
            refreshBandGridHighlight()
            refreshEqParamCells()
        }
        onBandDragged = { idx, band, finished ->
            if (protectSlots && activeSlot != 3 && activeSlot != 7) {
                ensureEditableSlot()
                this.bands = slots[activeSlot].bands
                slots[activeSlot].bands[idx] = band.copy()
            }
            selectedBand = idx
            refreshBandGridHighlight()
            refreshEqParamCells()
            sendBandAsync(idx, slots[activeSlot].bands[idx])
            if (finished) refreshBandGridHighlight()
        }
    }
    eqView = curve
    graphCard.addView(curve, FrameLayout.LayoutParams(MATCH_PARENT, computeGraphHeightPx()))
    tabContent.addView(graphCard, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(10) })

    // 3. Horizontally Scrolling 16-Band Chip Row (one-handed thumb strip)
    val chipScroll = HorizontalScrollView(this).apply {
        isHorizontalScrollBarEnabled = false
    }
    val chipRow = LinearLayout(this).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
    }
    val vis = visibleBands.coerceIn(1, PeqDefaults.NUM_BANDS)
    for (bIdx in 0 until vis) {
        val chip = makeBandChip(bIdx)
        bandCellViews[bIdx] = chip
        chipRow.addView(chip, LinearLayout.LayoutParams(dp(64), dp(54)).apply {
            if (bIdx < vis - 1) rightMargin = dp(6)
        })
    }
    chipScroll.addView(chipRow, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT))
    bandChipScroll = chipScroll
    tabContent.addView(chipScroll, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(10) })

    // 4. Selected Band Console Card (Allen & Heath SQ7 channel strip)
    val consoleCard = LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        background = roundedBox(Palette.SURFACE, Palette.HAIRLINE, radiusDp = 16)
        setPadding(dp(12), dp(10), dp(12), dp(12))
    }

    val curBand = s.bands[selectedBand]
    val consoleHeader = LinearLayout(this).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
    }

    val hdrTv = TextView(this).apply {
        text = "B${selectedBand + 1}"
        textSize = 13f
        letterSpacing = 0.06f
        applyTabular(bold = true)
        setTextColor(Palette.readable(Palette.ACCENT, Palette.SURFACE))
        minWidth = dp(32)
    }
    bandHeaderTv = hdrTv
    consoleHeader.addView(hdrTv, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { rightMargin = dp(6) })

    val typePill = TextView(this).apply {
        text = curBand.type.label
        textSize = 12.5f
        applyTabular(bold = true)
        setTextColor(Palette.TEXT)
        gravity = Gravity.CENTER
        background = pillBox(Palette.SURFACE_ALT, Palette.HAIRLINE, strokeDp = 1)
        minimumHeight = dp(48)
        setPadding(dp(14), 0, dp(14), 0)
        setOnClickListener {
            performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
            val b = slots[activeSlot].bands[selectedBand]
            val types = BandType.entries.map { it.label }.toTypedArray()
            showChoiceSheet("Band ${selectedBand + 1} Filter Type", types, b.type.id) { pos ->
                ensureEditableSlot()
                slots[activeSlot].bands[selectedBand].type = BandType.fromId(pos)
                onBandEditedLive()
                refreshBandGridHighlight()
            }
        }
    }
    filterTypePillTv = typePill
    consoleHeader.addView(typePill, LinearLayout.LayoutParams(0, dp(42), 1f).apply { rightMargin = dp(6) })

    val chPill = TextView(this).apply {
        val chVal = curBand.ch.coerceIn(0, 2)
        text = chLabels[chVal]
        textSize = 12f
        letterSpacing = 0.04f
        applyTabular(bold = chVal != 0)
        gravity = Gravity.CENTER
        minWidth = dp(48)
        minimumHeight = dp(48)
        setOnClickListener {
            performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
            ensureEditableSlot()
            val b = slots[activeSlot].bands[selectedBand]
            b.ch = (b.ch + 1) % 3
            onBandEditedLive()
        }
    }
    chPillTv = chPill
    consoleHeader.addView(chPill, LinearLayout.LayoutParams(dp(48), dp(42)).apply { rightMargin = dp(6) })

    val zeroPill = TextView(this).apply {
        text = "0 dB"
        textSize = 11.5f
        applyTabular()
        setTextColor(Palette.SECONDARY)
        background = pillBox(Palette.SURFACE_ALT, Palette.HAIRLINE, strokeDp = 1)
        gravity = Gravity.CENTER
        minWidth = dp(52)
        minimumHeight = dp(48)
        setOnClickListener {
            performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
            ensureEditableSlot()
            slots[activeSlot].bands[selectedBand].gainDb = 0f
            onBandEditedLive()
            refreshBandGridHighlight()
        }
    }
    consoleHeader.addView(zeroPill, LinearLayout.LayoutParams(dp(52), dp(42)).apply { rightMargin = dp(6) })

    val defPill = TextView(this).apply {
        text = "DEF"
        textSize = 11.5f
        applyTabular(bold = true)
        setTextColor(Palette.readable(Palette.ACCENT, Palette.SURFACE_ALT))
        background = pillBox(Palette.SURFACE_ALT, Palette.HAIRLINE, strokeDp = 1)
        gravity = Gravity.CENTER
        minWidth = dp(50)
        minimumHeight = dp(48)
        setOnClickListener {
            performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
            ensureEditableSlot()
            val defFreq = PeqDefaults.defaultFreqs[selectedBand]
            val defBand = PeqBand(BandType.PEAK, defFreq, 0f, 1.41f, 0)
            slots[activeSlot].bands[selectedBand] = defBand
            eqView?.bands = slots[activeSlot].bands
            eqView?.invalidate()
            sendBandAsync(selectedBand, defBand)
            refreshEqParamCells()
            refreshBandGridHighlight()
            Toast.makeText(context, "B${selectedBand + 1} reset to ${defFreq.toInt()} Hz", Toast.LENGTH_SHORT).show()
        }
    }
    consoleHeader.addView(defPill, LinearLayout.LayoutParams(dp(50), dp(42)))
    consoleCard.addView(consoleHeader, LinearLayout.LayoutParams(MATCH_PARENT, dp(48)).apply { bottomMargin = dp(6) })

    // 3 Desktop-style Rotary Knobs: FREQ | GAIN | Q
    val knobRow = LinearLayout(this).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER
    }

    val fKnob = RotaryKnobView(this).apply {
        label = "Freq"
        bipolar = false
        onNormalizedChange = { norm, finished ->
            ensureEditableSlot()
            val cur = slots[activeSlot].bands[selectedBand]
            cur.freqHz = PeqDefaults.normToFreq(norm).roundToInt().toFloat().coerceIn(20f, 20000f)
            onBandEditedLive()
            if (finished) refreshBandGridHighlight()
        }
        onTap = {
            val cur = slots[activeSlot].bands[selectedBand]
            showNumericInputDialog("Band ${selectedBand + 1} Frequency", "Hz", cur.freqHz, 20f, 20000f, 0) { v ->
                ensureEditableSlot()
                slots[activeSlot].bands[selectedBand].freqHz = v
                onBandEditedLive()
                refreshBandGridHighlight()
            }
        }
        onDoubleTap = {
            ensureEditableSlot()
            slots[activeSlot].bands[selectedBand].freqHz = PeqDefaults.defaultFreqs[selectedBand]
            onBandEditedLive()
            refreshBandGridHighlight()
        }
    }

    val gKnob = RotaryKnobView(this).apply {
        label = "Gain"
        bipolar = true
        detentNorm = 0.5f
        onNormalizedChange = { norm, finished ->
            ensureEditableSlot()
            val cur = slots[activeSlot].bands[selectedBand]
            cur.gainDb = normToGain(norm)
            onBandEditedLive()
            if (finished) refreshBandGridHighlight()
        }
        onTap = {
            val cur = slots[activeSlot].bands[selectedBand]
            showNumericInputDialog("Band ${selectedBand + 1} Gain", "dB", cur.gainDb, -15f, 15f, 1) { v ->
                ensureEditableSlot()
                slots[activeSlot].bands[selectedBand].gainDb = v
                onBandEditedLive()
                refreshBandGridHighlight()
            }
        }
        onDoubleTap = {
            ensureEditableSlot()
            slots[activeSlot].bands[selectedBand].gainDb = 0f
            onBandEditedLive()
            refreshBandGridHighlight()
        }
    }

    val qK = RotaryKnobView(this).apply {
        label = "Q"
        bipolar = false
        onNormalizedChange = { norm, finished ->
            ensureEditableSlot()
            val cur = slots[activeSlot].bands[selectedBand]
            cur.q = normToQ(norm)
            onBandEditedLive()
            if (finished) refreshBandGridHighlight()
        }
        onTap = {
            val cur = slots[activeSlot].bands[selectedBand]
            showNumericInputDialog("Band ${selectedBand + 1} Q Factor", "", cur.q, Q_MIN, Q_MAX, 2) { v ->
                ensureEditableSlot()
                slots[activeSlot].bands[selectedBand].q = v
                onBandEditedLive()
            }
        }
        onDoubleTap = {
            ensureEditableSlot()
            slots[activeSlot].bands[selectedBand].q = 1.41f
            onBandEditedLive()
        }
    }

    freqKnob = fKnob; gainKnob = gKnob; qKnob = qK
    knobRow.addView(fKnob, LinearLayout.LayoutParams(0, dp(128), 1f))
    knobRow.addView(gKnob, LinearLayout.LayoutParams(0, dp(128), 1f))
    knobRow.addView(qK, LinearLayout.LayoutParams(0, dp(128), 1f))
    consoleCard.addView(knobRow, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
    tabContent.addView(consoleCard, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(10) })

    refreshEqParamCells()

    // 5. Secondary Mixer & DSP Card (subordinate hierarchy, rounded tiles, zero dividers)
    val dspCard = LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        background = roundedBox(Palette.SURFACE, Palette.HAIRLINE, radiusDp = 16)
        setPadding(dp(12), dp(12), dp(12), dp(12))
    }
    dspCard.addView(TextView(this).apply {
        text = "MIXER & DSP"
        textSize = 11f
        letterSpacing = 0.08f
        typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
        setTextColor(Palette.SECONDARY)
    }, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(10) })

    // Preamp + L/R Balance rounded scrub tiles
    val preBalRow = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
    val preC = ScrubValueCell(this, "Preamp", horizontalRow = false, roundedSurface = true).apply {
        onScrubDelta = { dx ->
            ensureEditableSlot()
            val slot = slots[activeSlot]
            var next = (((slot.preampDb + dx * 0.035f) * 10f).roundToInt() / 10f).coerceIn(-15f, 6f)
            if (abs(next) <= 0.35f) next = 0f
            slot.preampDb = next
            eqView?.preampDb = slot.preampDb
            eqView?.invalidate()
            setValue("%+.1f dB".format(slot.preampDb))
            sendPreampAsync()
        }
        onTap = {
            val slot = slots[activeSlot]
            val curPre = slot.preampDb
            showNumericInputDialog("Preamp", "dB", curPre, -15f, 6f, 1) { v ->
                val applyPre: (Float) -> Unit = { target ->
                    ensureEditableSlot()
                    slots[activeSlot].preampDb = target
                    eqView?.preampDb = target
                    eqView?.invalidate()
                    setValue("%+.1f dB".format(target))
                    sendPreampAsync()
                }
                val reason = preampRaiseConfirmReason(curPre, v)
                if (reason != null) {
                    AlertDialog.Builder(this@renderEqTab, android.R.style.Theme_DeviceDefault_Dialog_Alert)
                        .setTitle("Raise Preamp?")
                        .setMessage("Warning: $reason")
                        .setPositiveButton("Confirm Preamp") { _, _ -> applyPre(v) }
                        .setNegativeButton("Cancel", null)
                        .show()
                } else {
                    applyPre(v)
                }
            }
        }
    }
    preC.setValue("%+.1f dB".format(s.preampDb))
    preampCell = preC

    val balC = ScrubValueCell(this, "L/R Bal", horizontalRow = false, roundedSurface = true).apply {
        onScrubDelta = { dx ->
            ensureEditableSlot()
            val slot = slots[activeSlot]
            var next = (((slot.balanceDb + dx * 0.08f) * 2f).roundToInt() / 2f).coerceIn(-30f, 30f)
            if (abs(next) <= 1.0f) next = 0f
            slot.balanceDb = next
            setValue("%+.1f dB".format(slot.balanceDb))
            sendPreampAsync()
        }
        onTap = {
            val slot = slots[activeSlot]
            showNumericInputDialog("L/R Balance", "dB", slot.balanceDb, -30f, 30f, 1) { v ->
                ensureEditableSlot()
                slots[activeSlot].balanceDb = v
                setValue("%+.1f dB".format(v))
                sendPreampAsync()
            }
        }
    }
    balC.setValue("%+.1f dB".format(s.balanceDb))
    balanceCell = balC

    preBalRow.addView(preC, LinearLayout.LayoutParams(0, dp(58), 1f).apply { rightMargin = dp(8) })
    preBalRow.addView(balC, LinearLayout.LayoutParams(0, dp(58), 1f))
    dspCard.addView(preBalRow, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(8) })

    // Width | Loudness | Crossfeed rounded selector tiles
    val fxRow = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
    val wVal = if (stereoWidthPct == 0) "Mono" else "$stereoWidthPct%"
    val lVal = if (loudnessPct == 0) "Off" else "$loudnessPct%"
    val xVal = xfeedLabels.getOrElse(s.crossfeed) { "Off" }

    fxRow.addView(makeMixerTile("Width", wVal, stereoWidthPct != 100) {
        showRangeSheet("Stereo Width (0%=Mono, 100%=Normal, 200%=Wide)", stereoWidthPct, 0, 200, { "$it%" }, detentVal = 100, snapRadius = 6) { v ->
            stereoWidthPct = v; sendExtDspAsync(); renderCurrentTab()
        }
    }, LinearLayout.LayoutParams(0, dp(58), 1f).apply { rightMargin = dp(8) })

    fxRow.addView(makeMixerTile("Loudness", lVal, loudnessPct > 0) {
        showRangeSheet("ISO 226 Loudness (0%=Off)", loudnessPct, 0, 100, { "$it%" }) { v ->
            loudnessPct = v; sendExtDspAsync(); renderCurrentTab()
        }
    }, LinearLayout.LayoutParams(0, dp(58), 1f).apply { rightMargin = dp(8) })

    fxRow.addView(makeMixerTile("Crossfeed", xVal, s.crossfeed > 0) {
        showChoiceSheet("Crossfeed", xfeedLabels, slots[activeSlot].crossfeed) { pos ->
            ensureEditableSlot()
            slots[activeSlot].crossfeed = pos
            sendPreampAsync()
            renderCurrentTab()
        }
    }, LinearLayout.LayoutParams(0, dp(58), 1f))
    dspCard.addView(fxRow, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(8) })

    // Toggle pills: Auto-HR | Soft Clip | Protect Slots
    val toggleRow = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
    toggleRow.addView(makeTogglePill("Auto-HR", s.autoHeadroom) { c ->
        ensureEditableSlot(); slots[activeSlot].autoHeadroom = c; sendPreampAsync(); renderCurrentTab()
    }, LinearLayout.LayoutParams(0, dp(48), 1f).apply { rightMargin = dp(8) })
    toggleRow.addView(makeTogglePill("Soft Clip", s.softClip) { c ->
        ensureEditableSlot(); slots[activeSlot].softClip = c; sendPreampAsync(); renderCurrentTab()
    }, LinearLayout.LayoutParams(0, dp(48), 1f).apply { rightMargin = dp(8) })
    toggleRow.addView(makeTogglePill("Protect", protectSlots) { c ->
        protectSlots = c; renderCurrentTab()
    }, LinearLayout.LayoutParams(0, dp(48), 1f))
    dspCard.addView(toggleRow, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(8) })

    // Utility actions: Bands | Import APO | Flatten | Reset DSP
    val utilRow = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
    val bandLabels = PeqDefaults.bandCountChoices.map { "$it Bands" }.toTypedArray()
    val curBandChoice = PeqDefaults.bandCountChoices.indexOf(visibleBands).coerceAtLeast(0)

    utilRow.addView(makeActionPill("${visibleBands}B", accent = false) {
        showChoiceSheet("Active PEQ Bands", bandLabels, curBandChoice) { pos ->
            updateVisibleBands(PeqDefaults.bandCountChoices[pos])
        }
    }, LinearLayout.LayoutParams(0, dp(48), 0.8f).apply { rightMargin = dp(6) })

    utilRow.addView(makeActionPill("Import APO", accent = true) {
        showApoImportDialog()
    }, LinearLayout.LayoutParams(0, dp(48), 1.3f).apply { rightMargin = dp(6) })

    utilRow.addView(makeActionPill("Flatten", accent = false) {
        AlertDialog.Builder(this, android.R.style.Theme_DeviceDefault_Dialog_Alert)
            .setTitle("Flatten Slot ${activeSlot + 1}?")
            .setMessage("Reset all bands and preamp to 0.0 dB? Unsaved changes in this slot will be lost.")
            .setPositiveButton("Flatten") { _, _ ->
                ensureEditableSlot()
                val flat = PeqDefaults.flatBands()
                val cur = slots[activeSlot]
                cur.preampDb = 0f
                for (i in 0 until PeqDefaults.NUM_BANDS) cur.bands[i] = flat[i]
                markDirty()
                Ks01Service.usbExec.execute {
                    for (i in 0 until PeqDefaults.NUM_BANDS) hid.setPeqBand(i, flat[i])
                    hid.setPreampDsp(0f, peqEnabled, cur.balanceDb, cur.softClip, cur.autoHeadroom, cur.crossfeed)
                }
                renderCurrentTab()
                Toast.makeText(this, "Slot ${activeSlot + 1} reset to Flat 0 dB", Toast.LENGTH_SHORT).show()
            }
            .setNegativeButton("Cancel", null)
            .show()
    }, LinearLayout.LayoutParams(0, dp(48), 1f).apply { rightMargin = dp(6) })

    utilRow.addView(makeActionPill("Reset DSP", accent = false) {
        ensureEditableSlot()
        val cur = slots[activeSlot]
        cur.balanceDb = 0f
        cur.crossfeed = 0
        stereoWidthPct = 100
        loudnessPct = 0
        sendPreampAsync()
        sendExtDspAsync()
        renderCurrentTab()
        Toast.makeText(this, "DSP reset: Width 100%, Loudness 0%, Crossfeed Off, Bal 0 dB", Toast.LENGTH_SHORT).show()
    }, LinearLayout.LayoutParams(0, dp(48), 1.1f))

    dspCard.addView(utilRow, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
    tabContent.addView(dspCard, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))

    // Keep selected band chip scrolled into view
    chipScroll.post { scrollSelectedBandChipIntoView(animate = false) }
}

private fun MainActivity.makeMixerTile(label: String, value: String, active: Boolean, onClick: () -> Unit): LinearLayout {
    return LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        gravity = Gravity.CENTER
        background = if (active) {
            roundedBox(Palette.withAlpha(Palette.ACCENT, if (Palette.isLight) 24 else 30), Palette.withAlpha(Palette.ACCENT, 130), radiusDp = 12)
        } else {
            roundedBox(Palette.SURFACE_ALT, Palette.HAIRLINE, radiusDp = 12)
        }
        setPadding(dp(8), dp(6), dp(8), dp(6))
        setOnClickListener {
            performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
            onClick()
        }
        addView(TextView(context).apply {
            text = label.uppercase()
            textSize = 10f
            letterSpacing = 0.06f
            typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
            setTextColor(Palette.SECONDARY)
            gravity = Gravity.CENTER
        })
        addView(TextView(context).apply {
            text = value
            textSize = 14.5f
            applyTabular(bold = true)
            setTextColor(if (active) Palette.readable(Palette.ACCENT, Palette.SURFACE_ALT) else Palette.TEXT)
            gravity = Gravity.CENTER
            maxLines = 1
        })
    }
}

private fun MainActivity.makeTogglePill(label: String, checked: Boolean, onToggle: (Boolean) -> Unit): TextView {
    return TextView(this).apply {
        text = label
        textSize = 12f
        applyTabular(bold = checked)
        gravity = Gravity.CENTER
        background = if (checked) {
            pillBox(Palette.withAlpha(Palette.ACCENT, if (Palette.isLight) 34 else 40), Palette.ACCENT, strokeDp = 1)
        } else {
            pillBox(Palette.SURFACE_ALT, Palette.HAIRLINE, strokeDp = 1)
        }
        setTextColor(if (checked) Palette.readable(Palette.ACCENT, Palette.SURFACE) else Palette.SECONDARY)
        minimumHeight = dp(48)
        setOnClickListener {
            performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
            onToggle(!checked)
        }
    }
}

private fun MainActivity.makeActionPill(label: String, accent: Boolean, onClick: () -> Unit): TextView {
    return TextView(this).apply {
        text = label
        textSize = 11.5f
        applyTabular(bold = accent)
        gravity = Gravity.CENTER
        background = pillBox(Palette.SURFACE_ALT, if (accent) Palette.withAlpha(Palette.ACCENT, 140) else Palette.HAIRLINE, strokeDp = 1)
        setTextColor(if (accent) Palette.readable(Palette.ACCENT, Palette.SURFACE_ALT) else Palette.TEXT)
        minimumHeight = dp(48)
        maxLines = 1
        setOnClickListener {
            performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
            onClick()
        }
    }
}

private fun MainActivity.makeBandChip(idx: Int): LinearLayout {
    return LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        gravity = Gravity.CENTER
        setPadding(dp(6), dp(4), dp(6), dp(4))
        setOnClickListener {
            if (selectedBand != idx) {
                performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
                selectedBand = idx
                eqView?.selectedBand = idx
                eqView?.invalidate()
                refreshBandGridHighlight()
                refreshEqParamCells()
            }
        }

        addView(TextView(context).apply {
            tag = "num"
            text = "B${idx + 1}"
            textSize = 12f
            applyTabular(bold = true)
            gravity = Gravity.CENTER
        })

        addView(TextView(context).apply {
            tag = "gain"
            textSize = 11f
            applyTabular()
            gravity = Gravity.CENTER
            maxLines = 1
        })

        addView(View(context).apply {
            tag = "pip"
        }, LinearLayout.LayoutParams(dp(12), dp(2.5f.roundToInt())).apply { topMargin = dp(2) })
    }.also {
        bindBandChipVisual(it, idx)
    }
}

private fun MainActivity.bindBandChipVisual(chip: LinearLayout, idx: Int) {
    val isSel = idx == selectedBand
    val b = slots[activeSlot].bands[idx]
    val isBypass = b.type == BandType.BYPASS
    val isActive = !isBypass && abs(b.gainDb) >= 0.05f

    chip.background = if (isSel) {
        roundedBox(Palette.withAlpha(Palette.ACCENT, if (Palette.isLight) 34 else 40), Palette.ACCENT, radiusDp = 12, strokeDp = 1)
    } else {
        roundedBox(Palette.SURFACE, Palette.HAIRLINE, radiusDp = 12, strokeDp = 1)
    }

    val numCol = when {
        isSel -> Palette.readable(Palette.ACCENT, Palette.SURFACE)
        isActive -> Palette.TEXT
        else -> Palette.SECONDARY
    }
    chip.findViewWithTag<TextView>("num")?.apply {
        applyTabular(bold = isSel || isActive)
        setTextColor(numCol)
    }
    chip.findViewWithTag<TextView>("gain")?.apply {
        text = when {
            isBypass -> "OFF"
            abs(b.gainDb) < 0.05f -> "0.0"
            else -> "%+.1f".format(b.gainDb)
        }
        setTextColor(if (isSel) numCol else if (isActive) Palette.TEXT else Palette.SECONDARY)
    }
    chip.findViewWithTag<View>("pip")?.background = if (isActive) {
        pillBox(if (isSel) Palette.ACCENT else Palette.SECONDARY)
    } else {
        null
    }
}

private fun MainActivity.scrollSelectedBandChipIntoView(animate: Boolean = true) {
    val scroll = bandChipScroll ?: return
    val chip = bandCellViews.getOrNull(selectedBand) ?: return
    val targetX = (chip.left - (scroll.width - chip.width) / 2).coerceAtLeast(0)
    if (animate) scroll.smoothScrollTo(targetX, 0) else scroll.scrollTo(targetX, 0)
}

internal fun MainActivity.refreshBandGridHighlight() {
    for (i in 0 until PeqDefaults.NUM_BANDS) {
        val chip = bandCellViews[i] as? LinearLayout ?: continue
        bindBandChipVisual(chip, i)
    }
    scrollSelectedBandChipIntoView(animate = true)
}

internal fun MainActivity.refreshEqParamCells() {
    val b = slots[activeSlot].bands[selectedBand]
    val isBypass = b.type == BandType.BYPASS
    bandHeaderTv?.text = "B${selectedBand + 1}"
    filterTypePillTv?.text = b.type.label

    val chVal = b.ch.coerceIn(0, 2)
    chPillTv?.apply {
        text = chLabels[chVal]
        applyTabular(bold = chVal != 0)
        if (chVal != 0) {
            background = pillBox(Palette.withAlpha(Palette.ACCENT, 34), Palette.ACCENT, strokeDp = 1)
            setTextColor(Palette.readable(Palette.ACCENT, Palette.SURFACE))
        } else {
            background = pillBox(Palette.SURFACE_ALT, Palette.HAIRLINE, strokeDp = 1)
            setTextColor(Palette.SECONDARY)
        }
    }

    freqKnob?.apply {
        activeEnabled = !isBypass && peqEnabled
        normalized = PeqDefaults.freqToNorm(b.freqHz.toDouble())
        if (b.freqHz >= 1000f) {
            valueText = "%.2f".format(b.freqHz / 1000f)
            unitText = "kHz"
        } else {
            valueText = "%.0f".format(b.freqHz)
            unitText = "Hz"
        }
        invalidate()
    }

    gainKnob?.apply {
        activeEnabled = !isBypass && peqEnabled
        normalized = gainToNorm(b.gainDb)
        valueText = "%+.1f".format(b.gainDb)
        unitText = "dB"
        invalidate()
    }

    qKnob?.apply {
        activeEnabled = !isBypass && peqEnabled
        normalized = qToNorm(b.q)
        valueText = "%.2f".format(b.q)
        unitText = "Q"
        invalidate()
    }
}

internal fun MainActivity.onBandEditedLive() {
    val cur = slots[activeSlot].bands[selectedBand]
    eqView?.bands = slots[activeSlot].bands
    eqView?.invalidate()
    refreshEqParamCells()
    sendBandAsync(selectedBand, cur)
}

private fun MainActivity.showApoImportDialog() {
    val wrap = LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        setBackgroundColor(Palette.SURFACE)
        setPadding(dp(16), dp(14), dp(16), dp(8))
    }
    wrap.addView(TextView(this).apply {
        text = "Paste Equalizer APO / Squiglink filter text:"
        textSize = 12.5f
        setTextColor(Palette.SECONDARY)
        setPadding(0, 0, 0, dp(8))
    })
    val input = EditText(this).apply {
        hint = "Preamp: -3.0 dB\nFilter 1: ON PK Fc 100 Hz Gain 2.0 dB Q 1.0"
        setHintTextColor(Palette.MUTED_DIM)
        setTextColor(Palette.TEXT)
        textSize = 12.5f
        minLines = 6
        maxLines = 10
        gravity = Gravity.TOP or Gravity.START
        inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
        setPadding(dp(10), dp(10), dp(10), dp(10))
        background = GradientDrawable().apply {
            setColor(Palette.BG)
            setStroke(dp(1), Palette.HAIRLINE)
            cornerRadius = dp(10).toFloat()
        }
    }
    val cm = getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
    val clip = cm?.primaryClip?.getItemAt(0)?.coerceToText(this)?.toString().orEmpty()
    if (clip.contains("Filter", ignoreCase = true) || clip.contains("Preamp:", ignoreCase = true)) {
        input.setText(clip)
    }
    wrap.addView(input, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))

    val confirmAndImport: (String) -> Unit = { txt ->
        val parsed = PeqDefaults.parseApoText(txt)
        if (parsed == null) {
            Toast.makeText(this, "No Squiglink / Equalizer APO filters found", Toast.LENGTH_SHORT).show()
        } else {
            val cur = slots[activeSlot]
            val trim = if (hid.isConnected) lastAutoTrimDb else null
            val reason = preampTransitionConfirmReason(
                "Importing APO",
                peqEnabled,
                cur.preampDb,
                cur.autoHeadroom,
                trim,
                parsed.preampDb
            )
            if (reason != null) {
                AlertDialog.Builder(this, android.R.style.Theme_DeviceDefault_Dialog_Alert)
                    .setTitle("Import APO?")
                    .setMessage("Warning: $reason")
                    .setPositiveButton("Confirm Import") { _, _ -> applyApoImport(txt) }
                    .setNegativeButton("Cancel", null)
                    .show()
            } else {
                applyApoImport(txt)
            }
        }
    }

    val dlg = AlertDialog.Builder(this, android.R.style.Theme_DeviceDefault_Dialog_Alert)
        .setTitle("Import Squiglink / APO")
        .setView(wrap)
        .setPositiveButton("Import") { _, _ -> confirmAndImport(input.text.toString()) }
        .setNeutralButton("Paste") { _, _ ->
            val txt = cm?.primaryClip?.getItemAt(0)?.coerceToText(this)?.toString().orEmpty()
            if (txt.isNotBlank()) confirmAndImport(txt)
            else Toast.makeText(this, "Clipboard is empty", Toast.LENGTH_SHORT).show()
        }
        .setNegativeButton("Cancel", null)
        .create()
    dlg.window?.setBackgroundDrawable(roundedBox(Palette.SURFACE, Palette.HAIRLINE, radiusDp = 16))
    dlg.show()
    dlg.getButton(AlertDialog.BUTTON_POSITIVE)?.setTextColor(Palette.readable(Palette.ACCENT, Palette.SURFACE))
    dlg.getButton(AlertDialog.BUTTON_NEUTRAL)?.setTextColor(Palette.TEXT)
    dlg.getButton(AlertDialog.BUTTON_NEGATIVE)?.setTextColor(Palette.SECONDARY)
}
