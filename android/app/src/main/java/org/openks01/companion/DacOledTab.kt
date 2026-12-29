package org.openks01.companion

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

    tabContent.addView(makeValueRow("Volume Mode", volModeNames.getOrElse(volMode) { "Independent HW" }) {
        showChoiceSheet("Volume Mode", volModeNames, volMode) { pos ->
            volMode = pos; sendVolCfgAsync(); renderCurrentTab()
        }
    })
    tabContent.addView(makeHairline())

    tabContent.addView(makeValueRow("Max Volume", "$maxVol%") {
        showRangeSheet("Max Volume", maxVol, 10, 100, { "$it%" }) { v ->
            maxVol = v; updateVolumeRow(); sendVolCfgAsync(); renderCurrentTab()
        }
    })
    tabContent.addView(makeHairline())

    tabContent.addView(makeValueRow("Startup Volume", "$startupVol%") {
        showRangeSheet("Startup Volume", startupVol, 0, maxVol, { "$it%" }) { v ->
            startupVol = v; sendVolCfgAsync(); renderCurrentTab()
        }
    })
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

    tabContent.addView(makeValueRow("DPLL Bandwidth", "$dpllBw") {
        showRangeSheet("DPLL Bandwidth", dpllBw, 0, 15, { "$it" }) { v ->
            dpllBw = v; sendDacAsync(); renderCurrentTab()
        }
    })
    tabContent.addView(makeHairline())

    tabContent.addView(makeSwitchRow("Anti-Standby", antiStandby) { c ->
        antiStandby = c; sendDacAsync()
    })
    tabContent.addView(makeHairline())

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
    tabContent.addView(previewWrap)
    tabContent.addView(makeHairline())

    tabContent.addView(makeSwitchRow("OLED Power", oledEnabled) { c ->
        oledEnabled = c; sendOledAsync()
    })
    tabContent.addView(makeHairline())

    tabContent.addView(makeValueRow("Scroll Speed", marqueeSpeeds.getOrElse(oledMarquee) { "Slow (Smooth)" }) {
        showChoiceSheet("Scroll Speed", marqueeSpeeds, oledMarquee) { pos ->
            oledMarquee = pos; sendOledAsync(); renderCurrentTab()
        }
    })
    tabContent.addView(makeHairline())

    tabContent.addView(makeValueRow("Brightness", "$oledBrightness / 255") {
        showRangeSheet("Brightness", oledBrightness, 10, 255, { "$it / 255" }) { v ->
            oledBrightness = v; sendOledAsync(); renderCurrentTab()
        }
    })
    tabContent.addView(makeHairline())

    tabContent.addView(makeValueRow("Timeout", if (oledTimeout == 0) "Never" else "${oledTimeout}s") {
        showRangeSheet("OLED Timeout", oledTimeout, 0, 120, { if (it == 0) "Never" else "${it}s" }) { v ->
            oledTimeout = v; sendOledAsync(); renderCurrentTab()
        }
    })
    tabContent.addView(makeHairline())

    tabContent.addView(makeSwitchRow("Flip 180", oledFlip) { c ->
        oledFlip = c; sendOledAsync()
    })
    tabContent.addView(makeHairline())
}
