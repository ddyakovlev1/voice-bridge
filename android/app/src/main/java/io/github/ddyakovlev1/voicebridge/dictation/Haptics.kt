package io.github.ddyakovlev1.voicebridge.dictation

/** Какой отклик нужен: нажатие кнопки или отпускание (запись ушла в распознавание). */
enum class HapticKind { Press, Release }

/**
 * Что вибрировать, без `android.*`: служба переводит это в `VibrationEffect`. `id` — значения констант
 * `VibrationEffect` числами (сверяются на эмуляторе тестом `HapticConstantsTest`).
 */
sealed interface HapticSpec {
    /** `VibrationEffect.startComposition().addPrimitive(id, scale)`, API 30+. */
    data class Primitive(val id: Int, val scale: Float) : HapticSpec

    /** `VibrationEffect.createPredefined(id)`, API 29+. */
    data class Predefined(val id: Int) : HapticSpec

    /** `VibrationEffect.createOneShot(ms, amplitude)`; amplitude -1 — `DEFAULT_AMPLITUDE`. */
    data class OneShot(val ms: Long, val amplitude: Int) : HapticSpec
}

/** Выбор отклика по возможностям телефона; все константы силы и длительности — здесь. */
object HapticPlan {
    // значения VibrationEffect.*
    const val PRIMITIVE_CLICK = 1
    const val PRIMITIVE_TICK = 7
    const val EFFECT_TICK = 2
    const val EFFECT_HEAVY_CLICK = 5
    const val DEFAULT_AMPLITUDE = -1

    // подбираются по живому телефону
    private const val PRESS_SCALE = 1.0f
    private const val RELEASE_SCALE = 0.6f
    private const val PRESS_PULSE_MS = 20L
    private const val RELEASE_PULSE_MS = 10L
    private const val FULL_AMPLITUDE = 255

    fun choose(kind: HapticKind, sdk: Int, primitivesSupported: Boolean, amplitudeControl: Boolean): HapticSpec {
        val press = kind == HapticKind.Press
        if (sdk >= 30 && primitivesSupported) {
            return if (press) HapticSpec.Primitive(PRIMITIVE_CLICK, PRESS_SCALE) else HapticSpec.Primitive(PRIMITIVE_TICK, RELEASE_SCALE)
        }
        if (sdk >= 29) {
            return HapticSpec.Predefined(if (press) EFFECT_HEAVY_CLICK else EFFECT_TICK)
        }
        return HapticSpec.OneShot(
            if (press) PRESS_PULSE_MS else RELEASE_PULSE_MS,
            if (amplitudeControl) FULL_AMPLITUDE else DEFAULT_AMPLITUDE,
        )
    }
}
