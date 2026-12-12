package io.github.ddyakovlev1.voicebridge.dictation

/** Что служба должна исполнить после очередного входа машины. */
sealed interface Command {
    data object Show : Command

    data object Hide : Command

    data object StartRecording : Command

    data class StopAndRecognize(val jobId: Long, val fieldId: Long) : Command

    data object CancelRecording : Command

    /** `fieldId == null` — вставить некуда, текст уходит в буфер обмена. */
    data class Insert(val fieldId: Long?, val text: String) : Command

    data class Render(val state: ButtonState) : Command
}
