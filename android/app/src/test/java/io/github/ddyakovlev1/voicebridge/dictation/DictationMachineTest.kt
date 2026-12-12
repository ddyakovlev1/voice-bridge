package io.github.ddyakovlev1.voicebridge.dictation

import io.github.ddyakovlev1.voicebridge.dictation.ButtonState.Confirm
import io.github.ddyakovlev1.voicebridge.dictation.ButtonState.Idle
import io.github.ddyakovlev1.voicebridge.dictation.ButtonState.Loading
import io.github.ddyakovlev1.voicebridge.dictation.ButtonState.Message
import io.github.ddyakovlev1.voicebridge.dictation.ButtonState.Processing
import io.github.ddyakovlev1.voicebridge.dictation.ButtonState.Recording
import io.github.ddyakovlev1.voicebridge.dictation.Command.CancelRecording
import io.github.ddyakovlev1.voicebridge.dictation.Command.Hide
import io.github.ddyakovlev1.voicebridge.dictation.Command.Insert
import io.github.ddyakovlev1.voicebridge.dictation.Command.Render
import io.github.ddyakovlev1.voicebridge.dictation.Command.Show
import io.github.ddyakovlev1.voicebridge.dictation.Command.StartRecording
import io.github.ddyakovlev1.voicebridge.dictation.Command.StopAndRecognize
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotEquals
import kotlin.test.assertNull

class DictationMachineTest {
    private val field = 1L
    private val other = 2L

    private fun machine(mode: InsertMode = InsertMode.CONFIRM, focused: Long? = field) =
        DictationMachine(mode).also { if (focused != null) it.fieldFocused(focused) }

    /** Удержали и отпустили: возвращает номер задачи. */
    private fun dictate(m: DictationMachine, t: Long = 0): Long {
        m.gesture(Gesture.HoldStart, t)
        val stop = m.gesture(Gesture.HoldEnd, t + 1000).filterIsInstance<StopAndRecognize>().single()
        return stop.jobId
    }

    // --- видимость

    @Test
    fun buttonShownWithFieldAndHiddenWithout() {
        val m = DictationMachine(InsertMode.CONFIRM)
        assertEquals(emptyList(), m.fieldFocused(null)) // и так скрыта
        assertEquals(listOf(Show, Render(Idle)), m.fieldFocused(field))
        assertEquals(listOf(Hide), m.fieldFocused(null))
    }

    @Test
    fun movingToAnotherFieldKeepsButtonShown() {
        val m = machine()
        assertEquals(emptyList(), m.fieldFocused(other))
        assertEquals(emptyList(), m.fieldFocused(other))
    }

    @Test
    fun gesturesWithoutFieldDoNothing() {
        val m = machine(focused = null)
        assertEquals(emptyList(), m.gesture(Gesture.HoldStart, 0))
        assertEquals(emptyList(), m.gesture(Gesture.Tap, 10))
        assertEquals(emptyList(), m.gesture(Gesture.HoldEnd, 20))
    }

    @Test
    fun dragAndStrayTapChangeNothing() {
        val m = machine()
        assertEquals(emptyList(), m.gesture(Gesture.DragBy(5f, 5f), 0))
        assertEquals(emptyList(), m.gesture(Gesture.Tap, 10))
    }

    // --- запись

    @Test
    fun holdRecordsAndReleaseSendsToRecognition() {
        val m = machine()
        assertEquals(listOf(StartRecording, Render(Recording())), m.gesture(Gesture.HoldStart, 0))
        val stop = m.gesture(Gesture.HoldEnd, 1000)
        assertEquals(2, stop.size)
        val job = stop[0] as StopAndRecognize
        assertEquals(field, job.fieldId)
        assertEquals(Render(Processing), stop[1])
    }

    @Test
    fun holdCancelThrowsRecordingAway() {
        val m = machine()
        m.gesture(Gesture.HoldStart, 0)
        assertEquals(listOf(CancelRecording, Render(Idle)), m.gesture(Gesture.HoldCancel, 500))
        assertEquals(emptyList(), m.gesture(Gesture.HoldEnd, 600))
    }

    @Test
    fun recordingLimitActsLikeRelease() {
        val m = machine()
        m.gesture(Gesture.HoldStart, 0)
        val out = m.recordingLimit(300_000)
        assertEquals(StopAndRecognize::class, out[0]::class)
        assertEquals(Render(Processing), out[1])
        assertEquals(emptyList(), m.gesture(Gesture.HoldEnd, 301_000)) // палец отпустили позже
        assertEquals(emptyList(), m.recordingLimit(301_000))
    }

    @Test
    fun hidingDuringRecordingCancelsIt() {
        val m = machine()
        m.gesture(Gesture.HoldStart, 0)
        assertEquals(listOf(CancelRecording, Hide), m.fieldFocused(null))
        assertEquals(emptyList(), m.gesture(Gesture.HoldEnd, 500))
    }

    @Test
    fun fieldChangeDuringRecordingKeepsFieldWhereItStarted() {
        val m = machine()
        m.gesture(Gesture.HoldStart, 0)
        m.fieldFocused(other)
        val stop = m.gesture(Gesture.HoldEnd, 1000).filterIsInstance<StopAndRecognize>().single()
        assertEquals(field, stop.fieldId)
    }

