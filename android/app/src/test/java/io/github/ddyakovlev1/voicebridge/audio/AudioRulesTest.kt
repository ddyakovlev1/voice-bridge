package io.github.ddyakovlev1.voicebridge.audio

import kotlin.math.PI
import kotlin.math.sin
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class AudioRulesTest {
    private fun tone(amplitude: Float, count: Int) =
        FloatArray(count) { amplitude * sin(2.0 * PI * 440.0 * it / 16000.0).toFloat() }

    @Test
    fun limitsMatchTheDesktopProgram() {
        assertEquals(300L, AudioRules.MIN_RECORDING_MS)
        assertEquals(300, AudioRules.MAX_SECONDS)
    }

    @Test
    fun silenceHasNoSound() {
        assertFalse(AudioRules.hasSound(FloatArray(16000)))
        assertFalse(AudioRules.hasSound(FloatArray(0)))
    }

    @Test
    fun aQuietHissBelowTheThresholdHasNoSound() {
        // постоянное значение: rms = 0,001 < 0,002
        assertFalse(AudioRules.hasSound(FloatArray(16000) { 0.001f }))
    }

    @Test
    fun aValueAtTheThresholdCountsAsSound() {
        // постоянное значение: rms = 0,002 (граница включена)
        assertTrue(AudioRules.hasSound(FloatArray(800) { 0.002f }))
    }

    @Test
    fun oneLoudWindowAmongSilenceIsEnough() {
        val samples = FloatArray(16000)
        for (i in 8000 until 8800) samples[i] = 0.5f
        assertTrue(AudioRules.hasSound(samples))
    }

    @Test
    fun theIncompleteLastWindowCounts() {
        // 800 отсчётов тишины и хвост из 10 громких: у хвоста rms = 0,5
        val samples = FloatArray(810)
        for (i in 800 until 810) samples[i] = 0.5f
        assertTrue(AudioRules.hasSound(samples))
    }

    @Test
    fun levelMapsMinus55dbToZeroAndMinus10dbToOne() {
        // rms постоянного сигнала равен его значению; -10 дБ = 0,316228, -55 дБ = 0,0017783
        assertEquals(1f, AudioRules.level(FloatArray(512) { 0.316228f }), 1e-3f)
        assertEquals(0f, AudioRules.level(FloatArray(512) { 0.0017783f }), 1e-3f)
        // -32,5 дБ ровно посередине шкалы
        assertEquals(0.5f, AudioRules.level(FloatArray(512) { 0.023713737f }), 1e-3f)
    }

    @Test
    fun levelIsClamped() {
        assertEquals(0f, AudioRules.level(FloatArray(512)))
        assertEquals(0f, AudioRules.level(FloatArray(0)))
        assertEquals(1f, AudioRules.level(tone(1f, 512)))
    }
}
