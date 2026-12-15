package io.github.ddyakovlev1.voicebridge.dictation

import kotlin.math.hypot

/**
 * Жест кнопки: чистая логика без Android. Время — миллисекунды от любой общей точки,
 * координаты — экранные пиксели; по образцу `hotkey::Recognizer` программы для ПК.
 *
 * Обычное касание: сдвиг дальше `touchSlopPx` до [HOLD_DELAY_MS] — перетаскивание, запись не начнётся;
 * удержание на месте [HOLD_DELAY_MS] — запись; во время записи уход дальше 1,5 диаметра
 * от центра кнопки — отмена. Службе нужно звать [tick] к моменту [deadline].
 *
 * Мгновенное касание (`instant`): запись начинается на самом `down`. Если палец в первые
 * [DRAG_WINDOW_MS] сдвинулся дальше порога — это перетаскивание: начатая запись выбрасывается
 * ([Gesture.HoldCancel]), кнопка едет за пальцем. Дальше окна — как обычная запись.
 * Звук пишется с касания, а вид записи служба показывает с [revealAt]: перетаскивание
 * не мелькает волнами.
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
    private var instant = false

    /**
     * [centerX], [centerY] — центр кнопки; по умолчанию точка касания. [instant] — начать запись
     * сразу, а не через [HOLD_DELAY_MS].
     */
    fun down(x: Float, y: Float, t: Long, centerX: Float = x, centerY: Float = y, instant: Boolean = false): List<Gesture> {
        downAt = t
        downX = x
        downY = y
        lastX = x
        lastY = y
        this.centerX = centerX
        this.centerY = centerY
        this.instant = instant
        if (instant) {
            phase = Phase.RECORDING
            return listOf(Gesture.HoldStart)
        }
        phase = Phase.PRESSED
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
            Phase.RECORDING -> if (instant && t - downAt < DRAG_WINDOW_MS && hypot(x - downX, y - downY) > touchSlopPx) {
                // сразу повёл пальцем: это не запись, а перетаскивание
                phase = Phase.DRAGGING
                out += Gesture.HoldCancel
                out += Gesture.DragBy(x - lastX, y - lastY)
                lastX = x
                lastY = y
            } else if (hypot(x - centerX, y - centerY) > CANCEL_DISTANCE_FACTOR * buttonDiameterPx) {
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

    /**
     * С какого момента показывать идущую запись. Мгновенная запись до конца [DRAG_WINDOW_MS] ещё
     * может оказаться перетаскиванием, поэтому её вид ждёт окна; `null` — показывать сразу.
     */
    fun revealAt(): Long? = if (phase == Phase.RECORDING && instant) downAt + DRAG_WINDOW_MS else null

    private fun holdElapsed(t: Long) = t - downAt >= HOLD_DELAY_MS

    companion object {
        const val HOLD_DELAY_MS = 300L

        /** В мгновенном режиме сдвиг в первые столько миллисекунд — перетаскивание. */
        const val DRAG_WINDOW_MS = 250L
        const val CANCEL_DISTANCE_FACTOR = 1.5f
    }
}
