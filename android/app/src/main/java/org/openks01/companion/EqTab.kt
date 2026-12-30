package org.openks01.companion

import android.content.ClipboardManager
import android.content.Context
import android.graphics.Color
import android.graphics.drawable.GradientDrawable
import android.text.InputType
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.TextView
import android.widget.Toast
import androidx.appcompat.app.AlertDialog
import kotlin.math.abs
import kotlin.math.roundToInt

private fun peqOffConfirmReason(preampDb: Float, autoHeadroom: Boolean, autoTrimDb: Float?): String? {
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

private fun preampRaiseConfirmReason(currentDb: Float, targetDb: Float): String? {
    val delta = targetDb - currentDb
    return if (delta >= 1.5f) {
        "Raising preamp from %+.1f dB to %+.1f dB increases level by +%.1f dB.".format(currentDb, targetDb, delta)
    } else null
}

private fun preampTransitionConfirmReason(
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

    // 1. PEQ toggle + 4 flat Preset slots (48dp)
    val topStrip = LinearLayout(this).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        minimumHeight = dp(48)
    }
    val peqToggle = TextView(this).apply {
        text = if (peqEnabled) "PEQ ON" else "PEQ OFF"
        textSize = 12f
        letterSpacing = 0.06f
        applyTabular(bold = peqEnabled)
        setTextColor(if (peqEnabled) Palette.ACCENT else Palette.SECONDARY)
        gravity = Gravity.CENTER
        minWidth = dp(76)
        minimumHeight = dp(48)
        setPadding(dp(12), 0, dp(12), 0)
        setOnClickListener {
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
    topStrip.addView(peqToggle)
    topStrip.addView(makeHairline(vertical = true))

    val slotScroll = android.widget.HorizontalScrollView(this).apply { isHorizontalScrollBarEnabled = false }
    val slotRow = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
    shortSlotNames.forEachIndexed { idx, name ->
        val active = idx == activeSlot
        val slotTv = TextView(this).apply {
            text = name
            textSize = 11.5f
            letterSpacing = 0.05f
            gravity = Gravity.CENTER
            applyTabular(bold = active)
            setTextColor(if (active) Palette.ACCENT else Palette.SECONDARY)
            setBackgroundColor(if (active) Palette.SURFACE else Palette.BG)
            minWidth = dp(68)
            minimumHeight = dp(48)
            setPadding(dp(10), 0, dp(10), 0)
            setOnClickListener {
                if (activeSlot == idx) return@setOnClickListener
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
        }
        slotTabViews[idx] = slotTv
        slotRow.addView(slotTv, LinearLayout.LayoutParams(WRAP_CONTENT, dp(48)))
    }
    slotScroll.addView(slotRow, LinearLayout.LayoutParams(WRAP_CONTENT, dp(48)))
    topStrip.addView(slotScroll, LinearLayout.LayoutParams(0, dp(48), 1f))
    tabContent.addView(topStrip, LinearLayout.LayoutParams(MATCH_PARENT, dp(48)))
    tabContent.addView(makeHairline())

    if (!liveIsDsd && liveSampleRateHz >= 705600L && peqEnabled) {
        tabContent.addView(TextView(this).apply {
            text = "Warning: 768 kHz with many bands may crackle"
            textSize = 12f
            setTextColor(Color.parseColor("#E05263"))
            setPadding(dp(12), dp(6), dp(12), dp(6))
        })
        tabContent.addView(makeHairline())
    }

    // 2. Hero Edge-to-Edge Response Graph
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
    tabContent.addView(curve, LinearLayout.LayoutParams(MATCH_PARENT, computeGraphHeightPx()))
    tabContent.addView(makeHairline())

    // 3. Adaptive Band Selector Grid (1 row for 3/5, 2 rows for 7/10, 4 rows of 4 for 16; all >= 48dp)
    val bandRows: List<IntRange> = when (visibleBands) {
        3 -> listOf(0..2)
        5 -> listOf(0..4)
        7 -> listOf(0..3, 4..6)
        16 -> listOf(0..3, 4..7, 8..11, 12..15)
        else -> listOf(0..4, 5..9)
    }
    for (range in bandRows) {
        val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        val count = range.last - range.first + 1
        for ((pos, bIdx) in range.withIndex()) {
            val cell = makeBandCell(bIdx)
            bandCellViews[bIdx] = cell
            row.addView(cell, LinearLayout.LayoutParams(0, dp(48), 1f))
            if (pos < count - 1) row.addView(makeHairline(vertical = true))
        }
        tabContent.addView(row, LinearLayout.LayoutParams(MATCH_PARENT, dp(48)))
        tabContent.addView(makeHairline())
    }

    // 4. Large Scrub / Tap-to-Type Parameter Row: GAIN | FREQ | Q (74dp)
    val paramRow = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }

    val gCell = ScrubValueCell(this, "Gain").apply {
        onScrubDelta = { dx ->
            ensureEditableSlot()
            val cur = slots[activeSlot].bands[selectedBand]
            cur.gainDb = (((cur.gainDb + dx * 0.04f) * 10f).roundToInt() / 10f).coerceIn(-15f, 15f)
            onBandEditedLive()
        }
        onScrubEnd = { refreshBandGridHighlight() }
        onTap = {
            val cur = slots[activeSlot].bands[selectedBand]
            showNumericInputDialog("Band ${selectedBand + 1} Gain", "dB", cur.gainDb, -15f, 15f, 1) { v ->
                ensureEditableSlot()
                slots[activeSlot].bands[selectedBand].gainDb = v
                onBandEditedLive()
                refreshBandGridHighlight()
            }
        }
    }
    val fCell = ScrubValueCell(this, "Freq").apply {
        onScrubDelta = { dx ->
            ensureEditableSlot()
            val cur = slots[activeSlot].bands[selectedBand]
            val norm = (PeqDefaults.freqToNorm(cur.freqHz.toDouble()) + dx * 0.0018f).coerceIn(0f, 1f)
            cur.freqHz = PeqDefaults.normToFreq(norm).roundToInt().toFloat().coerceIn(20f, 20000f)
            onBandEditedLive()
        }
        onTap = {
            val cur = slots[activeSlot].bands[selectedBand]
            showNumericInputDialog("Band ${selectedBand + 1} Frequency", "Hz", cur.freqHz, 20f, 20000f, 0) { v ->
                ensureEditableSlot()
                slots[activeSlot].bands[selectedBand].freqHz = v
                onBandEditedLive()
            }
        }
    }
    val qC = ScrubValueCell(this, "Q").apply {
        onScrubDelta = { dx ->
            ensureEditableSlot()
            val cur = slots[activeSlot].bands[selectedBand]
            val next = (cur.q * (1f + dx * 0.004f)).coerceIn(0.20f, 12.0f)
            cur.q = (next * 100f).roundToInt() / 100f
            onBandEditedLive()
        }
        onTap = {
            val cur = slots[activeSlot].bands[selectedBand]
            showNumericInputDialog("Band ${selectedBand + 1} Q Factor", "", cur.q, 0.20f, 12.0f, 2) { v ->
                ensureEditableSlot()
                slots[activeSlot].bands[selectedBand].q = v
                onBandEditedLive()
            }
        }
    }
    gainCell = gCell; freqCell = fCell; qCell = qC

    paramRow.addView(gCell, LinearLayout.LayoutParams(0, dp(74), 1f))
    paramRow.addView(makeHairline(vertical = true))
    paramRow.addView(fCell, LinearLayout.LayoutParams(0, dp(74), 1f))
    paramRow.addView(makeHairline(vertical = true))
    paramRow.addView(qC, LinearLayout.LayoutParams(0, dp(74), 1f))
    tabContent.addView(paramRow, LinearLayout.LayoutParams(MATCH_PARENT, dp(74)))
    tabContent.addView(makeHairline())

    // 5. Filter Type (opens bottom sheet) + Zero Band (48dp)
    val typeRow = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
    val curBand = s.bands[selectedBand]
    val typeBtn = makeValueRow("Filter Type", curBand.type.label) {
        val b = slots[activeSlot].bands[selectedBand]
        val types = BandType.entries.map { it.label }.toTypedArray()
        showChoiceSheet("Band ${selectedBand + 1} Filter Type", types, b.type.id) { pos ->
            ensureEditableSlot()
            slots[activeSlot].bands[selectedBand].type = BandType.fromId(pos)
            sendBandAsync(selectedBand, slots[activeSlot].bands[selectedBand])
            renderCurrentTab()
        }
    }
    val zeroBtn = TextView(this).apply {
        text = "ZERO"
        textSize = 11.5f
        letterSpacing = 0.05f
        applyTabular()
        setTextColor(Palette.SECONDARY)
        gravity = Gravity.CENTER
        minWidth = dp(58)
        minimumHeight = dp(48)
        setOnClickListener {
            ensureEditableSlot()
            slots[activeSlot].bands[selectedBand].gainDb = 0f
            onBandEditedLive()
            refreshBandGridHighlight()
        }
    }
    val defBtn = TextView(this).apply {
        text = "DEF"
        textSize = 11.5f
        letterSpacing = 0.05f
        applyTabular()
        setTextColor(Palette.ACCENT)
        gravity = Gravity.CENTER
        minWidth = dp(52)
        minimumHeight = dp(48)
        setOnClickListener {
            ensureEditableSlot()
            val defFreq = PeqDefaults.defaultFreqs[selectedBand]
            val defBand = PeqBand(BandType.PEAK, defFreq, 0f, 1.41f, 0)
            slots[activeSlot].bands[selectedBand] = defBand
            eqView?.bands = slots[activeSlot].bands
            eqView?.invalidate()
            sendBandAsync(selectedBand, defBand)
            renderCurrentTab()
            Toast.makeText(context, "B${selectedBand + 1} reset to ${defFreq.toInt()} Hz default", Toast.LENGTH_SHORT).show()
        }
    }
    val chBtn = TextView(this).apply {
        val chVal = curBand.ch.coerceIn(0, 2)
        text = chLabels[chVal]
        textSize = 12f
        letterSpacing = 0.06f
        applyTabular(bold = chVal != 0)
        setTextColor(if (chVal != 0) Palette.ACCENT else Palette.SECONDARY)
        gravity = Gravity.CENTER
        minWidth = dp(48)
        minimumHeight = dp(48)
        setOnClickListener {
            ensureEditableSlot()
            val b = slots[activeSlot].bands[selectedBand]
            b.ch = (b.ch + 1) % 3
            sendBandAsync(selectedBand, b)
            renderCurrentTab()
        }
    }
    typeRow.addView(typeBtn, LinearLayout.LayoutParams(0, dp(48), 1f))
    typeRow.addView(makeHairline(vertical = true))
    typeRow.addView(chBtn, LinearLayout.LayoutParams(dp(48), dp(48)))
    typeRow.addView(makeHairline(vertical = true))
    typeRow.addView(zeroBtn, LinearLayout.LayoutParams(dp(58), dp(48)))
    typeRow.addView(makeHairline(vertical = true))
    typeRow.addView(defBtn, LinearLayout.LayoutParams(dp(52), dp(48)))
    tabContent.addView(typeRow, LinearLayout.LayoutParams(MATCH_PARENT, dp(48)))
    tabContent.addView(makeHairline())

    refreshEqParamCells()

    // 6. Secondary DSP Section
    tabContent.addView(makeSectionLabel("DSP"))
    tabContent.addView(makeHairline())

    val preC = ScrubValueCell(this, "Preamp", horizontalRow = true).apply {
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
    tabContent.addView(preC)
    tabContent.addView(makeHairline())

    val balC = ScrubValueCell(this, "L/R Balance", horizontalRow = true).apply {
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
    tabContent.addView(balC)
    tabContent.addView(makeHairline())

    val wLabel = when (stereoWidthPct) {
        0 -> "0% (Mono)"
        100 -> "100% (Normal)"
        else -> "$stereoWidthPct%"
    }
    tabContent.addView(makeValueRow("Stereo Width (Default 100%)", wLabel) {
        showRangeSheet("Stereo Width (0%=Mono, 100%=Normal, 200%=Wide)", stereoWidthPct, 0, 200, { "$it%" }, detentVal = 100, snapRadius = 6) { v ->
            stereoWidthPct = v; sendExtDspAsync(); renderCurrentTab()
        }
    })
    tabContent.addView(makeHairline())

    val lLabel = if (loudnessPct == 0) "0% (Off)" else "$loudnessPct%"
    tabContent.addView(makeValueRow("ISO 226 Loudness (Default 0%)", lLabel) {
        showRangeSheet("ISO 226 Loudness (0%=Off)", loudnessPct, 0, 100, { "$it%" }) { v ->
            loudnessPct = v; sendExtDspAsync(); renderCurrentTab()
        }
    })
    tabContent.addView(makeHairline())

    tabContent.addView(makeValueRow("Reset DSP Defaults", "Width 100% / Off") {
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
    })
    tabContent.addView(makeHairline())

    tabContent.addView(makeValueRow("Crossfeed", xfeedLabels.getOrElse(s.crossfeed) { "Off" }) {
        showChoiceSheet("Crossfeed", xfeedLabels, slots[activeSlot].crossfeed) { pos ->
            ensureEditableSlot()
            slots[activeSlot].crossfeed = pos
            sendPreampAsync()
            renderCurrentTab()
        }
    })
    tabContent.addView(makeHairline())

    tabContent.addView(makeSwitchRow("Auto-HR", s.autoHeadroom) { c ->
        ensureEditableSlot(); slots[activeSlot].autoHeadroom = c; sendPreampAsync()
    })
    tabContent.addView(makeHairline())

    tabContent.addView(makeSwitchRow("Soft Clip", s.softClip) { c ->
        ensureEditableSlot(); slots[activeSlot].softClip = c; sendPreampAsync()
    })
    tabContent.addView(makeHairline())

    tabContent.addView(makeSwitchRow("Protect Slots", protectSlots) { c -> protectSlots = c })
    tabContent.addView(makeHairline())

    val bandLabels = PeqDefaults.bandCountChoices.map { "$it Bands" }.toTypedArray()
    val curBandChoice = PeqDefaults.bandCountChoices.indexOf(visibleBands).coerceAtLeast(0)
    tabContent.addView(makeValueRow("Active Bands", "$visibleBands Bands") {
        showChoiceSheet("Active PEQ Bands", bandLabels, curBandChoice) { pos ->
            updateVisibleBands(PeqDefaults.bandCountChoices[pos])
        }
    })
    tabContent.addView(makeHairline())

    tabContent.addView(makeValueRow("Import Squiglink / APO", "Paste", accentValue = true) {
        showApoImportDialog()
    })
    tabContent.addView(makeHairline())

    tabContent.addView(makeValueRow("Flatten Slot", "Reset 0 dB") {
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
    })
    tabContent.addView(makeHairline())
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
            cornerRadius = dp(4).toFloat()
        }
    }
    // Auto-prefill from clipboard if it already looks like Squiglink / Equalizer APO text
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
    dlg.window?.setBackgroundDrawable(GradientDrawable().apply {
        setColor(Palette.SURFACE)
        setStroke(dp(1), Palette.HAIRLINE)
        cornerRadius = dp(4).toFloat()
    })
    dlg.show()
    dlg.getButton(AlertDialog.BUTTON_POSITIVE)?.setTextColor(Palette.ACCENT)
    dlg.getButton(AlertDialog.BUTTON_NEUTRAL)?.setTextColor(Palette.TEXT)
    dlg.getButton(AlertDialog.BUTTON_NEGATIVE)?.setTextColor(Palette.SECONDARY)
}

private fun MainActivity.makeBandCell(idx: Int): LinearLayout {
    val isSel = idx == selectedBand
    val b = slots[activeSlot].bands[idx]
    val isActive = b.type != BandType.BYPASS && abs(b.gainDb) >= 0.05f
    return LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        gravity = Gravity.CENTER_HORIZONTAL
        setBackgroundColor(if (isSel) Palette.SURFACE else Palette.BG)
        setOnClickListener {
            if (selectedBand != idx) {
                selectedBand = idx
                eqView?.selectedBand = idx
                eqView?.invalidate()
                renderCurrentTab()
            }
        }

        addView(View(context).apply {
            tag = "topBar"
            setBackgroundColor(if (isSel) Palette.ACCENT else Color.TRANSPARENT)
        }, LinearLayout.LayoutParams(MATCH_PARENT, dp(2)))

        addView(TextView(context).apply {
            tag = "num"
            text = "${idx + 1}"
            textSize = 14f
            applyTabular(bold = isSel)
            gravity = Gravity.CENTER
            setTextColor(if (isSel) Palette.ACCENT else if (isActive) Palette.TEXT else Palette.SECONDARY)
        }, LinearLayout.LayoutParams(MATCH_PARENT, 0, 1f))

        addView(View(context).apply {
            tag = "pip"
            setBackgroundColor(if (isActive) (if (isSel) Palette.ACCENT else Palette.SECONDARY) else Color.TRANSPARENT)
        }, LinearLayout.LayoutParams(dp(12), dp(2)).apply { bottomMargin = dp(5) })
    }
}

internal fun MainActivity.refreshBandGridHighlight() {
    val s = slots[activeSlot]
    for (i in 0 until PeqDefaults.NUM_BANDS) {
        val cell = bandCellViews[i] as? LinearLayout ?: continue
        val isSel = i == selectedBand
        val b = s.bands[i]
        val isActive = b.type != BandType.BYPASS && abs(b.gainDb) >= 0.05f
        cell.setBackgroundColor(if (isSel) Palette.SURFACE else Palette.BG)
        cell.findViewWithTag<View>("topBar")?.setBackgroundColor(if (isSel) Palette.ACCENT else Color.TRANSPARENT)
        cell.findViewWithTag<TextView>("num")?.apply {
            applyTabular(bold = isSel)
            setTextColor(if (isSel) Palette.ACCENT else if (isActive) Palette.TEXT else Palette.SECONDARY)
        }
        cell.findViewWithTag<View>("pip")?.setBackgroundColor(
            if (isActive) (if (isSel) Palette.ACCENT else Palette.SECONDARY) else Color.TRANSPARENT
        )
    }
}

internal fun MainActivity.refreshEqParamCells() {
    val b = slots[activeSlot].bands[selectedBand]
    gainCell?.setValue("%+.1f dB".format(b.gainDb))
    val freqStr = if (b.freqHz >= 1000f) "%.2fk".format(b.freqHz / 1000f) else "%.0f Hz".format(b.freqHz)
    freqCell?.setValue(freqStr)
    qCell?.setValue("%.2f".format(b.q))
}

internal fun MainActivity.onBandEditedLive() {
    val cur = slots[activeSlot].bands[selectedBand]
    eqView?.bands = slots[activeSlot].bands
    eqView?.invalidate()
    refreshEqParamCells()
    sendBandAsync(selectedBand, cur)
}
