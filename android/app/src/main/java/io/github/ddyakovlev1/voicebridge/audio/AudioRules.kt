package io.github.ddyakovlev1.voicebridge.audio

import kotlin.math.log10
import kotlin.math.max
import kotlin.math.sqrt

/** Числа и правила записи, общие с программой для ПК (`src/audio/mod.rs`, `src/app/mod.rs`). */
object AudioRules {
    /** Запись короче этого выбрасывается. */
    const val MIN_RECORDING_MS = 300L

    /** Запись длиннее останавливается сама. */
    const val MAX_SECONDS = 300

    /** Тише этого в самом громком отрезке — тишина (около -54 дБ). */
    private const val SILENCE_RMS = 0.002f

    /** Окно проверки: 50 мс при 16 кГц. */
    private const val WINDOW = 16000 / 20

    private fun rms(samples: FloatArray, from: Int, to: Int): Float {
        if (to <= from) return 0f
        var sum = 0f
        for (i in from until to) sum += samples[i] * samples[i]
        return sqrt(sum / (to - from))
    }

    /** Есть ли в записи 16 кГц хоть что-то кроме тишины. */
    fun hasSound(samples: FloatArray): Boolean {
        var from = 0
        while (from < samples.size) {
            if (rms(samples, from, minOf(from + WINDOW, samples.size)) >= SILENCE_RMS) return true
            from += WINDOW
        }
        return false
    }

    /** Громкость для индикатора, 0..1: -55 дБ — ноль, -10 дБ — единица. */
    fun level(chunk: FloatArray): Float {
        val rms = rms(chunk, 0, chunk.size)
        return ((20f * log10(max(rms, 1e-6f)) + 55f) / 45f).coerceIn(0f, 1f)
    }
}
