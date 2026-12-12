package io.github.ddyakovlev1.voicebridge.asr

import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.ln
import kotlin.math.log10
import kotlin.math.max
import kotlin.math.min
import kotlin.math.pow
import kotlin.math.sin
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class MelFeaturesTest {
    @Test
    fun constantsMatchTheModelInput() {
        assertEquals(16000, MelFeatures.SAMPLE_RATE)
        assertEquals(64, MelFeatures.N_MELS)
    }

    @Test
    fun frameCountIsWindowAndHopArithmetic() {
        // (16000 - 320) / 160 + 1 = 99
        val mel = MelFeatures.compute(FloatArray(16000))
        assertEquals(64, mel.size)
        assertTrue(mel.all { it.size == 99 })
        // ровно одно окно — один кадр; (479 - 320) / 160 + 1 = 1; 480 даёт два
        assertEquals(1, MelFeatures.compute(FloatArray(320))[0].size)
        assertEquals(1, MelFeatures.compute(FloatArray(479))[0].size)
        assertEquals(2, MelFeatures.compute(FloatArray(480))[0].size)
    }

    @Test
    fun tooShortInputGivesNoFrames() {
        val mel = MelFeatures.compute(FloatArray(319))
        assertEquals(64, mel.size)
        assertTrue(mel.all { it.isEmpty() })
        assertTrue(MelFeatures.compute(FloatArray(0)).all { it.isEmpty() })
    }

    @Test
    fun silenceIsTheLogOfTheFloor() {
        val expected = ln(1e-9).toFloat() // энергия зажата снизу 1e-9
        for (row in MelFeatures.compute(FloatArray(1600))) {
            for (value in row) assertEquals(expected, value, 1e-4f)
        }
    }

    @Test
    fun matchesANaiveDftWithHtkFilters() {
        val samples = FloatArray(1000) { (0.3 * sin(it * 0.37) + 0.2 * cos(it * 1.91) + 0.05 * sin(it * 0.011)).toFloat() }
        val mel = MelFeatures.compute(samples)
        val frames = (samples.size - 320) / 160 + 1
        assertEquals(frames, mel[0].size)

        val points = (0..65).map { melToHz(hzToMel(8000.0) * it / 65.0) }
        for (t in 0 until frames) {
            val x = DoubleArray(320) { n ->
                samples[t * 160 + n] * (0.5 - 0.5 * cos(2.0 * PI * n / 320.0))
            }
            val power = DoubleArray(161) { k ->
                var re = 0.0
                var im = 0.0
                for (n in 0 until 320) {
                    re += x[n] * cos(2.0 * PI * k * n / 320.0)
                    im -= x[n] * sin(2.0 * PI * k * n / 320.0)
                }
                re * re + im * im
            }
            for (m in 0 until 64) {
                val (low, center, high) = Triple(points[m], points[m + 1], points[m + 2])
                var energy = 0.0
                for (bin in 0 until 161) {
                    val hz = 8000.0 * bin / 160.0
                    val weight = max(min((hz - low) / (center - low), (high - hz) / (high - center)), 0.0)
                    energy += weight * power[bin]
                }
                val expected = ln(min(max(energy, 1e-9), 1e9))
                assertEquals(expected.toFloat(), mel[m][t], 2e-3f, "мел $m, кадр $t")
            }
        }
    }

    private fun hzToMel(hz: Double) = 2595.0 * log10(1.0 + hz / 700.0)
    private fun melToHz(mel: Double) = 700.0 * (10.0.pow(mel / 2595.0) - 1.0)
}
