package io.github.ddyakovlev1.voicebridge.dictation

import io.github.ddyakovlev1.voicebridge.dictation.ButtonState.Confirm
import io.github.ddyakovlev1.voicebridge.dictation.ButtonState.Idle
import io.github.ddyakovlev1.voicebridge.dictation.ButtonState.Loading
import io.github.ddyakovlev1.voicebridge.dictation.ButtonState.Message
import io.github.ddyakovlev1.voicebridge.dictation.ButtonState.Processing
import io.github.ddyakovlev1.voicebridge.dictation.ButtonState.Recording

/**
 * Состояния кнопки: чистая логика без Android. Каждый вход возвращает команды для службы;
 * `Render` приходит только когда то, что рисуется, действительно изменилось.
 * Текст приходит уже очищенным (`Cleanup.clean` + `forInsertion` — на стороне службы).
 * Время — миллисекунды от общей точки; службе нужно звать [tick] к моменту [deadline].
 */
class DictationMachine(private var mode: InsertMode, private val confirmTimeoutMs: Long = 10_000) {
    private class Pending(val text: String, val fieldId: Long, val deadlineMs: Long)

    private var visible = false
    private var field: Long? = null
    private var recordingField: Long? = null
    private val jobs = LinkedHashMap<Long, Long>() // задача → поле, где начиналась запись
    private var nextJobId = 1L
    private var loading = false
    private var pending: Pending? = null
    private var message: Message? = null
    private var rendered: ButtonState? = null

    fun fieldFocused(fieldId: Long?): List<Command> {
        val out = ArrayList<Command>()
        if (fieldId == null) {
            pending = null
            field = null
            if (!visible) return out
            if (recordingField != null) {
                recordingField = null
                out += Command.CancelRecording
            }
            visible = false
            rendered = null
            out += Command.Hide
            return out
        }
        if (fieldId != field) pending = null
        field = fieldId
        if (!visible) {
            visible = true
            rendered = null
            out += Command.Show
        }
        return out + render()
    }

    fun gesture(g: Gesture, t: Long): List<Command> {
        val out = ArrayList<Command>()
        expire(t)
        when (g) {
            Gesture.HoldStart -> {
                val current = field
                if (!visible || current == null || recordingField != null) return emptyList()
                pending = null
                message = null
                recordingField = current
                out += Command.StartRecording
            }
            Gesture.HoldEnd -> out += stopRecording() ?: return emptyList()
            Gesture.HoldCancel -> {
                if (recordingField == null) return emptyList()
                recordingField = null
                out += Command.CancelRecording
            }
            Gesture.Tap -> {
                val ready = pending
                if (ready != null && visible && state() is Confirm && ready.fieldId == field) {
                    pending = null
                    out += Command.Insert(ready.fieldId, ready.text)
                }
            }
            is Gesture.DragBy -> return emptyList()
        }
        return out + render()
    }

    /** Модель начала грузиться. */
    fun modelLoading(): List<Command> {
        loading = true
        return render()
    }

    fun modelLoaded(): List<Command> {
        loading = false
        return render()
    }

    fun recognized(jobId: Long, text: String, t: Long): List<Command> {
        val jobField = jobs.remove(jobId) ?: return emptyList()
        loading = false
        expire(t)
        val out = ArrayList<Command>()
        if (text.isNotBlank()) {
            when (mode) {
                // ушедшее поле — буфер обмена: в чужое поле вставлять нельзя
                InsertMode.DIRECT -> out += Command.Insert(if (jobField == field) jobField else null, text)
                InsertMode.CONFIRM ->
                    if (jobField == field) pending = Pending(text, jobField, t + confirmTimeoutMs)
            }
        }
        return out + render()
    }

    /** Запись ушла в распознавание, но вставлять нечего (тишина, слишком коротко). */
    fun discarded(jobId: Long): List<Command> {
        jobs.remove(jobId) ?: return emptyList()
        loading = false
        return render()
    }

    fun failed(jobId: Long, message: String, t: Long): List<Command> {
        jobs.remove(jobId) ?: return emptyList()
        loading = false
        this.message = Message(message, true, t + MESSAGE_MS)
        return render()
    }

    /** Запись не началась (нет разрешения, микрофон занят): ошибка, запись закончена. */
    fun recordingFailed(message: String, t: Long): List<Command> {
        recordingField = null
        this.message = Message(message, true, t + MESSAGE_MS)
        return render()
    }

    fun showMessage(text: String, isError: Boolean, t: Long): List<Command> {
        message = Message(text, isError, t + MESSAGE_MS)
        return render()
    }

    /** Запись дошла до предела длины: как отпускание. */
    fun recordingLimit(t: Long): List<Command> {
        expire(t)
        return (stopRecording() ?: return emptyList()) + render()
    }

    fun tick(t: Long): List<Command> {
        expire(t)
        return render()
    }

    fun setMode(mode: InsertMode): List<Command> {
        if (mode == this.mode) return emptyList()
        this.mode = mode
        pending = null
        return render()
    }

    /** Когда позвать [tick]; `null` — таймер не нужен. */
    fun deadline(): Long? = listOfNotNull(pending?.deadlineMs, message?.untilMs).minOrNull()

    private fun stopRecording(): List<Command>? {
        val started = recordingField ?: return null
        recordingField = null
        val jobId = nextJobId++
        jobs[jobId] = started
        return listOf(Command.StopAndRecognize(jobId, started))
    }

    private fun expire(t: Long) {
        if (pending?.let { t >= it.deadlineMs } == true) pending = null
        if (message?.let { t >= it.untilMs } == true) message = null
    }

    private fun state(): ButtonState {
        message?.let { if (recordingField == null) return it }
        val confirm = pending
        return when {
            recordingField != null -> Recording()
            loading -> Loading
            jobs.isNotEmpty() -> Processing
            confirm != null -> Confirm(confirm.text, confirm.deadlineMs)
            else -> Idle
        }
    }

    private fun render(): List<Command> {
        if (!visible) return emptyList()
        val now = state()
        if (now == rendered) return emptyList()
        rendered = now
        return listOf(Command.Render(now))
    }

    companion object {
        const val MESSAGE_MS = 3_000L
    }
}
