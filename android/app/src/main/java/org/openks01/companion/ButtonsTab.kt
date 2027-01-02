// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
package org.openks01.companion

import android.graphics.Typeface
import android.text.TextUtils
import android.view.Gravity
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.widget.LinearLayout
import android.widget.TextView

internal fun MainActivity.renderButtonsTab() {
    tabContent.addView(makeSectionLabel("Quick Presets"))
    tabContent.addView(makeHairline())

    val presets = listOf(
        "Default" to intArrayOf(1, 4, 6, 2, 5, 3, 9, 14),
        "Media" to intArrayOf(1, 4, 1, 2, 5, 2, 3, 7),
        "Pure Audio" to intArrayOf(1, 6, 8, 2, 11, 12, 9, 13)
    )
    val pRow = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
    presets.forEachIndexed { idx, (name, map) ->
        val matched = btnMap.contentEquals(map)
        val tv = TextView(this).apply {
            text = name
            textSize = 13f
            applyTabular(bold = matched)
            gravity = Gravity.CENTER
            minimumHeight = dp(48)
            setBackgroundColor(if (matched) Palette.SURFACE else Palette.BG)
            setTextColor(if (matched) Palette.ACCENT else Palette.TEXT)
            setOnClickListener {
                map.copyInto(btnMap)
                markDirty()
                val snap = btnMap.copyOf()
                Ks01Service.usbExec.execute { hid.setButtonMap(snap) }
                renderCurrentTab()
            }
        }
        pRow.addView(tv, LinearLayout.LayoutParams(0, dp(48), 1f))
        if (idx < presets.lastIndex) pRow.addView(makeHairline(vertical = true))
    }
    tabContent.addView(pRow, LinearLayout.LayoutParams(MATCH_PARENT, dp(48)))
    tabContent.addView(makeHairline())

    // Gesture Matrix: Columns = RIGHT | LEFT | BOTH, Rows = SINGLE | DOUBLE | LONG
    tabContent.addView(makeSectionLabel("Gesture Matrix"))
    tabContent.addView(makeHairline())

    val colHeader = LinearLayout(this).apply {
        orientation = LinearLayout.HORIZONTAL
        setBackgroundColor(Palette.SURFACE)
    }
    val headers = arrayOf("", "RIGHT", "LEFT", "BOTH")
    val weights = floatArrayOf(0.75f, 1f, 1f, 1f)
    headers.forEachIndexed { c, h ->
        colHeader.addView(TextView(this).apply {
            text = h
            textSize = 10.5f
            letterSpacing = 0.08f
            typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
            setTextColor(Palette.SECONDARY)
            gravity = Gravity.CENTER
            minimumHeight = dp(38)
        }, LinearLayout.LayoutParams(0, dp(38), weights[c]))
        if (c < 3) colHeader.addView(makeHairline(vertical = true))
    }
    tabContent.addView(colHeader, LinearLayout.LayoutParams(MATCH_PARENT, dp(38)))
    tabContent.addView(makeHairline())

    val matrix = arrayOf(
        "SINGLE" to intArrayOf(0, 3, 6),
        "DOUBLE" to intArrayOf(1, 4, -1),
        "LONG"   to intArrayOf(2, 5, 7)
    )
    val colNames = arrayOf("Right", "Left", "Both")

    for ((gesture, indices) in matrix) {
        val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        row.addView(TextView(this).apply {
            text = gesture
            textSize = 10.5f
            letterSpacing = 0.07f
            typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
            setTextColor(Palette.SECONDARY)
            gravity = Gravity.CENTER
            setBackgroundColor(Palette.SURFACE)
        }, LinearLayout.LayoutParams(0, dp(58), weights[0]))
        row.addView(makeHairline(vertical = true))

        for (c in 0..2) {
            val mapIdx = indices[c]
            val cell = TextView(this).apply {
                gravity = Gravity.CENTER
                setPadding(dp(6), dp(6), dp(6), dp(6))
                maxLines = 2
                ellipsize = TextUtils.TruncateAt.END
                if (mapIdx < 0) {
                    text = "--"
                    textSize = 12f
                    setTextColor(Palette.MUTED_DIM)
                    setBackgroundColor(Palette.BG)
                } else {
                    val act = btnMap[mapIdx].coerceIn(0, btnActions.lastIndex)
                    text = btnActions[act]
                    textSize = 12f
                    applyTabular()
                    setTextColor(if (act == 0) Palette.SECONDARY else Palette.TEXT)
                    setBackgroundColor(Palette.BG)
                    setOnClickListener {
                        val title = "${colNames[c]} ${gesture.lowercase().replaceFirstChar { it.uppercase() }}"
                        showChoiceSheet(title, btnActions, btnMap[mapIdx]) { pos ->
                            btnMap[mapIdx] = pos
                            markDirty()
                            val snap = btnMap.copyOf()
                            Ks01Service.usbExec.execute { hid.setButtonMap(snap) }
                            renderCurrentTab()
                        }
                    }
                }
            }
            row.addView(cell, LinearLayout.LayoutParams(0, dp(58), weights[c + 1]))
            if (c < 2) row.addView(makeHairline(vertical = true))
        }
        tabContent.addView(row, LinearLayout.LayoutParams(MATCH_PARENT, dp(58)))
        tabContent.addView(makeHairline())
    }

    // Appearance: theme mode, custom color pickers, accent color, high contrast
    tabContent.addView(makeSectionLabel("Appearance"))
    tabContent.addView(makeHairline())

    val modeLabel = if (Palette.mode == 4) "Custom (${Palette.hex(Palette.customBg)})" else Palette.themeModes[Palette.mode]
    tabContent.addView(makeValueRow("Color Mode", modeLabel) {
        showChoiceSheet("Color Mode", Palette.themeModes, Palette.mode) { pos ->
            if (pos == 4) {
                showColorPickerSheet("Custom Background Color", Palette.customBg) { picked ->
                    Palette.save(this, 4, Palette.accentIdx, Palette.highContrast, customBgColor = picked)
                    recreatePreservingState()
                }
            } else {
                Palette.save(this, pos, Palette.accentIdx, Palette.highContrast)
                recreatePreservingState()
            }
        }
    })
    tabContent.addView(makeHairline())

    tabContent.addView(makeValueRow("Custom Background Picker", Palette.hex(Palette.BG)) {
        showColorPickerSheet("Custom Background Color", Palette.BG) { picked ->
            Palette.save(this, 4, Palette.accentIdx, Palette.highContrast, customBgColor = picked)
            recreatePreservingState()
        }
    })
    tabContent.addView(makeHairline())

    val accLabel = if (Palette.accentIdx == 6) "Custom (${Palette.hex(Palette.customAccent)})" else Palette.accentNames[Palette.accentIdx]
    tabContent.addView(makeValueRow("Accent Color", accLabel, accentValue = true) {
        showChoiceSheet("Accent Color", Palette.accentNames, Palette.accentIdx) { pos ->
            if (pos == 6) {
                showColorPickerSheet("Custom Accent Color", Palette.customAccent) { picked ->
                    Palette.save(this, Palette.mode, 6, Palette.highContrast, customAccentColor = picked)
                    recreatePreservingState()
                }
            } else {
                Palette.save(this, Palette.mode, pos, Palette.highContrast)
                recreatePreservingState()
            }
        }
    })
    tabContent.addView(makeHairline())

    tabContent.addView(makeValueRow("Custom Accent Picker", Palette.hex(Palette.ACCENT), accentValue = true) {
        showColorPickerSheet("Custom Accent Color", Palette.ACCENT) { picked ->
            Palette.save(this, Palette.mode, 6, Palette.highContrast, customAccentColor = picked)
            recreatePreservingState()
        }
    })
    tabContent.addView(makeHairline())

    tabContent.addView(makeSwitchRow("High Contrast", Palette.highContrast) { c ->
        Palette.save(this, Palette.mode, Palette.accentIdx, c)
        recreatePreservingState()
    })
    tabContent.addView(makeHairline())

    // App section: Quick Guide & Auto-Update check
    tabContent.addView(makeSectionLabel("App"))
    tabContent.addView(makeHairline())

    tabContent.addView(makeValueRow("Quick Guide (README)", "Open") {
        Updater.showWelcomeDialog(this)
    })
    tabContent.addView(makeHairline())

    tabContent.addView(makeValueRow("OpenKS01 Handbook", "Guide", accentValue = true) {
        HandbookDialog.show(this)
    })
    tabContent.addView(makeHairline())

    tabContent.addView(makeSwitchRow("Auto-Save to Flash (3s)", autoSaveFlash) { c ->
        autoSaveFlash = c
        getSharedPreferences("openks01_prefs", android.content.Context.MODE_PRIVATE)
            .edit().putBoolean("auto_save_flash", c).apply()
    })
    tabContent.addView(makeHairline())

    tabContent.addView(makeValueRow("Flash Firmware (.ekf)", "USB OTG", accentValue = true) {
        pickEkfToFlash()
    })
    tabContent.addView(makeHairline())

    tabContent.addView(makeValueRow("Check for Updates", "v${Updater.currentVersion(this)}", accentValue = true) {
        Updater.checkInBackground(this, manual = true)
    })
    tabContent.addView(makeHairline())
}
