package io.github.ddyakovlev1.voicebridge.dictation

/** Что жест кнопки сообщает наружу. Координаты — экранные, в пикселях. */
sealed interface Gesture {
    /** Кнопку ведут пальцем: сдвинуть окно на (dx, dy) от предыдущей точки. */
    data class DragBy(val dx: Float, val dy: Float) : Gesture

    /** Удержание на месте дошло до порога: начать запись. */
    data object HoldStart : Gesture

    /** Палец отпущен во время записи: остановить и распознать. */
    data object HoldEnd : Gesture

    /** Палец ушёл далеко от кнопки (или касание прервала система): запись отменена. */
    data object HoldCancel : Gesture

    /** Короткое касание. */
    data object Tap : Gesture
}
