// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
package org.openks01.companion

import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.ln
import kotlin.math.log10
import kotlin.math.pow
import kotlin.math.sin
import kotlin.math.sqrt

enum class BandType(val id: Int, val label: String) {
    BYPASS(0, "Bypass"),
    PEAK(1, "Peak"),
    LOW_SHELF(2, "Low Shelf"),
    HIGH_SHELF(3, "High Shelf"),
    LOW_PASS(4, "Low Pass"),
    HIGH_PASS(5, "High Pass");

    companion object {
        fun fromId(id: Int): BandType = entries.firstOrNull { it.id == id } ?: PEAK
    }
}

data class PeqBand(
    var type: BandType = BandType.PEAK,
    var freqHz: Float = 1000f,
    var gainDb: Float = 0f,
    var q: Float = 1.41f,
    var ch: Int = 0 // 0=Both, 1=L, 2=R
)

data class PresetSlot(
    val name: String,
    var preampDb: Float = 0f,
    var balanceDb: Float = 0f,
    var softClip: Boolean = true,
    var autoHeadroom: Boolean = false,
    var crossfeed: Int = 0,
    val bands: Array<PeqBand>
)

data class ApoImportResult(
    val preampDb: Float,
    val bands: Array<PeqBand>,
    val activeCount: Int
)

object PeqDefaults {
    const val NUM_BANDS = 16
    const val NUM_SLOTS = 8
    val defaultFreqs = floatArrayOf(
        32f, 50f, 80f, 125f, 200f, 315f, 500f, 800f,
        1250f, 2000f, 3150f, 5000f, 7000f, 9000f, 12000f, 16000f
    )
    val bandCountChoices = intArrayOf(3, 5, 7, 10, 16)

    fun flatBands(): Array<PeqBand> =
        Array(NUM_BANDS) { i -> PeqBand(BandType.PEAK, defaultFreqs[i], 0f, 1.41f, 0) }

    fun defaultSlots(): Array<PresetSlot> {
        val warm = flatBands()
        warm[0] = PeqBand(BandType.LOW_SHELF, 85f, 2.5f, 0.71f)
        warm[3] = PeqBand(BandType.PEAK, 200f, 0.8f, 0.90f)
        warm[7] = PeqBand(BandType.PEAK, 3200f, -1.0f, 1.40f)
        warm[9] = PeqBand(BandType.PEAK, 10000f, 0.6f, 1.00f)

        val vocal = flatBands()
        vocal[3] = PeqBand(BandType.PEAK, 220f, -1.0f, 0.90f)
        vocal[6] = PeqBand(BandType.PEAK, 1800f, 1.5f, 1.20f)
        vocal[7] = PeqBand(BandType.PEAK, 3500f, 1.8f, 1.50f)
        vocal[9] = PeqBand(BandType.HIGH_SHELF, 10000f, 1.5f, 0.71f)

        val bass = flatBands()
        bass[0] = PeqBand(BandType.LOW_SHELF, 95f, 4.0f, 0.71f)
        bass[4] = PeqBand(BandType.PEAK, 250f, -0.8f, 1.00f)

        val air = flatBands()
        air[11] = PeqBand(BandType.PEAK, 5500f, 1.0f, 1.50f)
        air[14] = PeqBand(BandType.HIGH_SHELF, 11000f, 2.5f, 0.71f)

        return arrayOf(
            PresetSlot("Flat Ref", 0f, 0f, true, false, 0, flatBands()),
            PresetSlot("Warm Harman", -2.5f, 0f, true, false, 0, warm),
            PresetSlot("Vocal Detail", -2.0f, 0f, true, false, 0, vocal),
            PresetSlot("User Custom", 0f, 0f, true, false, 0, flatBands()),
            PresetSlot("Bass Lift", -4.0f, 0f, true, false, 0, bass),
            PresetSlot("Air Detail", -2.5f, 0f, true, false, 0, air),
            PresetSlot("Studio Neutral", 0f, 0f, true, false, 0, flatBands()),
            PresetSlot("User 2", 0f, 0f, true, false, 0, flatBands())
        )
    }

