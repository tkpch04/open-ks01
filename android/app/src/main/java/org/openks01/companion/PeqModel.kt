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
    var q: Float = 1.41f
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

object PeqDefaults {
    val defaultFreqs = floatArrayOf(32f, 64f, 125f, 250f, 500f, 1000f, 2000f, 4000f, 8000f, 12000f)

    fun flatBands(): Array<PeqBand> =
        Array(10) { i -> PeqBand(BandType.PEAK, defaultFreqs[i], 0f, 1.41f) }

    fun defaultSlots(): Array<PresetSlot> {
        val tame = flatBands()
        tame[0] = PeqBand(BandType.LOW_SHELF, 65f, 2.5f, 0.71f)
        tame[2] = PeqBand(BandType.PEAK, 250f, -0.5f, 1.20f)
        tame[5] = PeqBand(BandType.PEAK, 2200f, 1.5f, 1.40f)
        tame[6] = PeqBand(BandType.PEAK, 4500f, -1.0f, 2.00f)
        tame[7] = PeqBand(BandType.PEAK, 6400f, -1.5f, 2.50f)
        tame[8] = PeqBand(BandType.PEAK, 8000f, -4.5f, 2.80f)
        tame[9] = PeqBand(BandType.PEAK, 10500f, -2.5f, 3.50f)

        val warm = flatBands()
        warm[0] = PeqBand(BandType.LOW_SHELF, 80f, 3.5f, 0.71f)
        warm[2] = PeqBand(BandType.PEAK, 250f, -1.5f, 1.10f)
        warm[5] = PeqBand(BandType.PEAK, 2500f, 1.5f, 1.50f)
        warm[8] = PeqBand(BandType.PEAK, 8000f, -5.5f, 2.50f)
        warm[9] = PeqBand(BandType.PEAK, 11500f, -3.0f, 3.00f)

        return arrayOf(
            PresetSlot("KZ PR2 Tame", -3.0f, 0f, true, false, 0, tame),
            PresetSlot("KZ PR2 Warm", -4.0f, 0f, true, false, 0, warm),
            PresetSlot("User Custom", 0f, 0f, true, false, 0, flatBands()),
            PresetSlot("Flat Ref", 0f, 0f, false, false, 0, flatBands())
        )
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
