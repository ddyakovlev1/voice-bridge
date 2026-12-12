package io.github.ddyakovlev1.voicebridge.dictation

/** Что рисует кнопка. `level` в [Recording] подставляет слой отрисовки, не машина. */
sealed interface ButtonState {
    data object Idle : ButtonState

    data class Recording(val level: Float = 0f) : ButtonState

    data object Loading : ButtonState

    data object Processing : ButtonState

    data class Confirm(val text: String, val deadlineMs: Long) : ButtonState

    data class Message(val text: String, val isError: Boolean, val untilMs: Long) : ButtonState
}
