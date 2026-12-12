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
        assertEquals("записанное до ошибки не теряется", 2 * 800, recorder.finish().size)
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
