// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
package org.openks01.companion

enum class PathMode { DSD_DIRECT, DSP_BYPASS, DSP_ACTIVE }

enum class Station { SOURCE, USB, WIDTH, PREAMP_BAL, PEQ, LOUDNESS, CROSSFEED, SOFT_CLIP, DAC, OUTPUT }

val DSP_STATIONS = listOf(
    Station.WIDTH, Station.PREAMP_BAL, Station.PEQ,
    Station.LOUDNESS, Station.CROSSFEED, Station.SOFT_CLIP
)

/** Mirrors desktop evaluate_dsp_flags (signal_path_tab.rs) and the firmware DSP order. */
class PathFlags(val mode: PathMode, private val bypassed: Map<Station, Boolean>) {
    fun isBypassed(s: Station): Boolean = bypassed[s] ?: false
}

fun evaluatePathFlags(
    isDsd: Boolean,
    peqEnabled: Boolean,
    preampDb: Float,
    balanceDb: Float,
    autoHeadroom: Boolean,
    softClip: Boolean,
    crossfeed: Int,
    widthPct: Int,
    loudnessPct: Int,
    activeBands: Int
): PathFlags {
    val widthOn = !isDsd && widthPct != 100
    val preBalOn = !isDsd && peqEnabled &&
        (kotlin.math.abs(preampDb) >= 0.05f || kotlin.math.abs(balanceDb) >= 0.05f || autoHeadroom)
    val peqOn = !isDsd && peqEnabled && activeBands > 0
    val loudOn = !isDsd && loudnessPct > 0
    val xfeedOn = !isDsd && crossfeed > 0
    val clipOn = !isDsd && softClip && (peqEnabled || loudnessPct > 0)
    val trueBypass = !peqEnabled && crossfeed == 0 && loudnessPct == 0 && widthPct == 100
    val mode = when {
        isDsd -> PathMode.DSD_DIRECT
        trueBypass -> PathMode.DSP_BYPASS
        else -> PathMode.DSP_ACTIVE
    }
    return PathFlags(
        mode,
        mapOf(
            Station.WIDTH to !widthOn,
            Station.PREAMP_BAL to !preBalOn,
            Station.PEQ to !peqOn,
            Station.LOUDNESS to !loudOn,
            Station.CROSSFEED to !xfeedOn,
            Station.SOFT_CLIP to !clipOn
        )
    )
}

val XF_FULL_LABELS = arrayOf("Off", "Low 25%", "Med 40%", "High 55%")

fun fmtRate(hz: Long): String = when {
    hz <= 0L -> "unknown"
    hz % 1000L == 0L -> "${hz / 1000} kHz"
    else -> "%.1f kHz".format(hz / 1000.0)
}
