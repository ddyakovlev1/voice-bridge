package io.github.ddyakovlev1.voicebridge.ui

import kotlin.math.exp

/** Одно кольцо волны: [scale] — во сколько раз больше кнопки (1,0…1+maxGrow), [alpha] — 0…1. */
data class Ring(val scale: Float, val alpha: Float)

/**
 * Волны вокруг кнопки во время записи: чистая модель без `android.*`. Новое кольцо рождается
 * каждые [periodMs], живёт [lifeMs], растёт на [maxGrow] с замедлением к концу и гаснет.
 * Яркость колец — от сглаженной громкости: быстро растёт (атака), медленно спадает (около 300 мс).
 * Время — миллисекунды от любой общей точки.
 */
class Ripples(private val periodMs: Long, private val lifeMs: Long, private val maxGrow: Float) {
    private var running = false
    private var startedAt = 0L
    private var stoppedAt = 0L
    private var lastT = 0L
    private var lastLevelT = 0L
    private var smoothed = 0f
    private var any = false

    /** Нужны ли ещё кадры: идёт запись или кольца ещё не догорели (по последнему переданному времени). */
    val active: Boolean get() = running || (any && lastT < lastSpawn() + lifeMs)

    fun start(t: Long) {
        running = true
        any = true
        startedAt = t
        lastT = t
        lastLevelT = t
        smoothed = 0f
    }

    /** Новые кольца не рождаются; живые догорают. */
    fun stop() {
        if (!running) return
        running = false
        stoppedAt = lastT
    }

    /** Очередная громкость записи, 0…1, в момент [t]. */
    fun level(value: Float, t: Long) {
        val dt = maxOf(0L, t - lastLevelT).toFloat()
        val target = value.coerceIn(0f, 1f)
        val tau = if (target > smoothed) ATTACK_MS else DECAY_MS
        smoothed += (target - smoothed) * (1f - exp(-dt / tau))
        lastLevelT = t
        lastT = maxOf(lastT, t)
    }

    /** Сглаженная громкость, 0…1. */
    fun smoothedLevel(): Float = smoothed

    /** Кольца в момент [t], старые первыми. */
    fun rings(t: Long): List<Ring> {
        if (!any) return emptyList()
        lastT = t
        val end = if (running) t else minOf(t, stoppedAt)
        val first = maxOf(0L, Math.floorDiv(t - startedAt - lifeMs, periodMs) + 1)
        val last = Math.floorDiv(end - startedAt, periodMs)
        val base = BASE_ALPHA + ALPHA_GAIN * smoothed
        val out = ArrayList<Ring>()
        for (k in first..last) {
            val age = t - (startedAt + k * periodMs)
            if (age < 0 || age >= lifeMs) continue
            val p = age.toFloat() / lifeMs
            val grown = 1f - (1f - p) * (1f - p) * (1f - p) // замедление к концу
            val fadeIn = minOf(1f, p / FADE_IN)
            out += Ring(1f + maxGrow * grown, (base * fadeIn * (1f - p)).coerceIn(0f, 1f))
        }
        return out
    }

    /** Когда родилось последнее кольцо. */
    private fun lastSpawn(): Long {
        val end = if (running) lastT else stoppedAt
        return startedAt + Math.floorDiv(maxOf(0L, end - startedAt), periodMs) * periodMs
    }

    private companion object {
        const val ATTACK_MS = 40f
        const val DECAY_MS = 300f
        const val BASE_ALPHA = 0.25f
        const val ALPHA_GAIN = 0.55f

        /** Доля жизни, за которую кольцо проявляется: без вспышки при рождении. */
        const val FADE_IN = 0.12f
    }
}
