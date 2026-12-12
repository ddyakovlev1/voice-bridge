package io.github.ddyakovlev1.voicebridge.dictation

import kotlin.math.hypot

/**
 * Жест кнопки: чистая логика без Android. Время — миллисекунды от любой общей точки,
 * координаты — экранные пиксели; по образцу `hotkey::Recognizer` программы для ПК.
 *
 * Касание: сдвиг дальше `touchSlopPx` до [HOLD_DELAY_MS] — перетаскивание, запись не начнётся;
 * удержание на месте [HOLD_DELAY_MS] — запись; во время записи уход дальше 1,5 диаметра
 * от центра кнопки — отмена. Службе нужно звать [tick] к моменту [deadline].
 */
class GestureController(private val touchSlopPx: Float, private val buttonDiameterPx: Float) {
    private enum class Phase { IDLE, PRESSED, DRAGGING, RECORDING }

    private var phase = Phase.IDLE
    private var downAt = 0L
    private var downX = 0f
    private var downY = 0f
    private var lastX = 0f
    private var lastY = 0f
    private var centerX = 0f
    private var centerY = 0f

    /** [centerX], [centerY] — центр кнопки; по умолчанию точка касания. */
    fun down(x: Float, y: Float, t: Long, centerX: Float = x, centerY: Float = y): List<Gesture> {
        phase = Phase.PRESSED
        downAt = t
        downX = x
        downY = y
        lastX = x
        lastY = y
        this.centerX = centerX
        this.centerY = centerY
        return emptyList()
    }

    fun move(x: Float, y: Float, t: Long): List<Gesture> {
        val out = ArrayList<Gesture>()
        if (phase == Phase.PRESSED && holdElapsed(t)) {
            phase = Phase.RECORDING
            out += Gesture.HoldStart
        }
        when (phase) {
            Phase.PRESSED -> if (hypot(x - downX, y - downY) > touchSlopPx) {
                phase = Phase.DRAGGING
                out += Gesture.DragBy(x - lastX, y - lastY)
                lastX = x
                lastY = y
            }
            Phase.DRAGGING -> if (x != lastX || y != lastY) {
                out += Gesture.DragBy(x - lastX, y - lastY)
                lastX = x
                lastY = y
            }
            Phase.RECORDING -> if (hypot(x - centerX, y - centerY) > CANCEL_DISTANCE_FACTOR * buttonDiameterPx) {
                phase = Phase.IDLE
                out += Gesture.HoldCancel
            }
            Phase.IDLE -> {}
        }
        return out
    }

    fun up(x: Float, y: Float, t: Long): List<Gesture> {
        val out = when (phase) {
            Phase.PRESSED ->
                if (holdElapsed(t)) listOf(Gesture.HoldStart, Gesture.HoldEnd) else listOf(Gesture.Tap)
            Phase.RECORDING -> listOf(Gesture.HoldEnd)
            Phase.DRAGGING, Phase.IDLE -> emptyList()
        }
        phase = Phase.IDLE
        return out
    }

    fun tick(t: Long): List<Gesture> {
        if (phase == Phase.PRESSED && holdElapsed(t)) {
            phase = Phase.RECORDING
            return listOf(Gesture.HoldStart)
        }
        return emptyList()
    }

    /** Систему прервала касание (ACTION_CANCEL, окно пропало). */
    fun cancel(t: Long): List<Gesture> {
        val out = if (phase == Phase.RECORDING) listOf(Gesture.HoldCancel) else emptyList()
        phase = Phase.IDLE
        return out
    }

    /** Когда позвать [tick]; `null` — таймер не нужен. */
    fun deadline(): Long? = if (phase == Phase.PRESSED) downAt + HOLD_DELAY_MS else null

    private fun holdElapsed(t: Long) = t - downAt >= HOLD_DELAY_MS

    companion object {
        const val HOLD_DELAY_MS = 300L
        const val CANCEL_DISTANCE_FACTOR = 1.5f
    }
}
