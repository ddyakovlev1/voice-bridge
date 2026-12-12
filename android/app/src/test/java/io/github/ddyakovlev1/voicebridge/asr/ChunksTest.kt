package io.github.ddyakovlev1.voicebridge.asr

import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals

class ChunksTest {
    private val max = 25 * 16000 // 400000

    @Test
    fun shortRecordingIsOneChunk() {
        val samples = FloatArray(100_000) { 0.5f }
        val chunks = Chunks.split(samples)
        assertEquals(1, chunks.size)
        assertContentEquals(samples, chunks[0])
    }

    @Test
    fun exactlyTheLimitIsStillOneChunk() {
        assertEquals(listOf(max), Chunks.split(FloatArray(max) { 0.5f }).map { it.size })
    }

    @Test
    fun emptyInputGivesOneEmptyChunk() {
        assertEquals(listOf(0), Chunks.split(FloatArray(0)).map { it.size })
    }

    @Test
    fun cutsInTheMiddleOfTheQuietestStretch() {
        // 500000 отсчётов, тишина на [300000, 306400). Окна по 4800 с шагом 160 от 200000:
        // нулевая энергия у начал 300000..301600; из равных берётся самый поздний, 301600,
        // точка среза — его середина: 301600 + 2400 = 304000.
        val samples = FloatArray(500_000) { 0.5f }
        for (i in 300_000 until 306_400) samples[i] = 0f
        val chunks = Chunks.split(samples)
        assertEquals(listOf(304_000, 196_000), chunks.map { it.size })
    }

    @Test
    fun withoutPausesTheLatestPointWins() {
        // везде одинаковая энергия: берётся последнее окно, начало max - 4800 = 395200, срез 397600
        val chunks = Chunks.split(FloatArray(500_000) { 0.5f })
        assertEquals(listOf(397_600, 102_400), chunks.map { it.size })
    }

    @Test
    fun veryLongRecordingIsCutRepeatedly() {
        // 1000000 одинаковых отсчётов: срез 397600, остаток 602400 > max, ещё срез 397600, остаток 204800
        val chunks = Chunks.split(FloatArray(1_000_000) { 0.5f })
        assertEquals(listOf(397_600, 397_600, 204_800), chunks.map { it.size })
    }

    @Test
    fun chunksAreAContiguousSplitWithoutOverlap() {
        val samples = FloatArray(1_000_000) { (it % 997) / 997f }
        val chunks = Chunks.split(samples)
        assertEquals(1_000_000, chunks.sumOf { it.size })
        assertContentEquals(samples, chunks.reduce { a, b -> a + b })
        assertEquals(true, chunks.all { it.size <= max })
    }

    @Test
    fun quietWindowOutsideTheSecondHalfIsIgnored() {
        // тишина только в первой половине куска (до 200000): искать там нельзя
        val samples = FloatArray(500_000) { 0.5f }
        for (i in 10_000 until 60_000) samples[i] = 0f
        assertEquals(listOf(397_600, 102_400), Chunks.split(samples).map { it.size })
    }
}