    @Test
    fun everyRecordingGetsItsOwnJobId() {
        val m = machine()
        val first = dictate(m, 0)
        val second = dictate(m, 5000)
        assertNotEquals(first, second)
    }

    // --- режим с галочкой

    @Test
    fun confirmModeInsertsOnlyAfterTap() {
        val m = machine()
        val job = dictate(m)
        assertEquals(listOf(Render(Confirm("привет ", 15_000))), m.recognized(job, "привет ", 5000))
        assertEquals(listOf(Insert(field, "привет "), Render(Idle)), m.gesture(Gesture.Tap, 6000))
        assertEquals(emptyList(), m.gesture(Gesture.Tap, 6100)) // второй раз вставлять нечего
    }

    @Test
    fun checkmarkExpiresAfterTimeout() {
        val m = machine()
        val job = dictate(m)
        m.recognized(job, "привет ", 5000)
        assertEquals(15_000L, m.deadline())
        assertEquals(emptyList(), m.tick(14_999))
        assertEquals(listOf(Render(Idle)), m.tick(15_000))
        assertEquals(emptyList(), m.gesture(Gesture.Tap, 15_100))
        assertNull(m.deadline())
    }

    @Test
    fun tapAtDeadlineBeforeTickDoesNotInsert() {
        val m = machine()
        val job = dictate(m)
        m.recognized(job, "привет ", 5000)
        assertEquals(listOf(Render(Idle)), m.gesture(Gesture.Tap, 15_000))
    }

    @Test
    fun customTimeoutIsUsed() {
        val m = DictationMachine(InsertMode.CONFIRM, confirmTimeoutMs = 2000)
        m.fieldFocused(field)
        val job = dictate(m)
        assertEquals(listOf(Render(Confirm("a", 3000))), m.recognized(job, "a", 1000))
    }

    @Test
    fun losingFieldDropsCheckmarkText() {
        val m = machine()
        m.recognized(dictate(m), "привет ", 5000)
        assertEquals(listOf(Hide), m.fieldFocused(null))
        assertEquals(listOf(Show, Render(Idle)), m.fieldFocused(field))
        assertEquals(emptyList(), m.gesture(Gesture.Tap, 6000))
    }

    @Test
    fun switchingToAnotherFieldDropsCheckmarkText() {
        val m = machine()
        m.recognized(dictate(m), "привет ", 5000)
        assertEquals(listOf(Render(Idle)), m.fieldFocused(other))
        assertEquals(emptyList(), m.gesture(Gesture.Tap, 6000))
    }

    @Test
    fun refocusingSameFieldKeepsCheckmark() {
        val m = machine()
        m.recognized(dictate(m), "привет ", 5000)
        assertEquals(emptyList(), m.fieldFocused(field))
        assertEquals(listOf(Insert(field, "привет "), Render(Idle)), m.gesture(Gesture.Tap, 6000))
    }

    @Test
    fun newRecordingOnTopOfCheckmarkReplacesOldText() {
        val m = machine()
        m.recognized(dictate(m), "старый ", 5000)
        assertEquals(listOf(StartRecording, Render(Recording())), m.gesture(Gesture.HoldStart, 6000))
        m.gesture(Gesture.HoldEnd, 7000).let { }
        // старого текста уже нет, даже если запись отменили
        val n = machine()
        n.recognized(dictate(n), "старый ", 5000)
        n.gesture(Gesture.HoldStart, 6000)
        n.gesture(Gesture.HoldCancel, 6100)
        assertEquals(emptyList(), n.gesture(Gesture.Tap, 6200))
    }

    @Test
    fun newResultReplacesOldCheckmark() {
        val m = machine()
        m.recognized(dictate(m, 0), "старый ", 5000)
        val job = dictate(m, 6000)
        m.recognized(job, "новый ", 8000)
        assertEquals(listOf(Insert(field, "новый "), Render(Idle)), m.gesture(Gesture.Tap, 9000))
    }

    @Test
    fun confirmResultForDepartedFieldIsDropped() {
        val m = machine()
        val job = dictate(m)
        assertEquals(emptyList(), m.fieldFocused(other)) // обработка продолжается, вид тот же
        assertEquals(listOf(Render(Idle)), m.recognized(job, "привет ", 5000))
        assertEquals(emptyList(), m.gesture(Gesture.Tap, 6000))
    }

    @Test
    fun confirmResultWhileHiddenIsDropped() {
        val m = machine()
        val job = dictate(m)
        m.fieldFocused(null)
        assertEquals(emptyList(), m.recognized(job, "привет ", 5000)) // скрыта — рисовать нечего
    }

    // --- прямой режим

    @Test
    fun directModeInsertsAtOnce() {
        val m = machine(InsertMode.DIRECT)
        val job = dictate(m)
        assertEquals(listOf(Insert(field, "привет "), Render(Idle)), m.recognized(job, "привет ", 5000))
    }

