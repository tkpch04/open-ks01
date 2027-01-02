// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
package org.openks01.companion

import android.app.AlertDialog
import android.content.Context
import android.graphics.drawable.GradientDrawable
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView

object HandbookDialog {
    private val sections = listOf(
        "Audio & PEQ Glossary" to listOf(
            "PEQ" to "Adjusts specific frequency bands to tune IEM/headphone sound.",
            "Freq (Hz)" to "Pitch to adjust: 20-250 Hz bass, 250-4k mids, 4k-20k treble.",
            "Gain (dB)" to "How much louder (+) or quieter (-) that frequency becomes.",
            "Q (Quality)" to "Bell width: low Q (0.5-1) = wide/gentle, high Q (3-10) = sharp notch.",
            "Peak / LShf / HShf" to "Peak = bell boost/cut. Shelf = lifts/lowers below or above Freq.",
            "LPF / HPF" to "Low/High Pass: rolls off frequencies above or below Freq.",
            "ST / L / R" to "Stereo (both ears), Left ear only, or Right ear only.",
            "Preamp (dB)" to "Global gain before EQ. Lower it to match boosts so audio never clips.",
            "Auto-Headroom" to "Automatically lowers preamp by peak EQ boost to prevent distortion.",
            "Soft Clip" to "Gentle analog-style limiter instead of harsh digital clipping.",
            "L/R Balance" to "Shifts sound slightly left or right for channel/ear balance.",
            "Stereo Width" to "0% = mono, 100% = natural bypass, 200% = wider stage.",
            "ISO Loudness" to "Adds subtle bass/treble contour at quiet listening levels.",
            "Crossfeed" to "Mixes a tiny bit of L/R to reduce IEM fatigue."
        ),
        "DAC & Volume Safety" to listOf(
            "Digital Filter" to "ES9038Q2M reconstruction filter. Subtle: try Fast Linear or Apodizing Fast.",
            "DPLL Bandwidth" to "Clock jitter tracking. Lower = tighter lock; higher = safer on noisy USB.",
            "Anti-Standby" to "Prevents DAC auto-mute sleep to reduce wake-up clicks.",
            "Rate Profile" to "Auto-switches Filter & DPLL by sample-rate tier.",
            "Synced OS Volume" to "Phone volume slider stays synced 1:1 with the DAC.",
            "Independent HW" to "DAC ignores OS volume. Best for exclusive-mode players.",
            "Logarithmic (IEM)" to "FW v52+: 160 linear-in-dB steps down to -80 dB (50% = -40 dB).",
            "Soft Ramp" to "Smoothly fades volume changes to avoid abrupt clicks.",
            "Max / Startup Vol" to "Hard ceiling and safe plug-in starting volume.",
            "PEQ Off Guard" to "Confirms before turning PEQ off if loudness jumps >= 1.5 dB."
        ),
        "OLED, USB & Recovery" to listOf(
            "16 / 24 / 32-bit" to "FW v51+ supports all three across 44.1 kHz to 768 kHz.",
            "Live Bit Depth" to "OLED shows 16B / 24B / 32B (PCM) or 1B (DSD).",
            "DSD / DoP" to "Native DSD (RAW_DATA) on Android/Linux. Lower volume before testing DSD.",
            "Save Flash" to "Changes apply live in RAM. Tap Save to persist across power cycles.",
            "Android 13-15 Hint" to "For Now Playing access: App Info > ... > Allow restricted settings.",
            "Recovery Mode" to "Remove IEMs, hold + button (near USB-C) while plugging in USB, then re-flash .ekf on Windows."
        ),
        "Touch Controls" to listOf(
            "PEQ Graph" to "Drag node for Freq/Gain. Pinch to adjust Q.",
            "Band Strip" to "Swipe horizontally across B1-B16 chips.",
            "Knobs" to "Drag vertically to turn. Tap to type exact value.",
            "Signal Path" to "Tap switch to bypass. Tap card to edit in bottom sheet."
        )
    )

    fun show(context: Context) {
        val dp = { v: Int -> (v * context.resources.displayMetrics.density).toInt() }
        val scroll = ScrollView(context)
        val wrap = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(Palette.SURFACE)
            setPadding(dp(18), dp(14), dp(18), dp(14))
        }
        for ((heading, rows) in sections) {
            wrap.addView(TextView(context).apply {
                text = heading
                textSize = 14f
                setTypeface(typeface, android.graphics.Typeface.BOLD)
                setTextColor(Palette.ACCENT)
                setPadding(0, dp(10), 0, dp(4))
            })
            for ((k, v) in rows) {
                wrap.addView(TextView(context).apply {
                    text = "$k  -  $v"
                    textSize = 12.5f
                    setTextColor(Palette.TEXT)
                    setPadding(0, dp(2), 0, dp(2))
                })
            }
        }
        scroll.addView(wrap, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
        val dlg = AlertDialog.Builder(context)
            .setTitle("OpenKS01 Handbook (v${Updater.currentVersion(context)})")
            .setView(scroll)
            .setPositiveButton("Close", null)
            .create()
        dlg.window?.setBackgroundDrawable(GradientDrawable().apply {
            setColor(Palette.SURFACE)
            setStroke(dp(1), Palette.HAIRLINE)
            cornerRadius = dp(6).toFloat()
        })
        dlg.show()
        dlg.getButton(AlertDialog.BUTTON_POSITIVE)?.setTextColor(Palette.ACCENT)
    }
}
