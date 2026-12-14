package io.github.ddyakovlev1.voicebridge.service

import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import io.github.ddyakovlev1.voicebridge.audio.Recorder
import io.github.ddyakovlev1.voicebridge.audio.isDigitalSilence
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

@RunWith(AndroidJUnit4::class)
class RecorderTest {
    @Test
    fun onlyExactZerosAreDigitalSilence() {
        assertTrue(isDigitalSilence(FloatArray(16000)))
        assertFalse("тихий шум — это не немой микрофон", isDigitalSilence(FloatArray(16000) { 0.0001f }))
        assertFalse(isDigitalSilence(FloatArray(16000).also { it[8000] = 0.01f }))
        assertFalse("пустая запись — не немой микрофон", isDigitalSilence(FloatArray(0)))
    }

    @Test
    fun aReadErrorEndsTheLoopAndIsReported() {
        val recorder = Recorder(InstrumentationRegistry.getInstrumentation().targetContext)
        var calls = 0
        recorder.pumpForTest { chunk ->
            calls++
            if (calls <= 2) {
                chunk.fill(0.1f)
                chunk.size
            } else {
                -3 // AudioRecord.ERROR_DEAD_OBJECT
            }
        }
        assertTrue("ошибка чтения должна быть видна службе", recorder.readFailed())
        assertEquals("записанное до ошибки не теряется", 2 * 800, recorder.finish().samples.size)
    }

    @Test
    fun aLongRecordingGivesItsBufferBackOnCancel() {
        val recorder = Recorder(InstrumentationRegistry.getInstrumentation().targetContext)
        val initial = recorder.bufferCapacity()
        var calls = 0
        recorder.pumpForTest { chunk ->
            calls++
            // 15 с звука при начальном буфере на 10 с: он обязан вырасти
            if (calls <= 15 * 20) chunk.size else { recorder.cancel(); 0 }
        }
        recorder.cancel()
        assertEquals("буфер вернулся к начальному размеру", initial, recorder.bufferCapacity())
    }

    @Test
    fun aLongRecordingGivesItsBufferBackOnFinish() {
        val recorder = Recorder(InstrumentationRegistry.getInstrumentation().targetContext)
        val initial = recorder.bufferCapacity()
        var calls = 0
        recorder.pumpForTest { chunk ->
            calls++
            if (calls <= 15 * 20) chunk.size else -1
        }
        val recording = recorder.finish()
        assertEquals("записанное не потеряно", 15 * 16000, recording.samples.size)
        assertEquals(initial, recorder.bufferCapacity())
    }

    @Test
    fun aDeadMicrophoneWhileStoppingIsStillAFailure() {
        val recorder = Recorder(InstrumentationRegistry.getInstrumentation().targetContext)
        var calls = 0
        recorder.pumpForTest { chunk ->
            calls++
            if (calls <= 2) {
                chunk.size
            } else {
                // человек отпустил кнопку (остановка уже идёт), а микрофон в этот момент умер
                recorder.requestStopForTest()
                -6 // AudioRecord.ERROR_DEAD_OBJECT
            }
        }
        assertTrue(recorder.finish().failed)
    }

    @Test
    fun theErrorOfOurOwnStopIsNotAFailure() {
        val recorder = Recorder(InstrumentationRegistry.getInstrumentation().targetContext)
        var calls = 0
        recorder.pumpForTest { chunk ->
            calls++
            if (calls <= 2) {
                chunk.size
            } else {
                recorder.requestStopForTest()
                -3 // AudioRecord.ERROR_INVALID_OPERATION: чтение после нашего же stop()
            }
        }
        val recording = recorder.finish()
        assertFalse(recording.failed)
        assertEquals(2 * 800, recording.samples.size)
    }

    @Test
    fun aFailureBeforeTheReleaseIsReportedWithTheRecording() {
        val recorder = Recorder(InstrumentationRegistry.getInstrumentation().targetContext)
        var calls = 0
        recorder.pumpForTest { chunk -> if (++calls <= 2) chunk.size else -6 }
        val recording = recorder.finish()
        assertTrue(recording.failed)
        assertEquals(2 * 800, recording.samples.size)
    }

    @Test
    fun aReadThreadLeftFromThePreviousRecordingDoesNotSpoilTheNextOne() {
        val recorder = Recorder(InstrumentationRegistry.getInstrumentation().targetContext)
        val oldInsideRead = CountDownLatch(1)
        val wakeOld = CountDownLatch(1)
        val oldDone = CountDownLatch(1)
        var oldCalls = 0
        // прошлая запись: её нить висит в read дольше, чем stop() её ждал (join(500) истёк)
        val old = Thread {
            recorder.pumpForTest { chunk ->
                if (++oldCalls == 1) {
                    oldInsideRead.countDown()
                    wakeOld.await(5, TimeUnit.SECONDS)
                    chunk.fill(0.9f)
                    chunk.size // проснулась с чужими данными
                } else {
                    -6 // и следом ошибка мёртвого микрофона
                }
            }
            oldDone.countDown()
        }
        old.start()
        assertTrue(oldInsideRead.await(5, TimeUnit.SECONDS))
        // новая запись уже идёт, когда старая нить просыпается
        var newCalls = 0
        recorder.pumpForTest { chunk ->
            when (++newCalls) {
                1, 2 -> {
                    chunk.fill(0.1f)
                    chunk.size
                }
                3 -> {
                    wakeOld.countDown()
                    assertTrue(oldDone.await(5, TimeUnit.SECONDS))
                    chunk.fill(0.1f)
                    chunk.size
                }
                else -> {
                    recorder.requestStopForTest()
                    -3 // ERROR_INVALID_OPERATION: чтение после нашего же stop()
                }
            }
        }
        val recording = recorder.finish()
        assertFalse("ошибка чужой нити — не сбой новой записи", recording.failed)
        assertEquals("в новую запись не попало ничего чужого", 3 * 800, recording.samples.size)
        assertTrue(recording.samples.all { it == 0.1f })
    }

    @Test
    fun aNormalStopIsNotAReadError() {
        val recorder = Recorder(InstrumentationRegistry.getInstrumentation().targetContext)
        var calls = 0
        recorder.pumpForTest { chunk ->
            calls++
            if (calls <= 2) chunk.size else { recorder.cancel(); 0 }
        }
        assertFalse(recorder.readFailed())
    }
}
