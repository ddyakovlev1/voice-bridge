package io.github.ddyakovlev1.voicebridge.asr

import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.ln
import kotlin.math.log10
import kotlin.math.max
import kotlin.math.min
import kotlin.math.pow
import kotlin.math.sin

/**
 * Лог-мел-признаки в том виде, в каком их ждёт GigaAM-v4 (повторяет `src/asr/features.rs`):
 * окно и n_fft 320, шаг 160, 64 мела HTK, 0–8000 Гц, без нормировки.
 */
object MelFeatures {
    const val SAMPLE_RATE = 16000
    const val N_MELS = 64
    private const val WINDOW = 320
    private const val HOP = 160
    private const val BINS = WINDOW / 2 + 1 // 161
    private const val HALF = WINDOW / 2 // 160

    /** Периодическое окно Ханна. */
    private val hann = DoubleArray(WINDOW) { 0.5 - 0.5 * cos(2.0 * PI * it / WINDOW) }

    /** cos и sin(2πkn/N) для k, n = 0..HALF: таблицы ДПФ на 320 точек. */
    private val cosTable = Array(BINS) { k -> DoubleArray(HALF + 1) { n -> cos(2.0 * PI * ((k * n) % WINDOW) / WINDOW) } }
    private val sinTable = Array(BINS) { k -> DoubleArray(HALF + 1) { n -> sin(2.0 * PI * ((k * n) % WINDOW) / WINDOW) } }

    /** `N_MELS` строк по `BINS` весов: треугольники HTK без нормировки. */
    private val filters: Array<DoubleArray> = run {
        fun hzToMel(hz: Double) = 2595.0 * log10(1.0 + hz / 700.0)
        fun melToHz(mel: Double) = 700.0 * (10.0.pow(mel / 2595.0) - 1.0)
        val top = hzToMel(8000.0)
        val points = DoubleArray(N_MELS + 2) { melToHz(top * it / (N_MELS + 1)) }
        Array(N_MELS) { m ->
            val (low, center, high) = Triple(points[m], points[m + 1], points[m + 2])
            DoubleArray(BINS) { bin ->
                val hz = 8000.0 * bin / (BINS - 1)
                max(min((hz - low) / (center - low), (high - hz) / (high - center)), 0.0)
            }
        }
    }

    /** Матрица `N_MELS` × число кадров; короче одного окна кадров нет. */
    fun compute(samples: FloatArray): Array<FloatArray> {
        if (samples.size < WINDOW) return Array(N_MELS) { FloatArray(0) }
        val frames = (samples.size - WINDOW) / HOP + 1
        val mel = Array(N_MELS) { FloatArray(frames) }
        val x = DoubleArray(WINDOW)
        val sum = DoubleArray(HALF + 1)
        val diff = DoubleArray(HALF + 1)
        val power = DoubleArray(BINS)
        for (t in 0 until frames) {
            val start = t * HOP
            for (n in 0 until WINDOW) x[n] = samples[start + n] * hann[n]
            // вещественный вход: X[k] раскладывается на сумму и разность симметричных отсчётов
            sum[0] = x[0]
            diff[0] = 0.0
            for (n in 1 until HALF) {
                sum[n] = x[n] + x[WINDOW - n]
                diff[n] = x[n] - x[WINDOW - n]
            }
            sum[HALF] = x[HALF]
            diff[HALF] = 0.0
            for (k in 0 until BINS) {
                val c = cosTable[k]
                val s = sinTable[k]
                var re = x[0] + if (k % 2 == 0) x[HALF] else -x[HALF]
                var im = 0.0
                for (n in 1 until HALF) {
                    re += sum[n] * c[n]
                    im -= diff[n] * s[n]
                }
                power[k] = re * re + im * im
            }
            for (m in 0 until N_MELS) {
                val filter = filters[m]
                var energy = 0.0
                for (bin in 0 until BINS) energy += filter[bin] * power[bin]
                mel[m][t] = ln(min(max(energy, 1e-9), 1e9)).toFloat()
            }
        }
        return mel
    }
}
