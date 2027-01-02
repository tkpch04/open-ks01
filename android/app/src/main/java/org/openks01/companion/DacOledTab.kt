// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
package org.openks01.companion

import android.content.Intent
import android.provider.Settings
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.LinearLayout
import android.widget.Toast

internal fun MainActivity.renderDacOledTab() {
    // 1-tap optimal Android / Apple Music row
    tabContent.addView(makeValueRow("Android / Apple Music Preset", "Apply", accentValue = true) {
        volMode = 1
        dacFilter = 4
        antiStandby = true
        softRamp = true
        sendVolCfgAsync()
        sendDacAsync()
        renderCurrentTab()
        Toast.makeText(this, "Independent HW + Slow Min Phase applied", Toast.LENGTH_SHORT).show()
    })
    tabContent.addView(makeHairline())

    // VOLUME
    tabContent.addView(makeSectionLabel("Volume"))
    tabContent.addView(makeHairline())

    tabContent.addView(makeValueRow("Volume Mode", volModeNames.getOrElse(volMode and 0x01) { "Independent HW" }) {
        showChoiceSheet("Volume Mode", volModeNames, volMode and 0x01) { pos ->
            volMode = (pos and 0x01) or (volMode and 0x80); sendVolCfgAsync(); renderCurrentTab()
        }
    })
    tabContent.addView(makeHairline())
    tabContent.addView(makeSwitchRow("Logarithmic Curve (x^3 IEM)", (volMode and 0x80) != 0) { on ->
        volMode = (volMode and 0x01) or (if (on) 0x80 else 0); sendVolCfgAsync()
    })
    tabContent.addView(makeHairline())

    tabContent.addView(makeInlineSlideRow(
        "Max Volume", maxVol, 10, 100, { "$it%" },
        onLiveChange = { v, fin ->
            maxVol = v
            if (startupVol > maxVol) startupVol = maxVol
            updateVolumeRow()
            sendVolCfgAsync()
            if (fin) renderCurrentTab()
        },
        onTap = {
            showRangeSheet("Max Volume", maxVol, 10, 100, { "$it%" }) { v ->
                maxVol = v; updateVolumeRow(); sendVolCfgAsync(); renderCurrentTab()
            }
        }
    ))
    tabContent.addView(makeHairline())

    tabContent.addView(makeInlineSlideRow(
        "Startup Volume", startupVol, 0, maxVol, { "$it%" },
        onLiveChange = { v, _ ->
            startupVol = v
            sendVolCfgAsync()
        },
        onTap = {
            showRangeSheet("Startup Volume", startupVol, 0, maxVol, { "$it%" }) { v ->
                startupVol = v; sendVolCfgAsync(); renderCurrentTab()
            }
        }
    ))
    tabContent.addView(makeHairline())

    tabContent.addView(makeSwitchRow("Soft Volume Ramp", softRamp) { c ->
        softRamp = c; sendVolCfgAsync()
    })
    tabContent.addView(makeHairline())

    // DAC
    tabContent.addView(makeSectionLabel("ES9038Q2M DAC"))
    tabContent.addView(makeHairline())

    tabContent.addView(makeValueRow("Digital Filter", filterNames.getOrElse(dacFilter) { "Slow Min Phase (Warm)" }) {
        showChoiceSheet("Digital Filter", filterNames, dacFilter) { pos ->
            dacFilter = pos; sendDacAsync(); renderCurrentTab()
        }
    })
    tabContent.addView(makeHairline())

    tabContent.addView(makeInlineSlideRow(
        "DPLL Bandwidth", dpllBw, 0, 15, { "$it" },
        onLiveChange = { v, _ ->
            dpllBw = v
            sendDacAsync()
        },
        onTap = {
            showRangeSheet("DPLL Bandwidth", dpllBw, 0, 15, { "$it" }) { v ->
                dpllBw = v; sendDacAsync(); renderCurrentTab()
            }
        }
    ))
    tabContent.addView(makeHairline())

    tabContent.addView(makeSwitchRow("Anti-Standby", antiStandby) { c ->
        antiStandby = c; sendDacAsync()
    })
    tabContent.addView(makeHairline())

    tabContent.addView(makeSwitchRow("Sample-Rate Auto-Profile", rateProfileEn) { c ->
        rateProfileEn = c; sendExtDspAsync(); renderCurrentTab()
    })
    tabContent.addView(makeHairline())
    if (rateProfileEn) {
        val tiers = arrayOf("<= 48 kHz", "88.2 - 192 kHz", ">= 352.8 kHz")
        for (t in 0..2) {
            val fName = filterNames.getOrElse(profFilter[t]) { "Fast Linear" }
            tabContent.addView(makeValueRow("${tiers[t]} Filter", fName) {
                showChoiceSheet("${tiers[t]} Filter", filterNames, profFilter[t]) { pos ->
                    profFilter[t] = pos; sendExtDspAsync(); renderCurrentTab()
                }
            })
            tabContent.addView(makeHairline())
            tabContent.addView(makeInlineSlideRow(
                "${tiers[t]} DPLL", profDpll[t], 0, 15, { "$it" },
                onLiveChange = { v, _ ->
                    profDpll[t] = v
                    sendExtDspAsync()
                },
                onTap = {
                    showRangeSheet("${tiers[t]} DPLL", profDpll[t], 0, 15, { "$it" }) { v ->
                        profDpll[t] = v; sendExtDspAsync(); renderCurrentTab()
                    }
                }
            ))
            tabContent.addView(makeHairline())
        }
    }

    // OLED
    tabContent.addView(makeSectionLabel("OLED Display"))
    tabContent.addView(makeHairline())

    val previewWrap = LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        setPadding(dp(12), dp(10), dp(12), dp(6))
    }
    val live = buildOledLiveState()
    for (r in 0..1) {
        val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        for (c in 0..2) {
            val idx = r * 3 + c
            val tile = OledPreviewTile(this, idx, oledModes[idx]).apply {
                bind(live, idx == oledMode)
                setOnClickListener {
                    oledMode = idx
                    oledEnabled = true
                    sendOledAsync()
                    refreshOledPreviewTiles()
                }
            }
            oledTiles[idx] = tile
            row.addView(tile, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply {
                if (c < 2) rightMargin = dp(8)
            })
        }
        previewWrap.addView(row, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(8) })
    }
    val row3 = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
    for (c in 0..2) {
        val idx = 6 + c
        val tile = OledPreviewTile(this, idx, oledModes[idx]).apply {
            bind(live, oledMode == idx)
            setOnClickListener {
                oledMode = idx
                oledEnabled = true
                sendOledAsync()
                refreshOledPreviewTiles()
            }
        }
        oledTiles[idx] = tile
        row3.addView(tile, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply {
            if (c < 2) rightMargin = dp(8)
        })
    }
    previewWrap.addView(row3, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(8) })
    tabContent.addView(previewWrap)
    tabContent.addView(makeHairline())

    tabContent.addView(makeValueRow("Custom Art Editor & Screensaver", "Open") {
        showCustomArtDialog()
    })
    tabContent.addView(makeHairline())

    tabContent.addView(makeValueRow("Widget Builder & Clock Sync", "Open") {
        showWidgetsDialog()
    })
    tabContent.addView(makeHairline())

    tabContent.addView(makeSwitchRow("OLED Power", oledEnabled) { c ->
        oledEnabled = c; sendOledAsync()
    })
    tabContent.addView(makeHairline())

    val showTitleOn = MediaBridgeService.isShowTitleEnabled(this)
    tabContent.addView(makeSwitchRow("Show Title (Now Playing)", showTitleOn) { c ->
        MediaBridgeService.setShowTitleEnabled(this, c)
        if (c && !MediaBridgeService.isEnabled(this)) {
            Toast.makeText(this, "Enable OpenKS01 in Notification Access (Android 13+: App Info > ... > Allow restricted settings)", Toast.LENGTH_LONG).show()
            startActivity(Intent(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS))
        }
        updateOnboardRow()
        renderCurrentTab()
    })
    tabContent.addView(makeHairline())

    val hasAccess = MediaBridgeService.isEnabled(this)
    val curTrack = MediaBridgeService.current?.oledString().orEmpty()
    val syncLabel = when {
        !hasAccess -> "Grant Access"
        !showTitleOn -> "Off"
        curTrack.isNotBlank() -> "Sync Now"
        else -> "Sync Title"
    }
    val rowTitle = if (curTrack.isNotBlank() && showTitleOn) {
        "Title: $curTrack"
    } else {
        "Send Title to OLED"
    }
    tabContent.addView(makeValueRow(rowTitle, syncLabel, accentValue = showTitleOn) {
        if (!MediaBridgeService.isEnabled(this)) {
            startActivity(Intent(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS))
            return@makeValueRow
        }
        if (!MediaBridgeService.isShowTitleEnabled(this)) {
            MediaBridgeService.setShowTitleEnabled(this, true)
        }
        val sent = MediaBridgeService.resyncNow(this, force = true)
        val msg = if (!sent.isNullOrBlank()) "Title sent: $sent" else "No active music title found"
        Toast.makeText(this, msg, Toast.LENGTH_SHORT).show()
        renderCurrentTab()
    })
    tabContent.addView(makeHairline())

    tabContent.addView(makeValueRow("Scroll Speed", marqueeSpeeds.getOrElse(oledMarquee) { "Slow (Smooth)" }) {
        showChoiceSheet("Scroll Speed", marqueeSpeeds, oledMarquee) { pos ->
            oledMarquee = pos; sendOledAsync(); renderCurrentTab()
        }
    })
    tabContent.addView(makeHairline())

    tabContent.addView(makeInlineSlideRow(
        "Brightness", oledBrightness, 10, 255, { "$it / 255" },
        onLiveChange = { v, _ ->
            oledBrightness = v
            sendOledAsync()
        },
        onTap = {
            showRangeSheet("Brightness", oledBrightness, 10, 255, { "$it / 255" }) { v ->
                oledBrightness = v; sendOledAsync(); renderCurrentTab()
            }
        }
    ))
    tabContent.addView(makeHairline())

    tabContent.addView(makeInlineSlideRow(
        "Timeout", oledTimeout, 0, 120, { if (it == 0) "Never" else "${it}s" },
        onLiveChange = { v, _ ->
            oledTimeout = v
            sendOledAsync()
        },
        onTap = {
            showRangeSheet("OLED Timeout", oledTimeout, 0, 120, { if (it == 0) "Never" else "${it}s" }) { v ->
                oledTimeout = v; sendOledAsync(); renderCurrentTab()
            }
        }
    ))
    tabContent.addView(makeHairline())

    tabContent.addView(makeSwitchRow("Flip 180", oledFlip) { c ->
        oledFlip = c; sendOledAsync()
    })
    tabContent.addView(makeHairline())
}