    fun minBandsForSlot(bands: Array<PeqBand>): Int {
        var highest = 1
        for (i in bands.indices.reversed()) {
            val b = bands[i]
            if (b.type != BandType.BYPASS && kotlin.math.abs(b.gainDb) >= 0.05f) {
                highest = i + 1
                break
            }
        }
        return bandCountChoices.firstOrNull { it >= highest } ?: NUM_BANDS
    }

    private fun parseFloatLoose(tok: String): Float? =
        tok.trim().replace(',', '.').toFloatOrNull()

    fun parseApoText(text: String): ApoImportResult? {
        var preamp = 0f
        val bands = flatBands()
        var idx = 0
        var sawPreamp = false

        for (raw in text.lineSequence()) {
            val line = raw.substringBefore('#').trim()
            if (line.isEmpty()) continue
            val lower = line.lowercase()
            if (lower.startsWith("preamp:")) {
                val firstTok = line.substring(7).trim().split(Regex("\\s+")).firstOrNull()
                firstTok?.let(::parseFloatLoose)?.let {
                    preamp = it.coerceIn(-12f, 6f)
                    sawPreamp = true
                }
                continue
            }
            if (!lower.startsWith("filter")) continue
            val after = line.substringAfter(':', "").trim()
            if (after.isEmpty()) continue
            val toks = after.split(Regex("\\s+"))
            if (toks.size < 4) continue
            if (toks[0].equals("OFF", ignoreCase = true)) continue
            val start = if (toks[0].equals("ON", ignoreCase = true)) 1 else 0
            if (start >= toks.size) continue

            val type = when (toks[start].uppercase()) {
                "PK", "PEQ", "PEAK" -> BandType.PEAK
                "LSC", "LS", "LSQ", "LOWSHELF" -> BandType.LOW_SHELF
                "HSC", "HS", "HSQ", "HIGHSHELF" -> BandType.HIGH_SHELF
                "LP", "LPQ", "LOWPASS" -> BandType.LOW_PASS
                "HP", "HPQ", "HIGHPASS" -> BandType.HIGH_PASS
                else -> continue
            }

            var freq: Float? = null
            var gain = 0f
            var q = 1.41f
            var t = start + 1
            while (t < toks.size) {
                when {
                    toks[t].equals("Fc", ignoreCase = true) && t + 1 < toks.size -> {
                        freq = parseFloatLoose(toks[t + 1]); t += 2
                    }
                    toks[t].equals("Gain", ignoreCase = true) && t + 1 < toks.size -> {
                        parseFloatLoose(toks[t + 1])?.let { gain = it }; t += 2
                    }
                    toks[t].equals("Q", ignoreCase = true) && t + 1 < toks.size -> {
                        parseFloatLoose(toks[t + 1])?.let { q = it }; t += 2
                    }
                    else -> t += 1
                }
            }
            if (freq != null && idx < NUM_BANDS) {
                bands[idx] = PeqBand(
                    type = type,
                    freqHz = freq.coerceIn(20f, 20000f),
                    gainDb = gain.coerceIn(-15f, 15f),
                    q = q.coerceIn(0.20f, 12.0f)
                )
                idx++
            }
        }
        if (idx == 0 && !sawPreamp) return null
        return ApoImportResult(preamp, bands, idx)
    }

