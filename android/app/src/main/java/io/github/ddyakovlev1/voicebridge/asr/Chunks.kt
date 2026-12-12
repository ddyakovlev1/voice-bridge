package io.github.ddyakovlev1.voicebridge.asr

/** Нарезка длинной записи по паузам (повторяет `src/asr/chunks.rs`). */
object Chunks {
    /** Модель рассчитана на фразы не длиннее 25 с. */
    private const val MAX = 25 * MelFeatures.SAMPLE_RATE
    /** Паузу ищем во второй половине куска, чтобы не плодить обрывки. */
    private const val MIN = MAX / 2
    private const val STEP = MelFeatures.SAMPLE_RATE / 100
    /** Пауза — самые тихие 0,3 с. */
    private const val PAUSE = 30 * STEP

    fun split(samples: FloatArray): List<FloatArray> {
        val chunks = ArrayList<FloatArray>()
        var offset = 0
        while (samples.size - offset > MAX) {
            val cut = quietestPoint(samples, offset)
            chunks.add(samples.copyOfRange(offset, offset + cut))
            offset += cut
        }
        chunks.add(samples.copyOfRange(offset, samples.size))
        return chunks
    }

    /** Середина самого тихого отрезка первых [MAX] отсчётов; из равных берётся самый поздний. */
    private fun quietestPoint(samples: FloatArray, offset: Int): Int {
        var bestStart = -1
        var bestEnergy = Float.POSITIVE_INFINITY
        var start = MIN
        while (start <= MAX - PAUSE) {
            var energy = 0f
            for (i in offset + start until offset + start + PAUSE) energy += samples[i] * samples[i]
            if (energy <= bestEnergy) {
                bestEnergy = energy
                bestStart = start
            }
            start += STEP
        }
        return if (bestStart < 0) MAX else bestStart + PAUSE / 2
    }
}