    @Test
    fun directResultForDepartedFieldGoesToClipboard() {
        val m = machine(InsertMode.DIRECT)
        val job = dictate(m)
        m.fieldFocused(other)
        assertEquals(listOf(Insert(null, "привет "), Render(Idle)), m.recognized(job, "привет ", 5000))
    }

    @Test
    fun directResultWithNoFieldGoesToClipboard() {
        val m = machine(InsertMode.DIRECT)
        val job = dictate(m)
        m.fieldFocused(null)
        assertEquals(listOf(Insert(null, "привет ")), m.recognized(job, "привет ", 5000))
    }

    @Test
    fun modeCanBeSwitchedAndDropsPendingCheckmark() {
        val m = machine()
        m.recognized(dictate(m), "привет ", 5000)
        assertEquals(listOf(Render(Idle)), m.setMode(InsertMode.DIRECT))
        assertEquals(emptyList(), m.gesture(Gesture.Tap, 6000))
        val job = dictate(m, 7000)
        assertEquals(listOf(Insert(field, "ещё "), Render(Idle)), m.recognized(job, "ещё ", 9000))
        assertEquals(emptyList(), m.setMode(InsertMode.DIRECT))
    }

    // --- очередь, пустые результаты

    @Test
    fun queuedJobsKeepShowingWorkUntilLastResult() {
        val m = machine(InsertMode.DIRECT)
        val a = dictate(m, 0)
        val b = dictate(m, 2000)
        assertEquals(listOf(Insert(field, "раз ")), m.recognized(a, "раз ", 4000)) // вид не меняется: работа идёт
        assertEquals(listOf(Insert(field, "два "), Render(Idle)), m.recognized(b, "два ", 5000))
    }

    @Test
    fun blankResultAndDiscardedJobStaySilent() {
        val m = machine()
        assertEquals(listOf(Render(Idle)), m.recognized(dictate(m), "  ", 5000))
        assertEquals(listOf(Render(Idle)), m.discarded(dictate(m, 6000)))
        assertEquals(emptyList(), m.gesture(Gesture.Tap, 7000))
    }

    @Test
    fun unknownJobIsIgnored() {
        val m = machine(InsertMode.DIRECT)
        assertEquals(emptyList(), m.recognized(99, "чужой", 0))
        assertEquals(emptyList(), m.failed(99, "чужая ошибка", 0))
    }

    // --- загрузка модели

    @Test
    fun loadingShownInsteadOfProcessingUntilLoaded() {
        val m = machine()
        m.gesture(Gesture.HoldStart, 0)
        assertEquals(emptyList(), m.modelLoading()) // пока пишут, видна запись
        val stop = m.gesture(Gesture.HoldEnd, 1000)
        assertEquals(Render(Loading), stop[1])
        assertEquals(listOf(Render(Processing)), m.modelLoaded())
    }

    @Test
    fun loadingWithoutRecordingClearsOnLoaded() {
        val m = machine()
        assertEquals(listOf(Render(Loading)), m.modelLoading())
        assertEquals(listOf(Render(Idle)), m.modelLoaded())
    }

    @Test
    fun resultClearsLoading() {
        val m = machine(InsertMode.DIRECT)
        m.gesture(Gesture.HoldStart, 0)
        m.modelLoading()
        val job = m.gesture(Gesture.HoldEnd, 1000).filterIsInstance<StopAndRecognize>().single().jobId
        assertEquals(listOf(Insert(field, "а "), Render(Idle)), m.recognized(job, "а ", 2000))
    }

    // --- ошибки и сообщения

    @Test
    fun errorShowsRedMessageForThreeSeconds() {
        val m = machine()
        val job = dictate(m)
        assertEquals(
            listOf(Render(Message("не вышло", true, 8000))),
            m.failed(job, "не вышло", 5000),
        )
        assertEquals(8000L, m.deadline())
        assertEquals(emptyList(), m.tick(7999))
        assertEquals(listOf(Render(Idle)), m.tick(8000))
    }

    @Test
    fun recordingThatCouldNotStartShowsErrorAndIsOver() {
        val m = machine()
        m.gesture(Gesture.HoldStart, 0)
        assertEquals(listOf(Render(Message("нет микрофона", true, 3100))), m.recordingFailed("нет микрофона", 100))
        assertEquals(emptyList(), m.gesture(Gesture.HoldEnd, 500))
    }

    @Test
    fun plainMessageIsNotAnError() {
        val m = machine()
        assertEquals(
            listOf(Render(Message("Скопировано", false, 4000))),
            m.showMessage("Скопировано", false, 1000),
        )
    }

    @Test
    fun newRecordingClearsMessage() {
        val m = machine()
        m.showMessage("ошибка", true, 0)
        assertEquals(listOf(StartRecording, Render(Recording())), m.gesture(Gesture.HoldStart, 100))
        assertEquals(listOf(CancelRecording, Render(Idle)), m.gesture(Gesture.HoldCancel, 200))
    }

    @Test
    fun messageSurvivesFieldSwitchButNotFlicker() {
        val m = machine()
        m.showMessage("ошибка", true, 0)
        assertEquals(emptyList(), m.fieldFocused(other))
    }
}