    fun bandResponseDb(b: PeqBand, freq: Double, fs: Double = 48000.0): Double {
        if (b.type == BandType.BYPASS) return 0.0
        if (b.type in listOf(BandType.PEAK, BandType.LOW_SHELF, BandType.HIGH_SHELF) && kotlin.math.abs(b.gainDb) < 0.01f) {
            return 0.0
        }
        val a = 10.0.pow(b.gainDb.toDouble() / 40.0)
        val w0 = 2.0 * PI * b.freqHz.toDouble().coerceIn(20.0, fs * 0.48) / fs
        val cosw = cos(w0)
        val sinw = sin(w0)
        val q = b.q.toDouble().coerceAtLeast(0.05)
        val alpha = sinw / (2.0 * q)

        val b0: Double; val b1: Double; val b2: Double
        val a0: Double; val a1: Double; val a2: Double
        when (b.type) {
            BandType.PEAK -> {
                b0 = 1.0 + alpha * a; b1 = -2.0 * cosw; b2 = 1.0 - alpha * a
                a0 = 1.0 + alpha / a; a1 = -2.0 * cosw; a2 = 1.0 - alpha / a
            }
            BandType.LOW_SHELF -> {
                val t = 2.0 * sqrt(a) * alpha
                b0 = a * ((a + 1.0) - (a - 1.0) * cosw + t)
                b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cosw)
                b2 = a * ((a + 1.0) - (a - 1.0) * cosw - t)
                a0 = (a + 1.0) + (a - 1.0) * cosw + t
                a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cosw)
                a2 = (a + 1.0) + (a - 1.0) * cosw - t
            }
            BandType.HIGH_SHELF -> {
                val t = 2.0 * sqrt(a) * alpha
                b0 = a * ((a + 1.0) + (a - 1.0) * cosw + t)
                b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cosw)
                b2 = a * ((a + 1.0) + (a - 1.0) * cosw - t)
                a0 = (a + 1.0) - (a - 1.0) * cosw + t
                a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cosw)
                a2 = (a + 1.0) - (a - 1.0) * cosw - t
            }
            BandType.LOW_PASS -> {
                b0 = (1.0 - cosw) * 0.5; b1 = 1.0 - cosw; b2 = (1.0 - cosw) * 0.5
                a0 = 1.0 + alpha; a1 = -2.0 * cosw; a2 = 1.0 - alpha
            }
            BandType.HIGH_PASS -> {
                b0 = (1.0 + cosw) * 0.5; b1 = -(1.0 + cosw); b2 = (1.0 + cosw) * 0.5
                a0 = 1.0 + alpha; a1 = -2.0 * cosw; a2 = 1.0 - alpha
            }
            BandType.BYPASS -> return 0.0
        }

        val w = 2.0 * PI * freq / fs
        val c1 = cos(w); val s1 = sin(w)
        val c2 = cos(2.0 * w); val s2 = sin(2.0 * w)
        val nb0 = b0 / a0; val nb1 = b1 / a0; val nb2 = b2 / a0
        val na1 = a1 / a0; val na2 = a2 / a0
        val nr = nb0 + nb1 * c1 + nb2 * c2
        val ni = -(nb1 * s1 + nb2 * s2)
        val dr = 1.0 + na1 * c1 + na2 * c2
        val di = -(na1 * s1 + na2 * s2)
        val mag2 = (nr * nr + ni * ni) / (dr * dr + di * di + 1e-18)
        return 10.0 * log10(mag2.coerceAtLeast(1e-12))
    }

    fun totalResponseDb(bands: Array<PeqBand>, preampDb: Float, enabled: Boolean, freq: Double): Double {
        if (!enabled) return 0.0
        var sum = preampDb.toDouble()
        for (b in bands) sum += bandResponseDb(b, freq)
        return sum
    }

    fun freqToNorm(freq: Double): Float {
        val lo = ln(20.0); val hi = ln(20000.0)
        return ((ln(freq.coerceIn(20.0, 20000.0)) - lo) / (hi - lo)).toFloat()
    }

    fun normToFreq(norm: Float): Float {
        val lo = ln(20.0); val hi = ln(20000.0)
        return kotlin.math.exp(lo + norm.coerceIn(0f, 1f) * (hi - lo)).toFloat()
    }
}
